//! Spaces: the list of Spaces slate knows, kept in `config.toml` in the
//! config directory (`~/.config/slate` by default). See the "Spaces config"
//! section of `docs/space-format/compatibility.md`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::dirs::Dirs;

/// The Space slate uses when no config file exists: `chalk` → `~/chalk`.
const BUILT_IN_NAME: &str = "chalk";
const BUILT_IN_PATH: &str = "~/chalk";
const FILE_NAME: &str = "config.toml";

/// Where the Spaces config lives, the home directory `~/` expands to, and
/// where slate keeps things outside the Spaces ([`Dirs`]: cache and data).
#[derive(Debug, Clone)]
pub struct SpacesConfig {
    dir: PathBuf,
    home: PathBuf,
    dirs: Dirs,
}

impl SpacesConfig {
    /// Caches and data under the platform's own folders of `home` (see
    /// [`Dirs::under_home`]: macOS's `~/Library/Caches/slate` and
    /// `~/Library/Application Support/slate`; see `with_cache_root`,
    /// `with_data_root`).
    pub fn new(dir: impl Into<PathBuf>, home: impl Into<PathBuf>) -> Self {
        let home = home.into();
        Self {
            dir: dir.into(),
            dirs: Dirs::under_home(&home),
            home,
        }
    }

    /// Puts the rebuildable caches under `root` instead.
    pub fn with_cache_root(self, root: impl Into<PathBuf>) -> Self {
        Self {
            dirs: self.dirs.with_cache_root(root),
            ..self
        }
    }

    /// Puts the durable data (trash, conflicts, REVIEW state, run logs)
    /// under `root` instead.
    pub fn with_data_root(self, root: impl Into<PathBuf>) -> Self {
        Self {
            dirs: self.dirs.with_data_root(root),
            ..self
        }
    }

    /// The config the binary uses: `$SLATE_CONFIG_DIR` if set, otherwise
    /// `~/.config/slate`, with `~` from `$HOME` (and `$USERPROFILE` on
    /// Windows, where no shell need set `$HOME`); caches and data where
    /// [`Dirs::from_env`] says (`$SLATE_CACHE_DIR`, `$SLATE_DATA_DIR`).
    pub fn from_env() -> Result<Self, SpacesError> {
        let home = home_dir().ok_or(SpacesError::NoHome)?;
        let home = PathBuf::from(home);
        let dir = match std::env::var_os("SLATE_CONFIG_DIR") {
            Some(dir) => PathBuf::from(dir),
            None => home.join(".config/slate"),
        };
        Ok(Self {
            dir,
            dirs: Dirs::from_env(&home),
            home,
        })
    }

    /// Where slate keeps things outside the Spaces.
    pub fn dirs(&self) -> &Dirs {
        &self.dirs
    }

    /// Where agent sessions publish their presence (`crate::presence`):
    /// `<cache root>/.presence`, beside the Spaces' cache folders and in
    /// none of them (a Space can't be named with a leading `.`).
    pub fn presence_dir(&self) -> PathBuf {
        self.dirs.presence_dir()
    }

    /// Where the semantic search models are kept (`crate::embedding`):
    /// `<cache root>/.models`, in no Space's cache folder.
    pub fn models_dir(&self) -> PathBuf {
        self.dirs.models_dir()
    }

    /// Where each plan's run log goes (`crate::runs`): `<data root>/runs`,
    /// one `<plan uid>.jsonl` per plan, never in a Space.
    pub fn runs_dir(&self) -> PathBuf {
        self.dirs.runs_dir()
    }

    /// The home directory `~/` expands to.
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// `space`'s cache folder, `<cache root>/<space name>`, created if
    /// missing: only what can be rebuilt (search index, vectors).
    pub fn cache_dir(&self, space: &Space) -> Result<PathBuf, SpacesError> {
        created(self.dirs.space_cache(space.name()))
    }

    /// `space`'s data folder, `<data root>/<space name>`, created if
    /// missing: its trash, conflict copies and REVIEW state.
    pub fn data_dir(&self, space: &Space) -> Result<PathBuf, SpacesError> {
        created(self.dirs.space_data(space.name()))
    }

    /// Keeps `text`, the side of a conflict on the Page at `path` about to
    /// be dropped, in `space`'s data folder as
    /// `conflicts/<path without .md>.<at as YYYY-MM-DDTHH-MM-SS>.md` (with
    /// `-2`, `-3`, … if that is taken). Returns the file written.
    pub fn keep_conflict(
        &self,
        space: &Space,
        path: &str,
        text: &str,
        at: jiff::civil::DateTime,
    ) -> Result<PathBuf, SpacesError> {
        self.keep_copy(space, "conflicts", path, text, at)
    }

