//! Spaces: the list of Spaces slate knows, kept in `config.toml` in the
//! config directory (`~/.config/slate` by default). See the "Spaces config"
//! section of `docs/space-format.md`.

use std::path::{Path, PathBuf};

use serde::Deserialize;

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

    /// Reads the Space list. A missing config file gives the built-in `chalk`.
    pub fn load(&self) -> Result<Spaces, SpacesError> {
        let file = self.file();
        let text = match std::fs::read_to_string(&file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Spaces {
                    spaces: vec![self.space(BUILT_IN_NAME, BUILT_IN_PATH, true)],
                });
            }
            Err(source) => return Err(SpacesError::Read { file, source }),
        };
        let parsed: ConfigFile = toml::from_str(&text).map_err(|source| SpacesError::Parse {
            file: file.clone(),
            source,
        })?;
        let spaces = parsed
            .space
            .into_iter()
            .map(|s| self.space(&s.name, &s.path, s.default))
            .collect();
        Spaces::new(spaces).map_err(|problem| SpacesError::Invalid { file, problem })
    }

    /// The config file: `config.toml` in the config directory.
    pub fn file(&self) -> PathBuf {
        self.dir.join(FILE_NAME)
    }

    fn space(&self, name: &str, path: &str, default: bool) -> Space {
        Space {
            name: name.to_string(),
            path: expand(path, &self.home),
            default,
        }
    }
}

#[derive(Deserialize)]
struct ConfigFile {
    #[serde(default)]
    space: Vec<SpaceEntry>,
}

#[derive(Deserialize)]
struct SpaceEntry {
    name: String,
    path: String,
    #[serde(default)]
    default: bool,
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
}

impl Spaces {
    /// Checks the list and marks the first Space default when none is.
    fn new(mut spaces: Vec<Space>) -> Result<Self, String> {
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
        Ok(Self { spaces })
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
fn is_valid_name(name: &str) -> bool {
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
    default: bool,
}

impl Space {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_default(&self) -> bool {
        self.default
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
}
