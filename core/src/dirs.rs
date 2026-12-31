//! Where slate keeps things outside a Space, decided in one place.
//!
//! - The **cache root** holds only what slate can rebuild, since the system
//!   may empty it (macOS empties `~/Library/Caches` when the disk is low):
//!   each Space's search index and semantic vectors
//!   (`<cache root>/<space>/`), the semantic model (`.models`) and agent
//!   presence (`.presence`).
//! - The **data root** holds what you'd want back: each Space's trash,
//!   conflict copies and REVIEW state (`<data root>/<space>/`), the plans'
//!   run logs (`runs`) and slate's copy of the sw plugin it ships
//!   (`.plugin`, dot-named so no Space's folder can be it).
//!
//! The roots are the platform's own folders under the home directory
//! ([`Dirs::under_home`]): `~/Library/Caches/slate` and
//! `~/Library/Application Support/slate` on macOS, `~/.cache/slate` and
//! `~/.local/share/slate` elsewhere (XDG's defaults), and on Windows
//! `%LOCALAPPDATA%\slate` and `%APPDATA%\slate` (falling back under the
//! home folder). [`Dirs::from_env`] lets the environment move them:
//! `slate` in `$XDG_CACHE_HOME`/`$XDG_DATA_HOME` or in
//! `%LOCALAPPDATA%`/`%APPDATA%`, then `$SLATE_CACHE_DIR`/`$SLATE_DATA_DIR`,
//! which win and are the roots themselves.
//!
//! [`Dirs::migrate`] moves durable files an older slate left in the cache
//! root across to the data root; [`Dirs::migrate_misplaced`] brings in what
//! 0.2.0 wrote straight into the platform's folders.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

/// The run logs' folder, in the data root.
const RUNS: &str = "runs";
/// What a Space keeps in its data folder: folders of copies and files.
const SPACE_DURABLE_DIRS: [&str; 2] = ["trash", "conflicts"];
const SPACE_DURABLE_FILES: [&str; 1] = ["review.json"];

/// The variables that name the platform's cache and data folders: XDG's on
/// Linux and the rest. macOS has none, its places are the fixed ones under `~`.
const PLATFORM_VARS: (Option<&str>, Option<&str>) = if cfg!(windows) {
    (Some("LOCALAPPDATA"), Some("APPDATA"))
} else if cfg!(target_os = "macos") {
    (None, None)
} else {
    (Some("XDG_CACHE_HOME"), Some("XDG_DATA_HOME"))
};

/// The cache root and the data root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    cache_root: PathBuf,
    data_root: PathBuf,
    /// The platform's cache and data folders, when the environment named
    /// them: 0.2.0 took these for the roots ([`Self::migrate_misplaced`]).
    named_cache: Option<PathBuf>,
    named_data: Option<PathBuf>,
}

/// What [`Dirs::migrate`] did: the files it moved (where they are now) and
/// those it left in the cache because the data root already had one there.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Migrated {
    pub moved: Vec<PathBuf>,
    pub left: Vec<PathBuf>,
}

impl Dirs {
    /// The platform's own places under `home` (the module comment): the
    /// macOS Library folders, XDG's `~/.cache` and `~/.local/share`
    /// elsewhere, and on Windows `AppData/Local` and `AppData/Roaming`.
    /// The environment is not read here: [`Self::from_env`] does that.
    pub fn under_home(home: &Path) -> Self {
        #[cfg(target_os = "macos")]
        let (cache, data) = (
            home.join("Library/Caches/slate"),
            home.join("Library/Application Support/slate"),
        );
        #[cfg(windows)]
        let (cache, data) = (
            home.join("AppData/Local/slate"),
            home.join("AppData/Roaming/slate"),
        );
        #[cfg(not(any(target_os = "macos", windows)))]
        let (cache, data) = (home.join(".cache/slate"), home.join(".local/share/slate"));
        Self {
            cache_root: cache,
            data_root: data,
            named_cache: None,
            named_data: None,
        }
    }

    pub fn with_cache_root(self, root: impl Into<PathBuf>) -> Self {
        Self {
            cache_root: root.into(),
            ..self
        }
    }

    pub fn with_data_root(self, root: impl Into<PathBuf>) -> Self {
        Self {
            data_root: root.into(),
            ..self
        }
    }

    /// `under_home(home)`, with the platform's own environment moving the
    /// roots when it names its folders (`$XDG_CACHE_HOME`/`$XDG_DATA_HOME`,
    /// or `%LOCALAPPDATA%`/`%APPDATA%` on Windows; macOS has none): slate's
    /// root is `slate` in them. `$SLATE_CACHE_DIR`/`$SLATE_DATA_DIR` win,
    /// and are the roots as they are.
    pub fn from_env(home: &Path) -> Self {
        Self::from_vars(home, |name| std::env::var_os(name))
    }

