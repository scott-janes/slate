//! Where slate keeps things outside a Space, decided in one place.
//!
//! - The **cache root** (`~/Library/Caches/slate`, `$SLATE_CACHE_DIR`) holds
//!   only what slate can rebuild, since macOS may empty Caches: each Space's
//!   search index and semantic vectors (`<cache root>/<space>/`), the
//!   semantic model (`.models`) and agent presence (`.presence`).
//! - The **data root** (`~/Library/Application Support/slate`,
//!   `$SLATE_DATA_DIR`) holds what you'd want back: each Space's trash,
//!   conflict copies and REVIEW state (`<data root>/<space>/`) and the plans'
//!   run logs (`runs`).

use std::path::{Path, PathBuf};

/// The cache root, under the home directory.
const CACHE_ROOT: &str = "Library/Caches/slate";
/// The data root, under the home directory.
const DATA_ROOT: &str = "Library/Application Support/slate";
/// The run logs' folder, in the data root.
const RUNS: &str = "runs";

/// The cache root and the data root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    cache_root: PathBuf,
    data_root: PathBuf,
}

impl Dirs {
    /// The macOS places under `home`.
    pub fn under_home(home: &Path) -> Self {
        Self {
            cache_root: home.join(CACHE_ROOT),
            data_root: home.join(DATA_ROOT),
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

    /// `under_home(home)`, with `$SLATE_CACHE_DIR` and `$SLATE_DATA_DIR`
    /// moving the roots when set.
    pub fn from_env(home: &Path) -> Self {
        let dirs = Self::under_home(home);
        let dirs = match std::env::var_os("SLATE_CACHE_DIR") {
            Some(root) => dirs.with_cache_root(root),
            None => dirs,
        };
        match std::env::var_os("SLATE_DATA_DIR") {
            Some(root) => dirs.with_data_root(root),
            None => dirs,
        }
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

    /// Rebuildable: a Space's indexes, `<cache root>/<space>`.
    pub fn space_cache(&self, space: &str) -> PathBuf {
        self.cache_root.join(space)
    }

    /// Durable: a Space's trash, conflicts and REVIEW state, `<data root>/<space>`.
    pub fn space_data(&self, space: &str) -> PathBuf {
        self.data_root.join(space)
    }
}
