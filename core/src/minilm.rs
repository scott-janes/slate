//! The real embedder: all-MiniLM-L6-v2 run locally through fastembed (ONNX
//! Runtime), 384 numbers per text. Nothing leaves the machine.
//!
//! The model is downloaded (from Hugging Face, by fastembed) only when
//! semantic search is turned on ([`download`]), into slate's cache root:
//! `<cache root>/.models` (`~/Library/Caches/slate/.models`), beside the
//! Spaces' cache folders and in none of them. Loading it never downloads:
//! a model that isn't there is [`Unavailable::NotDownloaded`].
//!
//! `SLATE_EMBEDDER=fake` swaps in [`FakeEmbedder`](crate::semantic::FakeEmbedder)
//! (no download), for tests: only in a build with the `fake-embedder`
//! feature, which the app's tests turn on. Any other build ignores it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fastembed::{EmbeddingModel, TextEmbedding, TextInitOptions};

use crate::semantic::{Embedder, FakeEmbedder, SemanticSettings};
use crate::spaces::SpacesConfig;

/// The model's name (what [`Embedder::model`] says).
pub const MODEL: &str = "all-MiniLM-L6-v2";
/// What the download weighs: model.onnx, tokenizer.json and three small JSON files.
pub const MODEL_BYTES: u64 = 91_102_036;
/// The Hugging Face repo fastembed fetches it from.
const REPO: &str = "Qdrant/all-MiniLM-L6-v2-onnx";
const FILES: [&str; 5] = [
    "model.onnx",
    "tokenizer.json",
    "config.json",
    "special_tokens_map.json",
    "tokenizer_config.json",
];

/// Why there is no embedder.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unavailable {
    #[error(
        "semantic search is off: turn it on in slate's Settings → Search (it downloads the {MODEL} model, about 91 MB), or search with `mode: text`"
    )]
    Off,
    #[error(
        "semantic search is on but the {MODEL} model isn't downloaded: turn semantic search off and on again in slate's Settings → Search, or search with `mode: text`"
    )]
    NotDownloaded,
    #[error("can't load the {MODEL} model: {0}")]
    Load(String),
}

/// Whether `SLATE_EMBEDDER=fake` asks for the fake embedder: never without
/// the `fake-embedder` feature (a test build's).
pub fn fake_from_env() -> bool {
    cfg!(feature = "fake-embedder") && std::env::var("SLATE_EMBEDDER").is_ok_and(|v| v == "fake")
}

/// Where the model is kept: `<cache root>/.models`.
pub fn models_dir(config: &SpacesConfig) -> PathBuf {
    config.models_dir()
}

/// Whether the model is in the cache (always, for the fake).
pub fn is_downloaded(config: &SpacesConfig, fake: bool) -> bool {
    fake || snapshot(&models_dir(config)).is_some()
}

/// The downloaded snapshot holding every file, if there is one.
fn snapshot(models: &Path) -> Option<PathBuf> {
    let snapshots = models
        .join(format!("models--{}", REPO.replace('/', "--")))
        .join("snapshots");
    std::fs::read_dir(snapshots)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|dir| FILES.iter().all(|f| dir.join(f).is_file()))
}

/// The embedder semantic search uses, as `settings` and the cache allow:
/// the fake if `fake`, else the model loaded from the cache.
pub fn embedder(
    config: &SpacesConfig,
    settings: &SemanticSettings,
    fake: bool,
) -> Result<Arc<dyn Embedder>, Unavailable> {
    if !settings.enabled {
        return Err(Unavailable::Off);
    }
    if fake {
        return Ok(Arc::new(FakeEmbedder::default()));
    }
    if !is_downloaded(config, false) {
        return Err(Unavailable::NotDownloaded);
    }
    MiniLm::load(&models_dir(config)).map(|m| Arc::new(m) as Arc<dyn Embedder>)
}

/// Downloads the model into the cache (nothing if it is there, or `fake`),
/// calling `progress(bytes so far, MODEL_BYTES)` a few times a second and
/// once more at the end.
pub fn download(
    config: &SpacesConfig,
    fake: bool,
    progress: &(dyn Fn(u64, u64) + Sync),
) -> Result<(), String> {
    if is_downloaded(config, fake) {
        progress(MODEL_BYTES, MODEL_BYTES);
        return Ok(());
    }
    let dir = models_dir(config);
    std::fs::create_dir_all(&dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    let done = AtomicBool::new(false);
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            // fastembed writes each file to a `.part` in the cache as it comes.
            while !done.load(Ordering::SeqCst) {
                progress(folder_size(&dir).min(MODEL_BYTES), MODEL_BYTES);
                std::thread::sleep(Duration::from_millis(250));
            }
        });
        let loaded = MiniLm::fetch(&dir);
        done.store(true, Ordering::SeqCst);
        loaded
    });
    result.map_err(|e| e.to_string())?;
    progress(MODEL_BYTES, MODEL_BYTES);
    Ok(())
}

/// The bytes of the regular files under `dir` (links not followed).
fn folder_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => folder_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

/// all-MiniLM-L6-v2 loaded and ready.
pub struct MiniLm(Mutex<TextEmbedding>);

impl MiniLm {
    fn options(dir: &Path) -> TextInitOptions {
        TextInitOptions::new(EmbeddingModel::AllMiniLML6V2)
            .with_cache_dir(dir.to_path_buf())
            .with_show_download_progress(false)
    }

    /// Loads the model, downloading what is missing into `dir`.
    fn fetch(dir: &Path) -> Result<Self, Unavailable> {
        TextEmbedding::try_new(Self::options(dir))
            .map(|m| Self(Mutex::new(m)))
            .map_err(|e| Unavailable::Load(e.to_string()))
    }

    /// Loads the model from `dir`; [`Unavailable::NotDownloaded`] if it isn't there.
    pub fn load(dir: &Path) -> Result<Self, Unavailable> {
        if snapshot(dir).is_none() {
            return Err(Unavailable::NotDownloaded);
        }
        Self::fetch(dir)
    }
}

impl Embedder for MiniLm {
    fn model(&self) -> &str {
        MODEL
    }

    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, String> {
        let mut model = self.0.lock().map_err(|e| e.to_string())?;
        model.embed(texts, None).map_err(|e| e.to_string())
    }
}