    /// [`Self::from_env`] with the environment passed in. An empty or
    /// relative platform folder counts as not set, as XDG asks.
    pub fn from_vars(home: &Path, var: impl Fn(&str) -> Option<OsString>) -> Self {
        let named = |name: Option<&str>| {
            name.and_then(&var)
                .map(PathBuf::from)
                .filter(|dir| dir.is_absolute())
        };
        let own = |name: &str| var(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let (cache, data) = PLATFORM_VARS;
        let mut dirs = Self::under_home(home);
        dirs.named_cache = named(cache);
        dirs.named_data = named(data);
        if let Some(root) = own("SLATE_CACHE_DIR") {
            dirs.cache_root = root;
            dirs.named_cache = None;
        } else if let Some(named) = &dirs.named_cache {
            dirs.cache_root = named.join("slate");
        }
        if let Some(root) = own("SLATE_DATA_DIR") {
            dirs.data_root = root;
            dirs.named_data = None;
        } else if let Some(named) = &dirs.named_data {
            dirs.data_root = named.join("slate");
        }
        dirs
    }

    pub fn cache_root(&self) -> &Path {
        &self.cache_root
    }

    pub fn data_root(&self) -> &Path {
        &self.data_root
    }

    /// Rebuildable: agent presence, `<cache root>/.presence`.
    pub fn presence_dir(&self) -> PathBuf {
        self.cache_root.join(".presence")
    }

    /// Rebuildable (downloaded again): the semantic model, `<cache root>/.models`.
    pub fn models_dir(&self) -> PathBuf {
        self.cache_root.join(".models")
    }

    /// Durable: the plans' run logs, `<data root>/runs`.
    pub fn runs_dir(&self) -> PathBuf {
        self.data_root.join(RUNS)
    }

    /// slate's copy of the sw plugin it ships, `<data root>/.plugin`
    /// (`crate::sw_plugin`). Dot-named: a Space called `plugin` keeps its
    /// own `<data root>/plugin`.
    pub fn sw_plugin_dir(&self) -> PathBuf {
        self.data_root.join(".plugin")
    }

    /// Durable: slate's key and known hosts for the user's own servers,
    /// `<data root>/.server` (`crate::server`).
    pub fn server_dir(&self) -> PathBuf {
        self.data_root.join(".server")
    }

    /// Rebuildable: a Space's indexes, `<cache root>/<space>`.
    pub fn space_cache(&self, space: &str) -> PathBuf {
        self.cache_root.join(space)
    }

    /// Durable: a Space's trash, conflicts and REVIEW state, `<data root>/<space>`.
    pub fn space_data(&self, space: &str) -> PathBuf {
        self.data_root.join(space)
    }

    /// Moves the durable files an older slate kept in the cache root (run
    /// logs, and each Space folder's `trash/`, `conflicts/` and
    /// `review.json`) to the same places under the data root. A file the
    /// data root already has is never overwritten: the cache's copy is left
    /// where it is. Emptied folders are removed, so a second run finds
    /// nothing to do. Safe to run from the app and `slate mcp` at once.
    pub fn migrate(&self) -> io::Result<Migrated> {
        let mut done = Migrated::default();
        let entries = match std::fs::read_dir(&self.cache_root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(done),
            Err(e) => return Err(e),
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') || !entry.file_type()?.is_dir() {
                continue;
            }
            let from = entry.path();
            let to = self.data_root.join(&name);
            if name == RUNS {
                move_files(&from, &to, false, &mut done)?;
            }
            for dir in SPACE_DURABLE_DIRS {
                move_files(&from.join(dir), &to.join(dir), true, &mut done)?;
                remove_if_empty(&from.join(dir));
            }
            for file in SPACE_DURABLE_FILES {
                move_file(&from.join(file), &to.join(file), &mut done)?;
            }
            remove_if_empty(&from);
        }
        Ok(done)
    }

