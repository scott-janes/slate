//! The settings view and saving settings.

use super::*;

#[test]
fn settings_resolve_the_font_from_the_installed_families() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let fonts = vec!["Menlo".to_string(), "Monaspace Neon".to_string()];

    let view = settings(&config, &fonts).unwrap();
    assert_eq!(view.font, "Monaspace Neon");

    let mut chosen = view.settings;
    chosen.appearance.font_family = Some("Menlo".to_string());
    let view = save_settings(&config, &fonts, chosen).unwrap();
    assert_eq!(view.font, "Menlo");
    assert_eq!(spaces(&config).unwrap()[0].name, "notes");
}

#[test]
fn saving_settings_keeps_semantic_search_as_it_was_turned_on_or_off() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let mut on = config.load_settings().unwrap();
    on.semantic.enabled = true;
    config.save_settings(&on).unwrap();

    // Settings as the UI had them before semantic search was turned on.
    let mut stale = on.clone();
    stale.semantic.enabled = false;
    stale.editor.vim = false;
    let view = save_settings(&config, &[], stale).unwrap();

    assert!(view.settings.semantic.enabled);
    assert!(!view.settings.editor.vim);
}

/// A download takes minutes: what was changed in Settings meanwhile stays.
#[test]
fn turning_semantic_search_on_keeps_settings_changed_during_the_download() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let semantic = crate::semantic::SpaceSemantic::new(true);

    let status = semantic
        .enable(&config, &|_, _| {
            let mut changed = config.load_settings().unwrap();
            changed.editor.vim = false;
            config.save_settings(&changed).unwrap();
        })
        .unwrap();

    assert!(status.enabled);
    let settings = config.load_settings().unwrap();
    assert!(settings.semantic.enabled);
    assert!(!settings.editor.vim);
}

#[test]
fn the_settings_view_carries_the_leader_actions_groups_and_reserved_shortcuts() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());

    let view = serde_json::to_value(settings(&config, &[]).unwrap()).unwrap();

    let actions = view["leader_actions"].as_array().unwrap();
    assert_eq!(actions.len(), slate_core::settings::LeaderAction::ALL.len());
    assert_eq!(
        actions[1],
        serde_json::json!({ "name": "quick-switcher", "label": "Quick switcher", "keys": "ff" })
    );
    assert!(
        view["leader_groups"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!({ "prefix": "f", "label": "Find" }))
    );
    assert!(
        view["reserved_shortcuts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["shortcut"] == "ctrl+y" && r["what"].as_str().unwrap().contains("grill"))
    );
}

#[test]
fn quick_captures_shortcut_is_registered_with_ctrl_off_macos() {
    use slate_core::platform::Os;
    let given = |os| super::super::capture::system_shortcut(os, "cmd+shift+space");
    assert_eq!(given(Os::Mac), "cmd+shift+space");
    assert_eq!(given(Os::Linux), "ctrl+shift+space");
    assert_eq!(given(Os::Windows), "ctrl+shift+space");
    for shortcut in [given(Os::Mac), given(Os::Linux)] {
        assert!(
            shortcut
                .parse::<tauri_plugin_global_shortcut::Shortcut>()
                .is_ok(),
            "{shortcut}"
        );
    }
}
