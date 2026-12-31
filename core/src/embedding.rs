//! The embedder models: a catalog of local ONNX embedding models run
//! through fastembed (ONNX Runtime), one of them chosen by
//! `[semantic] model` in config.toml. Nothing leaves the machine.
//!
//! Each model is downloaded (from Hugging Face, by fastembed) only when
//! semantic search is turned on or its row asks for it ([`download`]),
//! into slate's cache root: `<cache root>/.models`
//! (`~/Library/Caches/slate/.models`), beside the Spaces' cache folders
//! and in none of them. Loading never downloads: a model that isn't
//! there is [`Unavailable::NotDownloaded`]. Vectors are keyed by
//! [`Embedder::model`](crate::semantic::Embedder::model) — switching the
//! setting throws the old vectors away and re-embeds every Page
//! (`crate::semantic`), so nothing here rebuilds anything.
//!
//! The models are the `models` feature: a build without it (the server's) has
//! the catalog but runs none ([`Unavailable::NotInThisBuild`]).
//!
//! `SLATE_EMBEDDER=fake` swaps in [`FakeEmbedder`](crate::semantic::FakeEmbedder)
//! (no download), for tests: only in a build with the `fake-embedder`
//! feature, which the app's tests turn on. Any other build ignores it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(feature = "models")]
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[cfg(feature = "models")]
use fastembed::{EmbeddingModel, TextEmbedding, TextInitOptions};

use crate::semantic::{Embedder, FakeEmbedder, SemanticSettings};
use crate::spaces::SpacesConfig;

/// The default model (what `[semantic] model` unset runs): the setting
/// value, [`Embedder::model`] and the first entry of [`CATALOG`].
pub const MODEL: &str = "all-MiniLM-L6-v2";
/// Every model's tokenizer files: fastembed reads them from the cache at
/// load, so a snapshot without them would download at load time.
const TOKENIZER_FILES: [&str; 4] = [
    "tokenizer.json",
    "config.json",
    "special_tokens_map.json",
    "tokenizer_config.json",
];

/// One model in [`CATALOG`]: its setting value, what it weighs and which
/// fastembed variant loads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbedModel {
    /// The setting value and [`Embedder::model`] (`all-MiniLM-L6-v2`).
    pub id: &'static str,
    /// As Settings → Search lists it (id, what it is for, its size).
    pub label: &'static str,
    /// Numbers per text.
    pub dims: usize,
    /// What the download weighs, for progress and Settings (the exact
    /// MiniLM file, the others rounded from Hugging Face's file sizes).
    pub bytes: u64,
    /// The Hugging Face repo fastembed fetches it from.
    pub hf_repo: &'static str,
    /// The fastembed variant that loads it.
    #[cfg(feature = "models")]
    pub fastembed: EmbeddingModel,
    /// The repo file holding the weights (inside `snapshots/<rev>/`).
    pub model_file: &'static str,
    /// Further weight files the variant needs (Gemma's `*_data`).
    pub extra_files: &'static [&'static str],
}

impl EmbedModel {
    /// Its size in whole MB, as the errors and labels say it.
    pub fn mb(&self) -> u64 {
        self.bytes / 1_000_000
    }

    /// Every file a downloaded snapshot of this variant holds.
    fn files(&self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.model_file)
            .chain(self.extra_files.iter().copied())
            .chain(TOKENIZER_FILES)
    }
}