    /// 0.2.0 forgot the `slate` folder when the environment named the
    /// platform's (always, on Windows), and wrote straight into it. This
    /// moves what is worth keeping to the roots: run logs, the `spaces`'
    /// trash, conflicts and REVIEW state, and the downloaded models. The
    /// folder is shared with other apps, so only files slate names like
    /// that are touched, and nothing is overwritten.
    pub fn migrate_misplaced(&self, spaces: &[&str]) -> io::Result<Migrated> {
        let mut done = Migrated::default();
        if let Some(old) = &self.named_data {
            let runs = old.join(RUNS);
            for entry in std::fs::read_dir(&runs).into_iter().flatten().flatten() {
                let file = entry.path();
                if file
                    .extension()
                    .is_some_and(|e| e == "jsonl" || e == "session")
                {
                    move_file(&file, &self.runs_dir().join(entry.file_name()), &mut done)?;
                }
            }
            remove_if_empty(&runs);
            // A Space named `slate` had the folder that is the root now.
            for space in spaces.iter().filter(|s| old.join(s) != self.data_root) {
                let (from, to) = (old.join(space), self.space_data(space));
                for dir in SPACE_DURABLE_DIRS {
                    move_files(&from.join(dir), &to.join(dir), true, &mut done)?;
                    remove_if_empty(&from.join(dir));
                }
                for file in SPACE_DURABLE_FILES {
                    move_file(&from.join(file), &to.join(file), &mut done)?;
                }
                remove_if_empty(&from);
            }
        }
        if let Some(old) = &self.named_cache {
            let models = old.join(".models");
            for entry in std::fs::read_dir(&models).into_iter().flatten().flatten() {
                let to = self.models_dir().join(entry.file_name());
                // Hugging Face's folder names, as the embedder downloads them.
                if entry.file_name().to_string_lossy().starts_with("models--") && !to.exists() {
                    std::fs::create_dir_all(self.models_dir())?;
                    std::fs::rename(entry.path(), &to)?;
                    done.moved.push(to);
                }
            }
            remove_if_empty(&models);
        }
        Ok(done)
    }
}

/// Moves the files in `from` (and, if `deep`, its folders) to `to`.
fn move_files(from: &Path, to: &Path, deep: bool, done: &mut Migrated) -> io::Result<()> {
    let entries = match std::fs::read_dir(from) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let entry = entry?;
        let kind = entry.file_type()?;
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if kind.is_file() {
            move_file(&src, &dst, done)?;
        } else if kind.is_dir() && deep {
            move_files(&src, &dst, deep, done)?;
            remove_if_empty(&src);
        }
    }
    Ok(())
}

/// Moves one file without overwriting: a hard link then removing the
/// original, else (another volume) a copy that must be new.
fn move_file(from: &Path, to: &Path, done: &mut Migrated) -> io::Result<()> {
    if !from.is_file() {
        return Ok(());
    }
    if to.exists() {
        done.left.push(from.to_path_buf());
        return Ok(());
    }
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let linked = match std::fs::hard_link(from, to) {
        // Another volume: copy instead.
        Err(e)
            if !matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::AlreadyExists
            ) =>
        {
            copy_new(from, to)
        }
        linked => linked,
    };
    match linked {
        Ok(()) => {}
        // Gone or taken meanwhile: the other process moved it.
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            done.left.push(from.to_path_buf());
            return Ok(());
        }
        Err(e) => return Err(e),
    }
    match std::fs::remove_file(from) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    done.moved.push(to.to_path_buf());
    Ok(())
}

fn copy_new(from: &Path, to: &Path) -> io::Result<()> {
    write_new(&mut std::fs::File::open(from)?, to)
}

/// Writes `src` to `to`, which must be new, so that `to` only ever appears
/// whole: into a temp file beside it, synced, then linked to `to` (which
/// fails rather than overwrite). The temp file is removed either way.
fn write_new(src: &mut impl io::Read, to: &Path) -> io::Result<()> {
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    let temp = to.with_file_name(format!(".{name}.{}.migrating", std::process::id()));
    let written = (|| {
        let mut dst = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        io::copy(src, &mut dst)?;
        dst.sync_all()?;
        std::fs::hard_link(&temp, to)
    })();
    let _ = std::fs::remove_file(&temp);
    written
}

fn remove_if_empty(dir: &Path) {
    // Fails, harmlessly, while anything is left in it.
    let _ = std::fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gives `partial`, then fails: a copy cut off partway.
    struct FailsPartway(Option<&'static [u8]>);

    impl io::Read for FailsPartway {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.0.take() {
                Some(partial) => {
                    buf[..partial.len()].copy_from_slice(partial);
                    Ok(partial.len())
                }
                None => Err(io::Error::other("disk gone")),
            }
        }
    }

    #[test]
    fn a_copy_that_fails_partway_leaves_nothing_and_the_next_start_migrates() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under_home(tmp.path());
        let old = dirs.cache_root().join("notes/review.json");
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(&old, "{\"all\": true}").unwrap();
        let new = dirs.data_root().join("notes/review.json");
        std::fs::create_dir_all(new.parent().unwrap()).unwrap();

        let cut = write_new(&mut FailsPartway(Some(b"{\"al")), &new);

        assert!(cut.is_err());
        let left: Vec<_> = std::fs::read_dir(new.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert!(left.is_empty(), "no partial or temp file: {left:?}");
        let done = dirs.migrate().unwrap();
        assert_eq!(done.moved, vec![new.clone()]);
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "{\"all\": true}");
    }
}