    /// Deletes the Page at `path` after keeping a copy of it in `space`'s
    /// data folder as `trash/<path without .md>.<at as
    /// YYYY-MM-DDTHH-MM-SS>.md` (named as [`keep_conflict`](Self::keep_conflict)
    /// names its copies), and unpins it. Nothing is kept or deleted if the Page
    /// can't be read.
    pub fn trash_page(
        &self,
        space: &Space,
        path: &str,
        at: jiff::civil::DateTime,
    ) -> Result<Trashed, SpacesError> {
        let rejected = |e: crate::pages::PageError| SpacesError::Rejected {
            problem: e.to_string(),
        };
        let page = space.read(path).map_err(rejected)?;
        let copy = self.keep_copy(space, "trash", page.path(), page.text(), at)?;
        // What was saved since isn't in the copy.
        let path = space
            .delete_page_over(page.path(), page.text())
            .map_err(rejected)?;
        // The Page is gone; a pin left behind is only not listed (`pins`).
        let _ = self.repin(space, path.as_str(), None);
        Ok(Trashed { path, copy })
    }

    /// Writes `text` under `space`'s data folder as
    /// `<folder>/<path without .md>.<stamp>.md`, numbered if that is taken.
    fn keep_copy(
        &self,
        space: &Space,
        folder: &str,
        path: &str,
        text: &str,
        at: jiff::civil::DateTime,
    ) -> Result<PathBuf, SpacesError> {
        let page = crate::pages::PagePath::parse(path).map_err(|e| SpacesError::Rejected {
            problem: e.to_string(),
        })?;
        let stamp = at.strftime("%Y-%m-%dT%H-%M-%S").to_string();
        let base = self.data_dir(space)?.join(folder).join(page.name());
        let failed = |path: &Path, source| SpacesError::Folder {
            path: path.to_path_buf(),
            source,
        };
        let dir = base.parent().expect("a Page path has a file name");
        let folder = crate::durable::Folder::make(dir).map_err(|e| failed(dir, e))?;
        let stem = base.file_name().expect("a Page path has a file name");
        let stem = stem.to_string_lossy();
        for n in 1.. {
            let name = match n {
                1 => format!("{stem}.{stamp}.md"),
                n => format!("{stem}.{stamp}-{n}.md"),
            };
            let file = dir.join(name);
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&file)
            {
                Ok(mut f) => {
                    use std::io::Write;
                    // On the disk before the Page goes, or its text is dropped.
                    f.write_all(text.as_bytes())
                        .and_then(|()| crate::durable::sync_file(&f))
                        .map_err(|e| failed(&file, e))?;
                    folder.sync();
                    return Ok(file);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(failed(&file, e)),
            }
        }
        unreachable!("some numbered name is free")
    }

    /// Adds the existing folder `folder` as the Space `name` and saves the
    /// config. A folder under the home directory is written as `~/…`.
    /// Fails, changing nothing, if the name is invalid or taken, the folder
    /// isn't one, or it already is a Space.
    pub fn add_space(&self, name: &str, folder: &Path) -> Result<Spaces, SpacesError> {
        let _lock = self.lock_spaces()?;
        self.add_locked(self.load()?, name, folder)
    }

    /// [`Self::add_space`] for a computer set up without the app (`slate
    /// get`): on a new one the Space is the first, and the default, instead
    /// of coming after a built-in `chalk` that has no folder.
    pub fn add_space_here(&self, name: &str, folder: &Path) -> Result<Spaces, SpacesError> {
        let _lock = self.lock_spaces()?;
        self.add_locked(self.load_here(folder)?, name, folder)
    }

    /// The Spaces besides one to come at `folder`: none when the config lists
    /// none and the built-in has no folder, or has that one.
    fn load_here(&self, folder: &Path) -> Result<Spaces, SpacesError> {
        let mut spaces = self.load()?;
        let listed = match self.read_table() {
            Ok(table) => table.contains_key("space"),
            // `load` has just read it.
            Err(_) => true,
        };
        let built_in = &spaces.spaces[0];
        if !listed && (!built_in.exists() || built_in.path() == folder) {
            spaces.spaces.clear();
        }
        Ok(spaces)
    }

