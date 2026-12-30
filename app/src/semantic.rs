//! Semantic search in the app: the embedder (loaded once semantic search
//! is on), each Space's vectors (slate-core `SemanticIndex`, opened the
//! first time they are searched or warmed, then kept current from the
//! watcher's batches, like the full-text index), and turning it on (the
//! model's download, with progress) and off. `[semantic] enabled` is set
//! only here: `save_settings` keeps whatever is saved.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use slate_core::sync::Locked;

use serde::Serialize;
use slate_core::embedding;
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
    pub model: String,
    /// What the download weighs.
    pub bytes: u64,
    pub downloaded: bool,
    /// Bytes so far while it downloads.
    pub downloading: Option<u64>,
    /// Where the models are kept.
    pub folder: String,
}

/// One model of Settings → Search's list.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SemanticModelRow {
    pub id: String,
    /// As the list shows it (id, what it is for, its size).
    pub label: String,
    pub dims: usize,
    pub bytes: u64,
    pub downloaded: bool,
    /// The one `[semantic] model` names.
    pub active: bool,
}

/// One Space's vectors, opened on first use.
type Slot = Arc<Mutex<Option<SemanticIndex>>>;

pub struct SpaceSemantic {
    /// `SLATE_EMBEDDER=fake`: the fake embedder, no download.
    fake: bool,
    embedder: Mutex<Option<Arc<dyn Embedder>>>,
    indexes: Mutex<HashMap<String, Slot>>,
    /// The Spaces whose vectors are open (embedded and caught up): see `indexing`.
    open: Mutex<HashSet<String>>,
    downloading: Mutex<Option<u64>>,
}

impl SpaceSemantic {
    pub fn new(fake: bool) -> Self {
        Self {
            fake,
            embedder: Mutex::new(None),
            indexes: Mutex::new(HashMap::new()),
            open: Mutex::new(HashSet::new()),
            downloading: Mutex::new(None),
        }
    }

    pub fn status(&self, config: &SpacesConfig) -> SemanticStatus {
        let settings = config.load_settings().unwrap_or_default();
        let active = embedding::active(&settings.semantic);
        SemanticStatus {
            enabled: settings.semantic.enabled,
            model: active.id.to_string(),
            bytes: active.bytes,
            downloaded: self.fake || embedding::is_downloaded(config, active.id),
            downloading: *self.downloading.locked(),
            folder: embedding::models_dir(config).display().to_string(),
        }
    }

    /// The embedder, loaded the first time (an error while off or not downloaded).
    fn embedder(&self, config: &SpacesConfig) -> CommandResult<Arc<dyn Embedder>> {
        let settings = config.load_settings().map_err(|e| e.to_string())?;
        if !settings.semantic.enabled {
            let m = embedding::active(&settings.semantic);
            return Err(embedding::Unavailable::Off {
                model: m.id,
                mb: m.mb(),
            }
            .to_string());
        }
        let mut embedder = self.embedder.locked();
        if let Some(e) = embedder.as_ref() {
            return Ok(e.clone());
        }
        let loaded = embedding::embedder(config, &settings.semantic, self.fake)
            .map_err(|e| e.to_string())?;
        *embedder = Some(loaded.clone());
        Ok(loaded)
    }

