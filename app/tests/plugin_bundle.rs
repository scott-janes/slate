//! The sw plugin ships inside slate: the app bundle carries the repo's
//! `plugin/` folder, and the plugin's version is slate's.

use std::path::{Path, PathBuf};

fn read_json(path: &Path) -> serde_json::Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn app_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn the_bundle_carries_the_plugin_folder() {
    let conf = read_json(&app_dir().join("tauri.conf.json"));

    assert_eq!(
        conf["bundle"]["resources"]["../plugin/"], "plugin/",
        "tauri.conf.json must bundle the repo's plugin/ as Resources/plugin/"
    );
    assert!(
        app_dir()
            .join("../plugin/.claude-plugin/plugin.json")
            .is_file()
    );
}

#[test]
fn the_plugin_version_is_slates_version() {
    let plugin = read_json(&app_dir().join("../plugin/.claude-plugin/plugin.json"));

    assert_eq!(plugin["version"], env!("CARGO_PKG_VERSION"));
}

/// The updater refuses what this key didn't sign, and an old release under a
/// new one's name; the server's `slate update` goes by the same key.
#[test]
fn the_updater_goes_by_slates_key_and_address() {
    let conf = read_json(&app_dir().join("tauri.conf.json"));
    let updater = &conf["plugins"]["updater"];

    assert_eq!(updater["pubkey"], slate_core::update::PUBLIC_KEY);
    assert_eq!(
        updater["endpoints"],
        serde_json::json!([slate_core::update::LATEST])
    );
    assert_eq!(updater["requireSignedVersion"], true);
    // Only the release workflow has the key: a build here needs none.
    assert_eq!(
        conf["bundle"]["createUpdaterArtifacts"],
        serde_json::Value::Null
    );
}