    /// `add_space` to `spaces`, with the config lock already held.
    fn add_locked(
        &self,
        mut spaces: Spaces,
        name: &str,
        folder: &Path,
    ) -> Result<Spaces, SpacesError> {
        let rejected = |problem: String| SpacesError::Rejected { problem };
        let written = match folder.strip_prefix(&self.home) {
            Ok(rest) if !rest.as_os_str().is_empty() => format!("~/{}", rest.display()),
            _ => folder.display().to_string(),
        };
        let before = spaces.list().to_vec();
        spaces.add(name, &written, false)?;
        if !folder.is_dir() {
            return Err(rejected(format!("{} isn't a folder", folder.display())));
        }
        let same = |p: &Path| match (p.canonicalize(), folder.canonicalize()) {
            (Ok(a), Ok(b)) => a == b,
            _ => p == folder,
        };
        if let Some(existing) = before.iter().find(|s| same(s.path())) {
            return Err(rejected(format!(
                "{} is already the Space `{}`",
                folder.display(),
                existing.name()
            )));
        }
        self.save_locked(&spaces)?;
        Ok(spaces)
    }

    /// Whether [`Self::add_space`] would take `name` at `folder`, before the
    /// folder is there: a clone checks this first.
    pub fn check_new_space(&self, name: &str, folder: &Path) -> Result<(), SpacesError> {
        self.load()?.add(name, &folder.display().to_string(), false)
    }

    /// [`Self::check_new_space`] for [`Self::add_space_here`].
    pub fn check_space_here(&self, name: &str, folder: &Path) -> Result<(), SpacesError> {
        self.load_here(folder)?
            .add(name, &folder.display().to_string(), false)
    }

    /// Sets what `slate mcp` may do in the Space `name` and saves the config.
    pub fn set_mcp_access(&self, name: &str, access: McpAccess) -> Result<Spaces, SpacesError> {
        // Checked before taking the lock, which creates the config folder.
        self.load()?.get(Some(name))?;
        let _lock = self.lock_spaces()?;
        let mut spaces = self.load()?;
        for space in &mut spaces.spaces {
            if space.name == name {
                space.mcp = access;
            }
        }
        self.save_locked(&spaces)?;
        Ok(spaces)
    }

    /// Sets where `project`'s repo is on this computer, for the Space `name`
    /// (`None`: where its `_config.md` says), and saves the config.
    pub fn set_repo_here(
        &self,
        name: &str,
        project: &str,
        repo: Option<&str>,
    ) -> Result<(), SpacesError> {
        let _lock = self.lock_spaces()?;
        let mut spaces = self.load()?;
        spaces.get(Some(name))?;
        for space in &mut spaces.spaces {
            if space.name == name {
                match repo {
                    Some(repo) => space.repos.insert(project.to_string(), repo.to_string()),
                    None => space.repos.remove(project),
                };
            }
        }
        self.save_locked(&spaces)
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
        let computer = crate::claim::computer_name(&parsed.agents.computer);
        if parsed.space.is_empty() {
            let built_in = self.space(BUILT_IN_NAME, BUILT_IN_PATH, true, McpAccess::ReadWrite);
            return Ok(Spaces {
                spaces: vec![Space {
                    computer,
                    ..built_in
                }],
                home: self.home.clone(),
            });
        }
        let spaces = parsed
            .space
            .into_iter()
            .map(|s| Space {
                repos: s.repos,
                computer: computer.clone(),
                ..self.space(&s.name, &s.path, s.default, s.mcp)
            })
            .collect();
        Spaces::new(spaces, self.home.clone())
            .map_err(|problem| SpacesError::Invalid { file, problem })
    }

    /// Writes the Space list, creating the config directory if needed and
    /// keeping the rest of the config file (the settings). Paths are written
    /// as they were given (`~/chalk`, not the expanded path).
    pub fn save(&self, spaces: &Spaces) -> Result<(), SpacesError> {
        let _lock = self.lock_spaces()?;
        self.save_locked(spaces)
    }

    fn lock_spaces(&self) -> Result<ConfigLock, SpacesError> {
        self.lock().map_err(|source| SpacesError::Write {
            file: self.file(),
            source,
        })
    }