    fn slot(&self, space: &str) -> Slot {
        self.indexes
            .locked()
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
        let mut index = slot.locked();
        if index.is_none() {
            let spaces = config.load().map_err(|e| e.to_string())?;
            let s: &Space = spaces.get(Some(space)).map_err(|e| e.to_string())?;
            *index = Some(SemanticIndex::open(config, s, embedder).map_err(|e| e.to_string())?);
            // Unless they were forgotten meanwhile: the next use opens them again.
            if self
                .indexes
                .locked()
                .get(space)
                .is_some_and(|s| Arc::ptr_eq(s, &slot))
            {
                self.open.locked().insert(space.to_string());
            }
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

    /// Whether a semantic search of Space `space` would wait for its
    /// vectors to be embedded or caught up: semantic search is on and they
    /// aren't open yet (or are being opened now). Never waits itself, and a
    /// search or batch over open vectors isn't indexing.
    pub fn indexing(&self, config: &SpacesConfig, space: &str) -> bool {
        let on = config
            .load_settings()
            .map(|s| s.semantic.enabled)
            .unwrap_or(false);
        on && !self.open.locked().contains(space)
    }

    /// Closes Space `space`'s vectors; the next use opens them again.
    pub fn forget(&self, space: &str) {
        self.indexes.locked().remove(space);
        self.open.locked().remove(space);
    }

    /// Follows a batch of changes in Space `space` (nothing until its vectors are open).
    pub fn follow(&self, config: &SpacesConfig, space: &str, changes: &[Change]) {
        let Some(slot) = self.indexes.locked().get(space).cloned() else {
            return;
        };
        let mut index = slot.locked();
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
            let mut downloading = self.downloading.locked();
            if downloading.is_some() {
                return Err("the model is already downloading".to_string());
            }
            *downloading = Some(0);
        }
        let settings = config.load_settings().map_err(|e| e.to_string())?;
        let id = embedding::resolve(&settings.semantic).to_string();
        let fetched = embedding::download(config, &id, self.fake, &|got, of| {
            *self.downloading.locked() = Some(got);
            progress(got, of);
        });
        *self.downloading.locked() = None;
        fetched?;
        let mut settings = settings;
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
        *self.embedder.locked() = None;
        self.indexes.locked().clear();
        self.open.locked().clear();
        Ok(self.status(config))
    }

    /// Every embedder model, with its size, whether it is downloaded and
    /// which one `[semantic] model` names.
    pub fn model_rows(&self, config: &SpacesConfig) -> Vec<SemanticModelRow> {
        let settings = config.load_settings().unwrap_or_default();
        let active = embedding::active(&settings.semantic).id;
        embedding::catalog()
            .iter()
            .map(|m| SemanticModelRow {
                id: m.id.to_string(),
                label: m.label.to_string(),
                dims: m.dims,
                bytes: m.bytes,
                downloaded: self.fake || embedding::is_downloaded(config, m.id),
                active: m.id == active,
            })
            .collect()
    }

    /// Downloads model `id` into the cache (`progress(bytes so far, of)`
    /// as it comes), like turning semantic search on does. Nothing is
    /// saved: `[semantic] model` picks which model runs.
    pub fn download_model(
        &self,
        config: &SpacesConfig,
        id: &str,
        progress: &(dyn Fn(u64, u64) + Sync),
    ) -> CommandResult<SemanticStatus> {
        {
            let mut downloading = self.downloading.locked();
            if downloading.is_some() {
                return Err("the model is already downloading".to_string());
            }
            *downloading = Some(0);
        }
        let fetched = embedding::download(config, id, self.fake, &|got, of| {
            *self.downloading.locked() = Some(got);
            progress(got, of);
        });
        *self.downloading.locked() = None;
        fetched?;
        Ok(self.status(config))
    }

    /// Deletes model `id`'s files from the cache; the model semantic
    /// search uses is refused (pick another one first), so is one that
    /// isn't in the catalog.
    pub fn delete_model(&self, config: &SpacesConfig, id: &str) -> CommandResult<SemanticStatus> {
        let settings = config.load_settings().map_err(|e| e.to_string())?;
        let active = embedding::active(&settings.semantic).id;
        if active == id.trim() {
            return Err(format!(
                "`{id}` is the model semantic search uses: pick another model in Settings → Search first"
            ));
        }
        embedding::delete(config, id).map_err(|e| e.to_string())?;
        Ok(self.status(config))
    }

    /// Forgets the loaded model and every Space's vectors: the setting
    /// named another model, so the next use loads it and re-embeds.
    pub fn reset(&self) {
        *self.embedder.locked() = None;
        self.indexes.locked().clear();
        self.open.locked().clear();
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
        assert_eq!(seen.lock().unwrap().last(), Some(&(91_102_036, 91_102_036)));
        assert!(config.load_settings().unwrap().semantic.enabled);
        assert_eq!(
            paths(semantic.search(&config, "notes", "otter", 10).unwrap()),
            ["river.md"]
        );
        assert!(root.path().join("cache/notes/semantic").is_dir());
    }

    #[test]
    fn indexing_until_the_vectors_are_open() {
        let root = tempfile::tempdir().unwrap();
        let config = config(root.path());
        let semantic = SpaceSemantic::new(true);
        assert!(
            !semantic.indexing(&config, "notes"),
            "off: nothing to build"
        );

        semantic.enable(&config, &|_, _| {}).unwrap();
        assert!(
            semantic.indexing(&config, "notes"),
            "the next search builds them"
        );
        semantic.warm(&config, "notes").unwrap();
        assert!(!semantic.indexing(&config, "notes"));

        semantic.forget("notes");
        assert!(
            semantic.indexing(&config, "notes"),
            "forgotten: the next search catches them up"
        );
        semantic.search(&config, "notes", "otter", 10).unwrap();
        assert!(!semantic.indexing(&config, "notes"));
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

    #[test]
    fn the_model_list_shows_every_model_and_marks_the_active_one() {
        let root = tempfile::tempdir().unwrap();
        let config = config(root.path());
        let semantic = SpaceSemantic::new(true);
        semantic.enable(&config, &|_, _| {}).unwrap();

        let rows = semantic.model_rows(&config);

        assert_eq!(rows.len(), 6, "the whole catalog");
        assert_eq!(rows[0].id, "all-MiniLM-L6-v2");
        assert!(
            rows[0].active,
            "the default runs until the setting says otherwise"
        );
        assert!(rows[0].downloaded, "the fake needs no download");
        assert_eq!(rows[1].id, "nomic-embed-text-v1.5");
        assert!(!rows[1].active);
        assert!(rows[1].label.contains("137 MB"), "{}", rows[1].label);
        assert_eq!(rows[1].dims, 768);

        // Saving another model makes it the active one (the Settings
        // command resets the loaded embedder around this same save).
        let mut settings = config.load_settings().unwrap();
        settings.semantic.model = "mxbai-embed-large-v1".to_string();
        config.save_settings(&settings).unwrap();
        semantic.reset();

        let status = semantic.status(&config);
        assert_eq!(status.model, "mxbai-embed-large-v1");
        assert_eq!(status.bytes, 1_340_000_000);
        assert!(semantic.model_rows(&config)[5].active);
        // The next use still works (the fake embedder either way).
        assert_eq!(
            paths(semantic.search(&config, "notes", "otter", 10).unwrap()),
            ["river.md"]
        );
    }

    #[test]
    fn deleting_the_active_model_is_refused_and_an_unknown_one_names_the_catalog() {
        let root = tempfile::tempdir().unwrap();
        let config = config(root.path());
        let semantic = SpaceSemantic::new(true);
        semantic.enable(&config, &|_, _| {}).unwrap();

        let refused = semantic
            .delete_model(&config, "all-MiniLM-L6-v2")
            .unwrap_err();
        assert!(refused.contains("pick another model"), "{refused}");

        let unknown = semantic.delete_model(&config, "nope").unwrap_err();
        assert!(unknown.contains("no embedder model `nope`"), "{unknown}");
        assert!(unknown.contains("nomic-embed-text-v1.5"), "{unknown}");

        // A non-active model's files go (there are none in a fake build:
        // deleting is idempotent) and the status comes back.
        let status = semantic
            .delete_model(&config, "mxbai-embed-large-v1")
            .unwrap();
        assert_eq!(status.model, "all-MiniLM-L6-v2");
    }

    #[test]
    fn downloading_another_model_reports_its_whole_size() {
        let root = tempfile::tempdir().unwrap();
        let config = config(root.path());
        let semantic = SpaceSemantic::new(true);
        let seen = Mutex::new(Vec::new());

        let status = semantic
            .download_model(&config, "nomic-embed-text-v1.5", &|got, of| {
                seen.lock().unwrap().push((got, of))
            })
            .unwrap();

        assert_eq!(
            *seen.lock().unwrap(),
            [(137_000_000, 137_000_000)],
            "the fake reports the download complete at once"
        );
        assert_eq!(
            status.model, "all-MiniLM-L6-v2",
            "downloading saves nothing"
        );
        assert!(
            semantic
                .download_model(&config, "nope", &|_, _| {})
                .unwrap_err()
                .contains("no embedder model `nope`")
        );
    }
}
