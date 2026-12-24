//! Spaces: the list of Spaces slate knows, kept in `config.toml` in the
//! config directory (`~/.config/slate` by default). See the "Spaces config"
//! section of `docs/space-format.md`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The Space slate uses when no config file exists: `chalk` → `~/chalk`.
const BUILT_IN_NAME: &str = "chalk";
const BUILT_IN_PATH: &str = "~/chalk";
const FILE_NAME: &str = "config.toml";

/// Where the Spaces config lives, and the home directory `~/` expands to.
#[derive(Debug, Clone)]
pub struct SpacesConfig {
    dir: PathBuf,
    home: PathBuf,
}

impl SpacesConfig {
    pub fn new(dir: impl Into<PathBuf>, home: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            home: home.into(),
        }
    }

    /// The config the binary uses: `$SLATE_CONFIG_DIR` if set, otherwise
    /// `~/.config/slate`, with `~` from `$HOME`.
    pub fn from_env() -> Result<Self, SpacesError> {
        let home = std::env::var_os("HOME").ok_or(SpacesError::NoHome)?;
        let home = PathBuf::from(home);
        let dir = match std::env::var_os("SLATE_CONFIG_DIR") {
            Some(dir) => PathBuf::from(dir),
            None => home.join(".config/slate"),
        };
        Ok(Self::new(dir, home))
    }

    /// Reads the Space list. A missing config file, or one with no
    /// `[[space]]` (only settings), gives the built-in `chalk`.
    pub fn load(&self) -> Result<Spaces, SpacesError> {
        let file = self.file();
        let text = match self.read_text() {
            Ok(text) => text.unwrap_or_default(),
            Err(source) => return Err(SpacesError::Read { file, source }),
        };
        let parsed: ConfigFile = toml::from_str(&text).map_err(|source| SpacesError::Parse {
            file: file.clone(),
            source,
        })?;
        if parsed.space.is_empty() {
            return Ok(Spaces {
                spaces: vec![self.space(BUILT_IN_NAME, BUILT_IN_PATH, true, McpAccess::ReadWrite)],
                home: self.home.clone(),
            });
        }
        let spaces = parsed
            .space
            .into_iter()
            .map(|s| self.space(&s.name, &s.path, s.default, s.mcp))
            .collect();
        Spaces::new(spaces, self.home.clone())
            .map_err(|problem| SpacesError::Invalid { file, problem })
    }

    /// Writes the Space list, creating the config directory if needed and
    /// keeping the rest of the config file (the settings). Paths are written
    /// as they were given (`~/chalk`, not the expanded path).
    pub fn save(&self, spaces: &Spaces) -> Result<(), SpacesError> {
        let file = self.file();
        let entries: Vec<SpaceEntry> = spaces
            .spaces
            .iter()
            .map(|s| SpaceEntry {
                name: s.name.clone(),
                path: s.written_path.clone(),
                default: s.default,
                mcp: s.mcp,
            })
            .collect();
        let mut table = self.read_table().map_err(|e| match e {
            TableError::Read(source) => SpacesError::Read {
                file: file.clone(),
                source,
            },
            TableError::Parse(source) => SpacesError::Parse {
                file: file.clone(),
                source,
            },
        })?;
        table.insert(
            "space".to_string(),
            toml::Value::try_from(entries).expect("the Space list always serialises"),
        );
        self.write_table(&table)
            .map_err(|source| SpacesError::Write { file, source })
    }

    /// The config file's text, or `None` if there is no config file.
    pub(crate) fn read_text(&self) -> std::io::Result<Option<String>> {
        match std::fs::read_to_string(self.file()) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// The whole config file as a TOML table (empty if there is no file).
    pub(crate) fn read_table(&self) -> Result<toml::Table, TableError> {
        match self.read_text().map_err(TableError::Read)? {
            Some(text) => text.parse().map_err(TableError::Parse),
            None => Ok(toml::Table::new()),
        }
    }

    /// Replaces the config file with `table`, atomically.
    pub(crate) fn write_table(&self, table: &toml::Table) -> std::io::Result<()> {
        let text = toml::to_string(table).expect("a TOML table always serialises");
        std::fs::create_dir_all(&self.dir)?;
        let partial = self.dir.join(format!("{FILE_NAME}.partial"));
        std::fs::write(&partial, text)?;
        std::fs::rename(&partial, self.file())
    }

    /// The config file: `config.toml` in the config directory.
    pub fn file(&self) -> PathBuf {
        self.dir.join(FILE_NAME)
    }

    fn space(&self, name: &str, path: &str, default: bool, mcp: McpAccess) -> Space {
        Space::new(name, path, &self.home, default, mcp)
    }
}

pub(crate) enum TableError {
    Read(std::io::Error),
    Parse(toml::de::Error),
}

#[derive(Deserialize)]
struct ConfigFile {
    #[serde(default)]
    space: Vec<SpaceEntry>,
}

