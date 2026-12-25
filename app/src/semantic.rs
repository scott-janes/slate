//! Semantic search in the app: the embedder (loaded once semantic search
//! is on), each Space's vectors (slate-core `SemanticIndex`, opened the
//! first time they are searched or warmed, then kept current from the
//! watcher's batches, like the full-text index), and turning it on (the
//! model's download, with progress) and off. `[semantic] enabled` is set
//! only here: `save_settings` keeps whatever is saved.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use slate_core::minilm::{self, MODEL, MODEL_BYTES};
use slate_core::search::SearchResults;
use slate_core::semantic::{Embedder, SemanticIndex};
use slate_core::spaces::{Space, SpacesConfig};
use slate_core::watcher::Change;

type CommandResult<T> = Result<T, String>;

/// What Settings shows about semantic search.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SemanticStatus {
    pub enabled: bool,
    /// The model's name: `all-MiniLM-L6-v2`.
    pub model: &'static str,
    /// What the download weighs.
    pub bytes: u64,
    pub downloaded: bool,
    /// Bytes so far while it downloads.
    pub downloading: Option<u64>,
    /// Where the model is kept.
    pub folder: String,
}

/// One Space's vectors, opened on first use.
type Slot = Arc<Mutex<Option<SemanticIndex>>>;

pub struct SpaceSemantic {
    /// `SLATE_EMBEDDER=fake`: the fake embedder, no download.
    fake: bool,
    embedder: Mutex<Option<Arc<dyn Embedder>>>,
    indexes: Mutex<HashMap<String, Slot>>,
    downloading: Mutex<Option<u64>>,
}

impl SpaceSemantic {
    pub fn new(fake: bool) -> Self {
        Self {
            fake,
            embedder: Mutex::new(None),
            indexes: Mutex::new(HashMap::new()),
            downloading: Mutex::new(None),
        }
    }

    pub fn status(&self, config: &SpacesConfig) -> SemanticStatus {
        let enabled = config
            .load_settings()
            .map(|s| s.semantic.enabled)
            .unwrap_or(false);
        SemanticStatus {
            enabled,
            model: MODEL,
            bytes: MODEL_BYTES,
            downloaded: minilm::is_downloaded(config, self.fake),
            downloading: *self.downloading.lock().unwrap(),
            folder: minilm::models_dir(config).display().to_string(),
        }
    }

    /// The embedder, loaded the first time (an error while off or not downloaded).
    fn embedder(&self, config: &SpacesConfig) -> CommandResult<Arc<dyn Embedder>> {
        let settings = config.load_settings().map_err(|e| e.to_string())?;
        if !settings.semantic.enabled {
            return Err(minilm::Unavailable::Off.to_string());
        }
        let mut embedder = self.embedder.lock().unwrap();
        if let Some(e) = embedder.as_ref() {
            return Ok(e.clone());
        }
        let loaded =
            minilm::embedder(config, &settings.semantic, self.fake).map_err(|e| e.to_string())?;
        *embedder = Some(loaded.clone());
        Ok(loaded)
    }

    fn slot(&self, space: &str) -> Slot {
        self.indexes
            .lock()
            .unwrap()
            .entry(space.to_string())
            .or_default()
            .clone()
    }

    /// Runs `f` on Space `space`'s vectors, opening them (catching up) if needed.
    fn with_index<T>(
        &self,
        config: &SpacesConfig,
        space: &str,
        f: impl FnOnce(&SemanticIndex) -> CommandResult<T>,
    ) -> CommandResult<T> {
        let embedder = self.embedder(config)?;
        let slot = self.slot(space);
        let mut index = slot.lock().unwrap();
        if index.is_none() {
            let spaces = config.load().map_err(|e| e.to_string())?;
            let s: &Space = spaces.get(Some(space)).map_err(|e| e.to_string())?;
            *index = Some(SemanticIndex::open(config, s, embedder).map_err(|e| e.to_string())?);
        }
        f(index.as_ref().expect("opened above"))
    }

    /// The Pages of Space `space` closest in meaning to `query`, best first.
    pub fn search(
        &self,
        config: &SpacesConfig,
        space: &str,
        query: &str,
        limit: usize,
    ) -> CommandResult<SearchResults> {
        self.with_index(config, space, |i| {
            i.search(query, limit).map_err(|e| e.to_string())
        })
    }

    /// The Pages of Space `space` most like the Page at `path`.
    pub fn similar(
        &self,
        config: &SpacesConfig,
        space: &str,
        path: &str,
        limit: usize,
    ) -> CommandResult<SearchResults> {
        self.with_index(config, space, |i| {
            i.similar(path, limit).map_err(|e| e.to_string())
        })
    }

    /// Opens Space `space`'s vectors (embedding what changed) if semantic search is on.
    pub fn warm(&self, config: &SpacesConfig, space: &str) -> CommandResult<()> {
        if !config
            .load_settings()
            .map(|s| s.semantic.enabled)
            .unwrap_or(false)
        {
            return Ok(());
        }
        self.with_index(config, space, |_| Ok(()))
    }

    /// Closes Space `space`'s vectors; the next use opens them again.
    pub fn forget(&self, space: &str) {
        self.indexes.lock().unwrap().remove(space);
    }

    /// Follows a batch of changes in Space `space` (nothing until its vectors are open).
    pub fn follow(&self, config: &SpacesConfig, space: &str, changes: &[Change]) {
        let Some(slot) = self.indexes.lock().unwrap().get(space).cloned() else {
            return;
        };
        let mut index = slot.lock().unwrap();
        let Some(index) = index.as_mut() else {
            return;
        };
        let updated = config.load().map_err(|e| e.to_string()).and_then(|spaces| {
            let s = spaces.get(Some(space)).map_err(|e| e.to_string())?;
            index.update(s, changes).map_err(|e| e.to_string())
        });
        if let Err(e) = updated {
            eprintln!("slate: semantic index of `{space}` not updated: {e}");
        }
    }