/// The models slate offers, in the order Settings → Search lists them.
pub static CATALOG: [EmbedModel; 6] = [
    EmbedModel {
        id: "all-MiniLM-L6-v2",
        label: "all-MiniLM-L6-v2 — the small fast default · 91 MB",
        dims: 384,
        bytes: 91_102_036,
        hf_repo: "Qdrant/all-MiniLM-L6-v2-onnx",
        #[cfg(feature = "models")]
        fastembed: EmbeddingModel::AllMiniLML6V2,
        model_file: "model.onnx",
        extra_files: &[],
    },
    EmbedModel {
        id: "nomic-embed-text-v1.5",
        label: "nomic-embed-text-v1.5 — best quality/size, 8k context · 137 MB",
        dims: 768,
        // int8 (`NomicEmbedTextV15Q`): onnx/model_quantized.onnx on Hugging Face.
        bytes: 137_000_000,
        hf_repo: "nomic-ai/nomic-embed-text-v1.5",
        #[cfg(feature = "models")]
        fastembed: EmbeddingModel::NomicEmbedTextV15Q,
        model_file: "onnx/model_quantized.onnx",
        extra_files: &[],
    },
    EmbedModel {
        id: "EmbeddingGemma-300M",
        label: "EmbeddingGemma-300M — Google's newest small model · 309 MB",
        dims: 768,
        // int8 (`EmbeddingGemma300MQ`): weights + the `*_onnx_data` file.
        bytes: 309_000_000,
        hf_repo: "onnx-community/embeddinggemma-300m-ONNX",
        #[cfg(feature = "models")]
        fastembed: EmbeddingModel::EmbeddingGemma300MQ,
        model_file: "onnx/model_quantized.onnx",
        extra_files: &["onnx/model_quantized.onnx_data"],
    },
    EmbedModel {
        id: "jina-embeddings-v2-base-code",
        label: "jina-embeddings-v2-base-code — tuned for code · 642 MB",
        dims: 768,
        bytes: 642_000_000,
        hf_repo: "jinaai/jina-embeddings-v2-base-code",
        #[cfg(feature = "models")]
        fastembed: EmbeddingModel::JinaEmbeddingsV2BaseCode,
        model_file: "onnx/model.onnx",
        extra_files: &[],
    },
    EmbedModel {
        id: "multilingual-e5-small",
        label: "multilingual-e5-small — for notes in many languages · 470 MB",
        dims: 384,
        bytes: 470_000_000,
        hf_repo: "intfloat/multilingual-e5-small",
        #[cfg(feature = "models")]
        fastembed: EmbeddingModel::MultilingualE5Small,
        model_file: "onnx/model.onnx",
        extra_files: &[],
    },
    EmbedModel {
        id: "mxbai-embed-large-v1",
        label: "mxbai-embed-large-v1 — the biggest, best quality · 1.34 GB",
        dims: 1024,
        bytes: 1_340_000_000,
        hf_repo: "mixedbread-ai/mxbai-embed-large-v1",
        #[cfg(feature = "models")]
        fastembed: EmbeddingModel::MxbaiEmbedLargeV1,
        model_file: "onnx/model.onnx",
        extra_files: &[],
    },
];

/// The models slate offers, in the order Settings → Search lists them.
pub fn catalog() -> &'static [EmbedModel] {
    &CATALOG
}

/// The catalog's model `id`, when it is one of ours.
pub fn find(id: &str) -> Option<&'static EmbedModel> {
    let id = id.trim();
    CATALOG.iter().find(|m| m.id == id)
}

/// The setting's model: trimmed, empty meaning the default ([`MODEL`]).
pub fn resolve(settings: &SemanticSettings) -> &str {
    let id = settings.model.trim();
    if id.is_empty() { MODEL } else { id }
}

/// The model the setting names (the default when unset or mistyped):
/// what Settings and the download status show. Loading a mistyped one is
/// [`Unavailable::Unknown`] — [`embedder`] never guesses.
pub fn active(settings: &SemanticSettings) -> &'static EmbedModel {
    find(resolve(settings)).unwrap_or(&CATALOG[0])
}

/// Why there is no embedder.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unavailable {
    #[error(
        "semantic search is off: turn it on in slate's Settings → Search (it downloads the {model} model, about {mb} MB), or search with `mode: text`"
    )]
    Off { model: &'static str, mb: u64 },
    #[error(
        "semantic search is on but the {model} model isn't downloaded: turn semantic search off and on again in slate's Settings → Search, or search with `mode: text`"
    )]
    NotDownloaded { model: &'static str, mb: u64 },
    #[error("no embedder model `{id}`: {}", catalog_ids())]
    Unknown { id: String },
    /// A build without the models (the server's, `slate-core`'s feature
    /// `models` off).
    #[error(
        "this slate has no semantic search (it is the one for a server): search with `mode: text`"
    )]
    NotInThisBuild,
    #[error("can't load the {model} model: {error}")]
    Load { model: &'static str, error: String },
}