#[derive(Deserialize, Serialize)]
struct SpaceEntry {
    name: String,
    path: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    default: bool,
    #[serde(default, skip_serializing_if = "McpAccess::is_read_write")]
    mcp: McpAccess,
}

/// What `slate mcp` may do in a Space: `mcp = "read-write"` (the default)
/// or `"read-only"`, where every MCP tool that writes refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum McpAccess {
    #[default]
    ReadWrite,
    ReadOnly,
}

impl McpAccess {
    fn is_read_write(&self) -> bool {
        *self == Self::ReadWrite
    }
}

fn expand(path: &str, home: &Path) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(path),
    }
}

/// The configured Spaces. There is always at least one, and exactly one default.
#[derive(Debug, Clone)]
pub struct Spaces {
    spaces: Vec<Space>,
    home: PathBuf,
}

impl Spaces {
    /// Checks the list and marks the first Space default when none is.
    fn new(mut spaces: Vec<Space>, home: PathBuf) -> Result<Self, String> {
        if spaces.is_empty() {
            return Err("it lists no Spaces; add at least one [[space]]".to_string());
        }
        for (i, space) in spaces.iter().enumerate() {
            if !is_valid_name(&space.name) {
                return Err(format!(
                    "`{}` isn't a valid Space name: use lowercase letters, digits and `-`, \
                     starting with a letter or digit (not `page` or `open`)",
                    space.name
                ));
            }
            if spaces[..i].iter().any(|s| s.name == space.name) {
                return Err(format!("`{}` is listed twice", space.name));
            }
        }
        let defaults: Vec<&str> = spaces
            .iter()
            .filter(|s| s.default)
            .map(|s| s.name.as_str())
            .collect();
        match defaults.len() {
            0 => spaces[0].default = true,
            1 => {}
            _ => {
                return Err(format!(
                    "more than one default Space: {}",
                    defaults.join(", ")
                ));
            }
        }
        Ok(Self { spaces, home })
    }

    /// Adds a Space (in memory; `SpacesConfig::save` writes it). With
    /// `default`, it becomes the only default. Fails, changing nothing, if
    /// the name is taken or invalid.
    pub fn add(&mut self, name: &str, path: &str, default: bool) -> Result<(), SpacesError> {
        let mut spaces = self.spaces.clone();
        if default {
            spaces.iter_mut().for_each(|s| s.default = false);
        }
        spaces.push(Space::new(
            name,
            path,
            &self.home,
            default,
            McpAccess::ReadWrite,
        ));
        *self = Spaces::new(spaces, self.home.clone())
            .map_err(|problem| SpacesError::Rejected { problem })?;
        Ok(())
    }

    /// The Space named `name`, or the default Space when `name` is `None`.
    pub fn get(&self, name: Option<&str>) -> Result<&Space, SpacesError> {
        let Some(name) = name else {
            return Ok(self.default_space());
        };
        self.spaces
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| SpacesError::UnknownSpace {
                name: name.to_string(),
                known: self.spaces.iter().map(|s| s.name.clone()).collect(),
            })
    }

    pub fn list(&self) -> &[Space] {
        &self.spaces
    }

    pub fn default_space(&self) -> &Space {
        self.spaces
            .iter()
            .find(|s| s.default)
            .unwrap_or(&self.spaces[0])
    }
}

/// Space names appear in `slate://<space>/…` links (see `docs/space-format.md`).
pub(crate) fn is_valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    let starts_well = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    starts_well
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !matches!(name, "page" | "open")
}

/// One Space: a name and the folder it lives in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Space {
    name: String,
    path: PathBuf,
    written_path: String,
    default: bool,
    mcp: McpAccess,
}

impl Space {
    /// A Space at `path` as written in the config (`~/` is `home`).
    fn new(name: &str, path: &str, home: &Path, default: bool, mcp: McpAccess) -> Self {
        Self {
            name: name.to_string(),
            path: expand(path, home),
            written_path: path.to_string(),
            default,
            mcp,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_default(&self) -> bool {
        self.default
    }

    /// Whether `slate mcp` may write in this Space.
    pub fn mcp_access(&self) -> McpAccess {
        self.mcp
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SpacesError {
    #[error("can't read the Spaces config {}: {source}", file.display())]
    Read {
        file: PathBuf,
        source: std::io::Error,
    },
    #[error("the Spaces config {} isn't valid TOML: {source}", file.display())]
    Parse {
        file: PathBuf,
        source: toml::de::Error,
    },
    #[error("the Spaces config {} is invalid: {problem}", file.display())]
    Invalid { file: PathBuf, problem: String },
    #[error("can't write the Spaces config {}: {source}", file.display())]
    Write {
        file: PathBuf,
        source: std::io::Error,
    },
    #[error("no Space named `{name}`; the Spaces are: {}", known.join(", "))]
    UnknownSpace { name: String, known: Vec<String> },
    #[error("{problem}")]
    Rejected { problem: String },
    #[error("$HOME isn't set, so slate can't find ~/.config/slate (or set $SLATE_CONFIG_DIR)")]
    NoHome,
}
