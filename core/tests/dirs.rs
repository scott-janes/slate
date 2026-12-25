//! Where slate keeps things outside a Space: rebuildable data in the cache
//! root (macOS may empty it), what you'd want back in the data root. Temp
//! dirs only.

mod support;

use slate_core::review::Review;
use support::TempSpace;

#[test]
fn rebuildable_things_go_in_caches_and_durable_ones_in_application_support() {
    let env = TempSpace::new();
    let config = env.config();
    let spaces = config.load().unwrap();
    let space = spaces.default_space();
    let caches = env.home().join("Library/Caches/slate");
    let support = env.home().join("Library/Application Support/slate");

    assert_eq!(config.cache_dir(space).unwrap(), caches.join("notes"));
    assert_eq!(config.models_dir(), caches.join(".models"));
    assert_eq!(config.presence_dir(), caches.join(".presence"));
    assert_eq!(config.data_dir(space).unwrap(), support.join("notes"));
    assert_eq!(config.runs_dir(), support.join("runs"));
    assert!(support.join("notes").is_dir(), "created on asking");
}

#[test]
fn the_data_root_can_be_moved_apart_from_the_cache_root() {
    let env = TempSpace::new();
    let config = env
        .config()
        .with_cache_root(env.root().join("cache"))
        .with_data_root(env.root().join("data"));
    let spaces = config.load().unwrap();

    assert_eq!(
        config.data_dir(spaces.default_space()).unwrap(),
        env.root().join("data/notes")
    );
    assert_eq!(config.runs_dir(), env.root().join("data/runs"));
    assert_eq!(config.models_dir(), env.root().join("cache/.models"));
    assert!(!env.home().join("Library").exists());
}

#[test]
fn trash_conflicts_and_review_state_are_kept_in_the_data_folder() {
    let env = TempSpace::new();
    env.put("a.md", "# A\n");
    let config = env
        .config()
        .with_cache_root(env.root().join("cache"))
        .with_data_root(env.root().join("data"));
    let spaces = config.load().unwrap();
    let space = spaces.default_space();
    let at: jiff::civil::DateTime = "2026-12-24T13:05:09".parse().unwrap();

    let conflict = config.keep_conflict(space, "a.md", "# mine\n", at).unwrap();
    let trashed = config.trash_page(space, "a.md", at).unwrap();
    let review = Review::of(&config, space).unwrap();

    let data = env.root().join("data/notes");
    assert_eq!(conflict, data.join("conflicts/a.2026-12-24T13-05-09.md"));
    assert_eq!(trashed.copy, data.join("trash/a.2026-12-24T13-05-09.md"));
    assert_eq!(review.file(), data.join("review.json"));
    assert!(!env.root().join("cache").exists());
}
