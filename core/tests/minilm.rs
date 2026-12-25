//! Choosing the embedder: off by default, the model only from the cache
//! (never downloaded here), the fake when asked for. No test downloads or
//! loads the real model.

mod support;

use std::sync::Mutex;

use slate_core::minilm::{MODEL_BYTES, Unavailable, download, embedder, is_downloaded, models_dir};
use slate_core::semantic::SemanticSettings;
use support::TempSpace;

const ON: SemanticSettings = SemanticSettings { enabled: true };
const OFF: SemanticSettings = SemanticSettings { enabled: false };

#[test]
fn the_model_is_kept_in_the_cache_root_beside_the_spaces() {
    let env = TempSpace::new();
    let config = env.config().with_cache_root(env.root().join("cache"));

    assert_eq!(models_dir(&config), env.root().join("cache/.models"));
    assert!(!is_downloaded(&config, false));
}

#[test]
fn off_says_how_to_turn_it_on() {
    let env = TempSpace::new();

    let problem = embedder(&env.config(), &OFF, true).err().unwrap();

    assert_eq!(problem, Unavailable::Off);
    let text = problem.to_string();
    assert!(text.contains("Settings → Search"), "{text}");
    assert!(text.contains("mode: text"), "{text}");
}

#[test]
fn on_without_the_model_says_so_rather_than_downloading() {
    let env = TempSpace::new();
    let config = env.config().with_cache_root(env.root().join("cache"));

    let problem = embedder(&config, &ON, false).err().unwrap();

    assert_eq!(problem, Unavailable::NotDownloaded);
    assert!(!models_dir(&config).exists());
}

#[test]
fn the_fake_needs_no_download() {
    let env = TempSpace::new();
    let config = env.config().with_cache_root(env.root().join("cache"));
    let seen = Mutex::new(Vec::new());

    download(&config, true, &|got, of| {
        seen.lock().unwrap().push((got, of))
    })
    .unwrap();

    assert_eq!(*seen.lock().unwrap(), [(MODEL_BYTES, MODEL_BYTES)]);
    assert_eq!(embedder(&config, &ON, true).unwrap().model(), "fake");
    assert!(!models_dir(&config).exists());
}
