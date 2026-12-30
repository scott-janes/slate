//! Choosing the embedder: the catalog's ids and sizes, off by default,
//! the model only from the cache (never downloaded here), the fake when
//! asked for, and deleting a model's files. No test downloads or loads
//! the real model.

mod support;

use std::sync::Mutex;

use slate_core::embedding::{
    CATALOG, MODEL, Unavailable, catalog, delete, download, embedder, find, is_downloaded,
    models_dir,
};
use slate_core::semantic::SemanticSettings;
use support::TempSpace;

/// `[semantic]` with `model` as asked, `enabled` as asked.
fn settings(enabled: bool, model: &str) -> SemanticSettings {
    SemanticSettings {
        enabled,
        model: model.to_string(),
    }
}

/// A downloaded snapshot of `files` under the repo `repo` in the cache.
fn snapshot(root: &std::path::Path, repo: &str, files: &[&str]) -> std::path::PathBuf {
    let dir = root
        .join("cache/.models")
        .join(format!("models--{}", repo.replace('/', "--")))
        .join("snapshots/rev");
    for file in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "x").unwrap();
    }
    dir
}

#[test]
fn the_model_is_kept_in_the_cache_root_beside_the_spaces() {
    let env = TempSpace::new();
    let config = env.config().with_cache_root(env.root().join("cache"));

    assert_eq!(models_dir(&config), env.root().join("cache/.models"));
    assert!(!is_downloaded(&config, MODEL));
}

#[test]
fn the_catalog_lists_the_six_models_with_their_sizes() {
    let ids: Vec<&str> = catalog().iter().map(|m| m.id).collect();
    assert_eq!(
        ids,
        [
            "all-MiniLM-L6-v2",
            "nomic-embed-text-v1.5",
            "EmbeddingGemma-300M",
            "jina-embeddings-v2-base-code",
            "multilingual-e5-small",
            "mxbai-embed-large-v1",
        ]
    );
    assert_eq!(CATALOG[0].dims, 384);
    assert_eq!(CATALOG[1].dims, 768);
    assert_eq!(CATALOG[5].dims, 1024);
    assert_eq!(CATALOG[1].bytes, 137_000_000, "nomic's int8 download");
    assert_eq!(CATALOG[2].bytes, 309_000_000, "Gemma's int8 download");
    assert!(CATALOG[1].label.contains("137 MB"), "{}", CATALOG[1].label);
    assert!(find("all-MiniLM-L6-v2").is_some());
    assert!(find("nope").is_none());
}

#[test]
fn off_says_how_to_turn_it_on_naming_the_chosen_model() {
    let env = TempSpace::new();

    let problem = embedder(&env.config(), &settings(false, MODEL), true)
        .err()
        .unwrap();

    assert_eq!(
        problem,
        Unavailable::Off {
            model: MODEL,
            mb: 91
        }
    );
    let text = problem.to_string();
    assert!(text.contains("Settings → Search"), "{text}");
    assert!(text.contains("mode: text"), "{text}");
}

#[test]
fn on_without_the_model_says_so_rather_than_downloading() {
    let env = TempSpace::new();
    let config = env.config().with_cache_root(env.root().join("cache"));

    let problem = embedder(&config, &settings(true, "EmbeddingGemma-300M"), false)
        .err()
        .unwrap();

    assert_eq!(
        problem,
        Unavailable::NotDownloaded {
            model: "EmbeddingGemma-300M",
            mb: 309
        }
    );
    assert!(!models_dir(&config).exists());
}

#[test]
fn a_model_outside_the_catalog_is_named_with_the_catalog() {
    let env = TempSpace::new();
    let config = env.config().with_cache_root(env.root().join("cache"));

    let problem = embedder(&config, &settings(true, "nope"), false)
        .err()
        .unwrap();

    assert_eq!(
        problem,
        Unavailable::Unknown {
            id: "nope".to_string()
        }
    );
    let text = problem.to_string();
    assert!(text.contains("no embedder model `nope`"), "{text}");
    assert!(text.contains("nomic-embed-text-v1.5"), "{text}");
    assert!(
        !models_dir(&config).exists(),
        "an unknown model never downloads"
    );
}

#[test]
fn the_fake_needs_no_download() {
    let env = TempSpace::new();
    let config = env.config().with_cache_root(env.root().join("cache"));
    let seen = Mutex::new(Vec::new());

    download(&config, MODEL, true, &|got, of| {
        seen.lock().unwrap().push((got, of))
    })
    .unwrap();

    assert_eq!(*seen.lock().unwrap(), [(91_102_036, 91_102_036)]);
    assert_eq!(
        embedder(&config, &settings(true, MODEL), true)
            .unwrap()
            .model(),
        "fake"
    );
    assert!(!models_dir(&config).exists());
}

#[test]
fn downloaded_is_per_variant_not_per_repo() {
    let env = TempSpace::new();
    let config = env.config().with_cache_root(env.root().join("cache"));
    let tokenizer = [
        "tokenizer.json",
        "config.json",
        "special_tokens_map.json",
        "tokenizer_config.json",
    ];
    // nomic's int8: its weight file and the tokenizer files.
    let mut files: Vec<&str> = vec!["onnx/model_quantized.onnx"];
    files.extend(tokenizer);
    snapshot(env.root(), "nomic-ai/nomic-embed-text-v1.5", &files);
    // Gemma's folder with only the tokenizer: no weights, not downloaded.
    snapshot(
        env.root(),
        "onnx-community/embeddinggemma-300m-ONNX",
        &tokenizer,
    );

    assert!(is_downloaded(&config, "nomic-embed-text-v1.5"));
    assert!(
        !is_downloaded(&config, "EmbeddingGemma-300M"),
        "its weight file isn't there"
    );
    assert!(
        !is_downloaded(&config, MODEL),
        "another model's snapshot doesn't count"
    );
    assert!(!is_downloaded(&config, "nope"));
}

#[test]
fn deleting_takes_the_models_folder_and_refuses_one_outside_the_catalog() {
    let env = TempSpace::new();
    let config = env.config().with_cache_root(env.root().join("cache"));
    let mut files: Vec<&str> = vec!["onnx/model_quantized.onnx"];
    files.extend([
        "tokenizer.json",
        "config.json",
        "special_tokens_map.json",
        "tokenizer_config.json",
    ]);
    snapshot(env.root(), "nomic-ai/nomic-embed-text-v1.5", &files);

    delete(&config, "nomic-embed-text-v1.5").unwrap();
    assert!(!is_downloaded(&config, "nomic-embed-text-v1.5"));
    // Not there: nothing to do, no error.
    delete(&config, "nomic-embed-text-v1.5").unwrap();

    let problem = delete(&config, "nope").unwrap_err();
    assert_eq!(
        problem,
        Unavailable::Unknown {
            id: "nope".to_string()
        }
    );
    assert!(!is_downloaded(&config, "nope"));
}
