//! slate's own copy of the sw plugin it ships, in the data root.

use std::path::Path;

use slate_core::dirs::Dirs;
use slate_core::sw_plugin::{Refreshed, SwPlugin};

/// A plugin folder at `dir` with `version` and one skill.
fn plugin(dir: &Path, version: &str, grill: &str) {
    std::fs::create_dir_all(dir.join(".claude-plugin")).unwrap();
    std::fs::create_dir_all(dir.join("skills/grill")).unwrap();
    std::fs::write(
        dir.join(".claude-plugin/plugin.json"),
        format!("{{ \"name\": \"sw\", \"version\": \"{version}\" }}\n"),
    )
    .unwrap();
    std::fs::write(dir.join("skills/grill/SKILL.md"), grill).unwrap();
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn the_copy_lives_in_the_data_root_beside_no_space() {
    let dirs = Dirs::under_home(Path::new("/Users/me")).with_data_root("/data");

    assert_eq!(dirs.sw_plugin_dir(), Path::new("/data/.plugin"));
}

#[test]
fn a_missing_copy_is_made_from_the_bundle() {
    let root = tempfile::TempDir::new().unwrap();
    let bundle = root.path().join("Resources/plugin");
    plugin(&bundle, "0.1.0", "grill v1");
    let copy = root.path().join("data/.plugin");
    let sw = SwPlugin::new(Some(bundle), copy.clone());

    let refreshed = sw.refresh().unwrap();

    assert_eq!(
        refreshed,
        Refreshed::Made {
            version: "0.1.0".into()
        }
    );
    assert_eq!(read(&copy.join("skills/grill/SKILL.md")), "grill v1");
    assert!(copy.join(".claude-plugin/plugin.json").is_file());
    assert_eq!(sw.skills(), Some(copy.join("skills")));
}

#[test]
fn the_same_version_leaves_the_copy_alone() {
    let root = tempfile::TempDir::new().unwrap();
    let bundle = root.path().join("bundle");
    let copy = root.path().join("copy");
    plugin(&bundle, "0.1.0", "grill from the bundle");
    plugin(&copy, "0.1.0", "grill in the copy");
    let sw = SwPlugin::new(Some(bundle), copy.clone());

    let refreshed = sw.refresh().unwrap();

    assert_eq!(
        refreshed,
        Refreshed::Kept {
            version: "0.1.0".into()
        }
    );
    assert_eq!(
        read(&copy.join("skills/grill/SKILL.md")),
        "grill in the copy"
    );
}

#[test]
fn a_new_version_replaces_the_copy_whole() {
    let root = tempfile::TempDir::new().unwrap();
    let bundle = root.path().join("bundle");
    let copy = root.path().join("copy");
    plugin(&bundle, "0.2.0", "grill v2");
    plugin(&copy, "0.1.0", "grill v1");
    std::fs::create_dir_all(copy.join("skills/gone")).unwrap();
    std::fs::write(copy.join("skills/gone/SKILL.md"), "old").unwrap();
    let sw = SwPlugin::new(Some(bundle), copy.clone());

    let refreshed = sw.refresh().unwrap();

    assert_eq!(
        refreshed,
        Refreshed::Replaced {
            from: Some("0.1.0".into()),
            to: "0.2.0".into()
        }
    );
    assert_eq!(read(&copy.join("skills/grill/SKILL.md")), "grill v2");
    assert!(!copy.join("skills/gone").exists(), "nothing old is left");
    let siblings: Vec<String> = std::fs::read_dir(root.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        siblings.len(),
        2,
        "no temp folders left beside it: {siblings:?}"
    );
}

#[test]
fn no_bundle_makes_no_copy() {
    let root = tempfile::TempDir::new().unwrap();
    let copy = root.path().join("copy");
    let sw = SwPlugin::new(None, copy.clone());

    assert_eq!(sw.refresh().unwrap(), Refreshed::NoBundle);
    assert!(!copy.exists());
    assert_eq!(sw.skills(), None);
}

#[test]
fn a_copy_with_no_version_is_replaced() {
    let root = tempfile::TempDir::new().unwrap();
    let bundle = root.path().join("bundle");
    let copy = root.path().join("copy");
    plugin(&bundle, "0.1.0", "grill v1");
    std::fs::create_dir_all(copy.join("skills")).unwrap();
    let sw = SwPlugin::new(Some(bundle), copy.clone());

    assert_eq!(
        sw.refresh().unwrap(),
        Refreshed::Replaced {
            from: None,
            to: "0.1.0".into()
        }
    );
    assert_eq!(read(&copy.join("skills/grill/SKILL.md")), "grill v1");
}

#[test]
fn a_bundle_with_no_version_is_an_error_and_leaves_the_copy() {
    let root = tempfile::TempDir::new().unwrap();
    let bundle = root.path().join("bundle");
    let copy = root.path().join("copy");
    std::fs::create_dir_all(&bundle).unwrap();
    plugin(&copy, "0.1.0", "grill v1");
    let sw = SwPlugin::new(Some(bundle), copy.clone());

    let err = sw.refresh().unwrap_err();

    assert!(err.to_string().contains("has no version"), "{err}");
    assert_eq!(read(&copy.join("skills/grill/SKILL.md")), "grill v1");
}

#[test]
fn the_version_slate_carries_is_the_bundles() {
    let root = tempfile::TempDir::new().unwrap();
    let bundle = root.path().join("bundle");
    plugin(&bundle, "0.2.0", "grill");

    assert_eq!(
        SwPlugin::new(Some(bundle), root.path().join("copy")).version(),
        Some("0.2.0".to_string())
    );
    assert_eq!(
        SwPlugin::new(None, root.path().join("copy")).version(),
        None
    );
}

#[test]
fn a_reinstall_replaces_the_copy_even_at_the_same_version() {
    // Skills edited without a version bump only reach Claude Code this way.
    let root = tempfile::TempDir::new().unwrap();
    let bundle = root.path().join("bundle");
    let copy = root.path().join("copy");
    plugin(&bundle, "0.1.0", "grill edited");
    plugin(&copy, "0.1.0", "grill as copied");
    std::fs::create_dir_all(copy.join("skills/gone")).unwrap();
    std::fs::write(copy.join("skills/gone/SKILL.md"), "old").unwrap();
    let sw = SwPlugin::new(Some(bundle), copy.clone());

    let reinstalled = sw.reinstall().unwrap();

    assert_eq!(
        reinstalled,
        Refreshed::Replaced {
            from: Some("0.1.0".into()),
            to: "0.1.0".into()
        }
    );
    assert_eq!(read(&copy.join("skills/grill/SKILL.md")), "grill edited");
    assert!(!copy.join("skills/gone").exists(), "nothing old is left");
}

#[test]
fn a_reinstall_without_a_bundle_leaves_the_copy() {
    let root = tempfile::TempDir::new().unwrap();
    let copy = root.path().join("copy");
    plugin(&copy, "0.1.0", "grill as copied");
    let sw = SwPlugin::new(None, copy.clone());

    assert_eq!(sw.reinstall().unwrap(), Refreshed::NoBundle);
    assert_eq!(read(&copy.join("skills/grill/SKILL.md")), "grill as copied");
}