    /// Turns semantic search on: downloads the model if it isn't there
    /// (`progress(bytes so far, of)` as it comes), loads it, then saves
    /// `[semantic] enabled = true`. Nothing is saved if the download fails.
    pub fn enable(
        &self,
        config: &SpacesConfig,
        progress: &(dyn Fn(u64, u64) + Sync),
    ) -> CommandResult<SemanticStatus> {
        {
            let mut downloading = self.downloading.lock().unwrap();
            if downloading.is_some() {
                return Err("the model is already downloading".to_string());
            }
            *downloading = Some(0);
        }
        let fetched = minilm::download(config, self.fake, &|got, of| {
            *self.downloading.lock().unwrap() = Some(got);
            progress(got, of);
        });
        *self.downloading.lock().unwrap() = None;
        fetched?;
        let mut settings = config.load_settings().map_err(|e| e.to_string())?;
        settings.semantic.enabled = true;
        config.save_settings(&settings).map_err(|e| e.to_string())?;
        self.embedder(config)?;
        Ok(self.status(config))
    }

    /// Turns semantic search off; the model and vectors stay in the cache.
    pub fn disable(&self, config: &SpacesConfig) -> CommandResult<SemanticStatus> {
        let mut settings = config.load_settings().map_err(|e| e.to_string())?;
        settings.semantic.enabled = false;
        config.save_settings(&settings).map_err(|e| e.to_string())?;
        *self.embedder.lock().unwrap() = None;
        self.indexes.lock().unwrap().clear();
        Ok(self.status(config))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slate_core::watcher::{ChangeKind, Origin};

    fn config(root: &std::path::Path) -> SpacesConfig {
        let space = root.join("notes");
        std::fs::create_dir_all(&space).unwrap();
        std::fs::write(space.join("cat.md"), "# Cat\n\nThe cat sleeps.\n").unwrap();
        std::fs::write(space.join("river.md"), "# River\n\nAn otter swims.\n").unwrap();
        std::fs::create_dir_all(root.join("config")).unwrap();
        std::fs::write(
            root.join("config/config.toml"),
            format!(
                "[[space]]\nname = \"notes\"\npath = \"{}\"\n",
                space.display()
            ),
        )
        .unwrap();
        SpacesConfig::new(root.join("config"), root.join("home"))
            .with_cache_root(root.join("cache"))
    }

    fn paths(results: SearchResults) -> Vec<String> {
        results.hits.into_iter().map(|h| h.path).collect()
    }

    #[test]
    fn off_by_default_and_searching_says_so() {
        let root = tempfile::tempdir().unwrap();
        let config = config(root.path());
        let semantic = SpaceSemantic::new(true);

        let status = semantic.status(&config);
        assert!(!status.enabled);
        assert_eq!(status.model, "all-MiniLM-L6-v2");
        assert_eq!(status.bytes, 91_102_036);
        assert!(
            semantic
                .search(&config, "notes", "cat", 10)
                .unwrap_err()
                .contains("semantic search is off")
        );
        // Warming does nothing while off.
        semantic.warm(&config, "notes").unwrap();
        assert!(!root.path().join("cache/notes/semantic").exists());
    }

    #[test]
    fn turning_it_on_reports_progress_saves_the_setting_and_searches() {
        let root = tempfile::tempdir().unwrap();
        let config = config(root.path());
        let semantic = SpaceSemantic::new(true);
        let seen = Mutex::new(Vec::new());

        let status = semantic
            .enable(&config, &|got, of| seen.lock().unwrap().push((got, of)))
            .unwrap();

        assert!(status.enabled);
        assert_eq!(status.downloading, None);
        assert_eq!(
            seen.lock().unwrap().last(),
            Some(&(MODEL_BYTES, MODEL_BYTES))
        );
        assert!(config.load_settings().unwrap().semantic.enabled);
        assert_eq!(
            paths(semantic.search(&config, "notes", "otter", 10).unwrap()),
            ["river.md"]
        );
        assert!(root.path().join("cache/notes/semantic").is_dir());
    }

    #[test]
    fn follows_batches_and_lists_similar_pages() {
        let root = tempfile::tempdir().unwrap();
        let config = config(root.path());
        let semantic = SpaceSemantic::new(true);
        semantic.enable(&config, &|_, _| {}).unwrap();
        semantic.warm(&config, "notes").unwrap();

        std::fs::write(root.path().join("notes/kitten.md"), "The cat naps.\n").unwrap();
        semantic.follow(
            &config,
            "notes",
            &[Change {
                path: "kitten.md".to_string(),
                kind: ChangeKind::Added,
                origin: Origin::Outside,
            }],
        );

        assert_eq!(
            paths(semantic.similar(&config, "notes", "cat.md", 10).unwrap()),
            ["kitten.md"]
        );
    }

    #[test]
    fn turning_it_off_saves_the_setting_and_stops_searching() {
        let root = tempfile::tempdir().unwrap();
        let config = config(root.path());
        let semantic = SpaceSemantic::new(true);
        semantic.enable(&config, &|_, _| {}).unwrap();

        let status = semantic.disable(&config).unwrap();

        assert!(!status.enabled);
        assert!(!config.load_settings().unwrap().semantic.enabled);
        assert!(semantic.search(&config, "notes", "cat", 10).is_err());
    }
}