    /// `save`, with the config lock already held.
    fn save_locked(&self, spaces: &Spaces) -> Result<(), SpacesError> {
        let file = self.file();
        let entries: Vec<SpaceEntry> = spaces
            .spaces
            .iter()
            .map(|s| SpaceEntry {
                name: s.name.clone(),
                path: s.written_path.clone(),
                default: s.default,
                mcp: s.mcp,
                repos: s.repos.clone(),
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
        self.write_file(FILE_NAME, &text)
    }

    /// Replaces the file `name` in the config directory with `text`,
    /// atomically, creating the directory if needed. Each write goes
    /// through its own hidden temp file, so writes at once don't mix.
    pub(crate) fn write_file(&self, name: &str, text: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        write_atomically(&self.dir, name, text)
    }

    /// Takes the config lock (`.lock` in the config directory), held until
    /// the returned guard drops. Every read-modify-write of `config.toml`
    /// holds it from reading to writing, so changes made at once (from
    /// threads or processes) don't lose each other.
    pub(crate) fn lock(&self) -> std::io::Result<ConfigLock> {
        std::fs::create_dir_all(&self.dir)?;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join(".lock"))?;
        file.lock()?;
        Ok(ConfigLock(file))
    }

    /// The config directory.
    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// The file `name` in the config directory.
    pub(crate) fn file_named(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// The config file: `config.toml` in the config directory.
    pub fn file(&self) -> PathBuf {
        self.dir.join(FILE_NAME)
    }

    fn space(&self, name: &str, path: &str, default: bool, mcp: McpAccess) -> Space {
        Space::new(name, path, &self.home, default, mcp)
    }
}

/// The config lock; released when dropped (the file closes).
pub(crate) struct ConfigLock(#[allow(dead_code)] std::fs::File);

/// Replaces `dir/name` with `text` through a hidden temp file of its own
/// in `dir` and a rename, so a reader never sees half a file, and synced
/// (`durable`), so a power cut leaves the old text or the new.
pub(crate) fn write_atomically(dir: &Path, name: &str, text: &str) -> std::io::Result<()> {
    crate::platform::persist(synced_temp(dir, name, text)?, &dir.join(name))?;
    crate::durable::sync_folder(dir);
    Ok(())
}

/// `write_atomically` for what slate can make again: not synced, so quick
/// on any disk, but after a power cut the file may be empty.
pub(crate) fn write_unsynced(dir: &Path, name: &str, text: &str) -> std::io::Result<()> {
    crate::platform::persist(temp_with(dir, name, text)?, &dir.join(name))
}

/// [`temp_with`], its text on the disk before it takes `name`'s place.
pub(crate) fn synced_temp(
    dir: &Path,
    name: &str,
    text: &str,
) -> std::io::Result<tempfile::NamedTempFile> {
    let temp = temp_with(dir, name, text)?;
    crate::durable::sync_file(temp.as_file())?;
    Ok(temp)
}

/// A hidden temp file in `dir` holding `text`, to become `name` there.
pub(crate) fn temp_with(
    dir: &Path,
    name: &str,
    text: &str,
) -> std::io::Result<tempfile::NamedTempFile> {
    use std::io::Write;
    let mut temp = tempfile::Builder::new()
        .prefix(&format!(".{name}."))
        .suffix(".partial")
        .tempfile_in(dir)?;
    temp.write_all(text.as_bytes())?;
    Ok(temp)
}

/// Makes `dir/name` holding `text` through a hidden temp file and a link,
/// so a reader never sees half a file and a file already there is never
/// written over (`AlreadyExists`), even by a write racing this one.
pub(crate) fn create_atomically(dir: &Path, name: &str, text: &str) -> std::io::Result<()> {
    synced_temp(dir, name, text)?
        .persist_noclobber(dir.join(name))
        .map_err(|e| e.error)?;
    Ok(())
}

pub(crate) enum TableError {
    Read(std::io::Error),
    Parse(toml::de::Error),
}

#[derive(Deserialize)]
struct ConfigFile {
    #[serde(default)]
    space: Vec<SpaceEntry>,
    #[serde(default)]
    agents: AgentsTable,
}

/// `[agents] computer` (the rest is `settings`'s): every Space knows it.
#[derive(Default, Deserialize)]
struct AgentsTable {
    #[serde(default)]
    computer: String,
}

#[derive(Deserialize, Serialize)]
struct SpaceEntry {
    name: String,
    path: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    default: bool,
    #[serde(default, skip_serializing_if = "McpAccess::is_read_write")]
    mcp: McpAccess,
    /// A table, so last in TOML.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    repos: BTreeMap<String, String>,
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

/// `path` with a leading `~/` as `home`.
pub fn expand(path: &str, home: &Path) -> PathBuf {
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

/// Space names appear in `slate://<space>/…` links (see `docs/space-format/links.md`).
pub(crate) fn is_valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    let starts_well = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    starts_well
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !matches!(name, "page" | "open")
}

/// A Page deleted by [`SpacesConfig::trash_page`]: its path and where its
/// copy is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trashed {
    pub path: crate::pages::PagePath,
    pub copy: PathBuf,
}

/// One Space: a name and the folder it lives in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Space {
    name: String,
    path: PathBuf,
    written_path: String,
    default: bool,
    mcp: McpAccess,
    repos: BTreeMap<String, String>,
    computer: String,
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
            repos: BTreeMap::new(),
            computer: crate::claim::computer_name(""),
        }
    }