/// Every catalog id, as [`Unavailable::Unknown`] names them.
fn catalog_ids() -> String {
    CATALOG.iter().map(|m| m.id).collect::<Vec<_>>().join(", ")
}

/// Whether `SLATE_EMBEDDER=fake` asks for the fake embedder: never without
/// the `fake-embedder` feature (a test build's).
pub fn fake_from_env() -> bool {
    cfg!(feature = "fake-embedder") && std::env::var("SLATE_EMBEDDER").is_ok_and(|v| v == "fake")
}

/// Where the models are kept: `<cache root>/.models`.
pub fn models_dir(config: &SpacesConfig) -> PathBuf {
    config.models_dir()
}

/// Whether model `id` is in the cache (always, for the fake): its own
/// snapshot holds every file the variant loads from — no other variant's
/// files count (nomic's int8 shares its repo with the full model).
pub fn is_downloaded(config: &SpacesConfig, id: &str) -> bool {
    find(id).is_some_and(|m| snapshot(&models_dir(config), m).is_some())
}

/// The folder Hugging Face's cache keeps `m`'s repo in, under `models`.
fn model_dir(models: &Path, m: &EmbedModel) -> PathBuf {
    models.join(format!("models--{}", m.hf_repo.replace('/', "--")))
}

/// The downloaded snapshot holding every file of variant `m`, if there is one.
fn snapshot(models: &Path, m: &EmbedModel) -> Option<PathBuf> {
    let snapshots = model_dir(models, m).join("snapshots");
    std::fs::read_dir(snapshots)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|dir| m.files().all(|f| dir.join(f).is_file()))
}

/// The embedder semantic search uses, as `settings` and the cache allow:
/// the fake if `fake`, else the model the setting names, loaded from the
/// cache.
pub fn embedder(
    config: &SpacesConfig,
    settings: &SemanticSettings,
    fake: bool,
) -> Result<Arc<dyn Embedder>, Unavailable> {
    if !cfg!(feature = "models") && !fake {
        return Err(Unavailable::NotInThisBuild);
    }
    if !settings.enabled {
        let m = active(settings);
        return Err(Unavailable::Off {
            model: m.id,
            mb: m.mb(),
        });
    }
    if fake {
        return Ok(Arc::new(FakeEmbedder::default()));
    }
    let id = resolve(settings);
    let m = find(id).ok_or_else(|| Unavailable::Unknown { id: id.to_string() })?;
    if !is_downloaded(config, id) {
        return Err(Unavailable::NotDownloaded {
            model: m.id,
            mb: m.mb(),
        });
    }
    Loaded::load(&models_dir(config), m).map(|m| Arc::new(m) as Arc<dyn Embedder>)
}

/// Downloads model `id` into the cache (nothing if it is there, or
/// `fake`), calling `progress(bytes so far, its bytes)` a few times a
/// second and once more at the end.
pub fn download(
    config: &SpacesConfig,
    id: &str,
    fake: bool,
    progress: &(dyn Fn(u64, u64) + Sync),
) -> Result<(), String> {
    let m = find(id).ok_or_else(|| Unavailable::Unknown { id: id.to_string() }.to_string())?;
    if fake || is_downloaded(config, id) {
        progress(m.bytes, m.bytes);
        return Ok(());
    }
    let dir = models_dir(config);
    std::fs::create_dir_all(&dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    let done = AtomicBool::new(false);
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            // fastembed writes each file to a `.part` in the cache as it comes.
            while !done.load(Ordering::SeqCst) {
                progress(downloaded_bytes(&dir, m), m.bytes);
                std::thread::sleep(Duration::from_millis(250));
            }
        });
        let loaded = fetch(&dir, m);
        done.store(true, Ordering::SeqCst);
        loaded
    });
    result.map_err(|e| e.to_string())?;
    progress(m.bytes, m.bytes);
    Ok(())
}