    /// This computer's name, as the tickets it builds say it (`[agents]
    /// computer`, else the system's).
    pub fn computer(&self) -> &str {
        &self.computer
    }

    /// Where each project's repo is on this computer, as written, by slug,
    /// for those not where `_config.md` (which syncs) says: `[space.repos]`.
    pub fn repos_here(&self) -> &BTreeMap<String, String> {
        &self.repos
    }

    /// The Space as if it were at `path`: a private project's repository.
    pub(crate) fn at(&self, path: PathBuf) -> Self {
        Self {
            path,
            ..self.clone()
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

    /// Whether the Space's folder is there.
    pub fn exists(&self) -> bool {
        self.path.is_dir()
    }

    /// Creates the Space's folder (and its parents) and makes it a git
    /// repository with `git init`, unless it already is one. Files already
    /// there are kept.
    pub fn create(&self) -> Result<(), SpacesError> {
        let failed = |problem: String| SpacesError::Create {
            name: self.name.clone(),
            path: self.path.clone(),
            problem,
        };
        std::fs::create_dir_all(&self.path).map_err(|e| failed(e.to_string()))?;
        if self.path.join(".git").exists() {
            return Ok(());
        }
        let out = crate::platform::command("git")
            .args(["-c", "core.fsmonitor=false", "init", "--quiet"])
            .current_dir(&self.path)
            .output()
            .map_err(|e| failed(format!("can't run git: {e}")))?;
        if !out.status.success() {
            return Err(failed(format!(
                "git init failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(())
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
    #[error("can't create the Space `{name}` at {}: {problem}", path.display())]
    Create {
        name: String,
        path: PathBuf,
        problem: String,
    },
    #[error("can't write in slate's folder ({}): {source}", path.display())]
    Folder {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(
        "$HOME isn't set (on Windows: $USERPROFILE), so slate can't find ~/.config/slate (or set $SLATE_CONFIG_DIR)"
    )]
    NoHome,
}

/// `dir`, created if missing.
fn created(dir: PathBuf) -> Result<PathBuf, SpacesError> {
    std::fs::create_dir_all(&dir).map_err(|source| SpacesError::Folder {
        path: dir.clone(),
        source,
    })?;
    Ok(dir)
}

/// The home folder slate works from: `$HOME`, and on Windows
/// `$USERPROFILE` when no shell has set a `$HOME`.
fn home_dir() -> Option<std::ffi::OsString> {
    home_from(|key| std::env::var_os(key), cfg!(windows))
}

/// [`home_dir`] from any environment lookup and platform, so a test can
/// give both: `$HOME` first, `$USERPROFILE` the Windows fallback.
fn home_from(
    get: impl Fn(&str) -> Option<std::ffi::OsString>,
    windows: bool,
) -> Option<std::ffi::OsString> {
    if windows {
        get("HOME").or_else(|| get("USERPROFILE"))
    } else {
        get("HOME")
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::home_from;

    /// `$HOME` everywhere; on Windows `$USERPROFILE` when there is none
    /// (cmd and PowerShell don't set `$HOME`), and `$HOME` still wins.
    #[test]
    fn home_is_home_and_on_windows_userprofile_too() {
        let both = |key: &str| -> Option<OsString> {
            match key {
                "HOME" => Some("/me".into()),
                "USERPROFILE" => Some("C:\\me".into()),
                _ => None,
            }
        };
        let profile_only = |key: &str| (key == "USERPROFILE").then(|| OsString::from("C:\\me"));

        assert_eq!(home_from(both, false), Some("/me".into()));
        assert_eq!(home_from(both, true), Some("/me".into()), "$HOME first");
        assert_eq!(home_from(profile_only, true), Some("C:\\me".into()));
        assert_eq!(home_from(profile_only, false), None, "no $HOME, no home");
        assert_eq!(home_from(|_| None, true), None);
    }
}