/// Deletes model `id`'s whole snapshot folder (`models--<repo>`). No two
/// catalog models share a repo, so only this model's files go — other
/// fastembed variants of the same repo would go too, but slate never
/// downloads those. Nothing (and no error) when it isn't there.
pub fn delete(config: &SpacesConfig, id: &str) -> Result<(), Unavailable> {
    let m = find(id).ok_or_else(|| Unavailable::Unknown { id: id.to_string() })?;
    let dir = model_dir(&models_dir(config), m);
    match std::fs::remove_dir_all(&dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Unavailable::Load {
            model: m.id,
            error: format!("can't delete {}: {e}", dir.display()),
        }),
    }
}

/// How much of `m` is in `models` so far: its own folder, not the other
/// models already there.
fn downloaded_bytes(models: &Path, m: &EmbedModel) -> u64 {
    folder_size(&model_dir(models, m)).min(m.bytes)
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

#[cfg(feature = "models")]
fn options(dir: &Path, m: &EmbedModel) -> TextInitOptions {
    TextInitOptions::new(m.fastembed.clone())
        .with_cache_dir(dir.to_path_buf())
        .with_show_download_progress(false)
}

/// No model runs in this build.
#[cfg(not(feature = "models"))]
pub struct Loaded;

#[cfg(not(feature = "models"))]
impl Loaded {
    pub fn load(_: &Path, _: &'static EmbedModel) -> Result<FakeEmbedder, Unavailable> {
        Err(Unavailable::NotInThisBuild)
    }
}

#[cfg(not(feature = "models"))]
fn fetch(_: &Path, _: &'static EmbedModel) -> Result<Loaded, Unavailable> {
    Err(Unavailable::NotInThisBuild)
}

/// Loads the model, downloading what is missing into `dir`.
#[cfg(feature = "models")]
fn fetch(dir: &Path, m: &'static EmbedModel) -> Result<Loaded, Unavailable> {
    TextEmbedding::try_new(options(dir, m))
        .map(|model| Loaded {
            id: m.id,
            model: Mutex::new(model),
        })
        .map_err(|e| Unavailable::Load {
            model: m.id,
            error: e.to_string(),
        })
}

/// One catalog model loaded and ready.
#[cfg(feature = "models")]
pub struct Loaded {
    id: &'static str,
    model: Mutex<TextEmbedding>,
}

#[cfg(feature = "models")]
impl Loaded {
    /// Loads variant `m` from `dir`;
    /// [`Unavailable::NotDownloaded`] if its snapshot isn't there.
    pub fn load(dir: &Path, m: &'static EmbedModel) -> Result<Self, Unavailable> {
        if snapshot(dir, m).is_none() {
            return Err(Unavailable::NotDownloaded {
                model: m.id,
                mb: m.mb(),
            });
        }
        fetch(dir, m)
    }
}

#[cfg(feature = "models")]
impl Embedder for Loaded {
    fn model(&self) -> &str {
        self.id
    }

    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, String> {
        let mut model = self.model.lock().map_err(|e| e.to_string())?;
        model.embed(texts, None).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The progress of one model's download isn't the other models' bytes.
    #[test]
    fn a_downloads_progress_counts_only_its_own_model() {
        let dir = tempfile::tempdir().unwrap();
        let (one, other) = (&catalog()[0], &catalog()[1]);
        std::fs::create_dir_all(model_dir(dir.path(), other)).unwrap();
        std::fs::write(model_dir(dir.path(), other).join("model.onnx"), [0; 500]).unwrap();
        assert_eq!(downloaded_bytes(dir.path(), one), 0);

        std::fs::create_dir_all(model_dir(dir.path(), one).join("blobs")).unwrap();
        std::fs::write(model_dir(dir.path(), one).join("blobs/a.part"), [0; 20]).unwrap();
        assert_eq!(downloaded_bytes(dir.path(), one), 20);
    }
}
