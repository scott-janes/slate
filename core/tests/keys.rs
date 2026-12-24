//! Keybindings (`[keys]` in config.toml): the leader and the leader
//! bindings by action name, defaulting to the user's Neovim setup. Through
//! slate-core's public API, on temp dirs only.

mod support;

use slate_core::settings::{Keys, LeaderAction, Settings};
use support::TempSpace;

fn write_config(env: &TempSpace, toml: &str) {
    std::fs::create_dir_all(env.config_dir()).unwrap();
    std::fs::write(env.config_dir().join("config.toml"), toml).unwrap();
}

fn binding(keys: &Keys, action: LeaderAction) -> &str {
    keys.leader_bindings[&action].as_str()
}

#[test]
fn the_leader_is_space_and_the_bindings_match_the_neovim_setup_by_default() {
    let keys = Settings::default().keys;

    assert_eq!(keys.leader, "space");
    let all: Vec<(&str, &str)> = keys
        .leader_bindings
        .iter()
        .map(|(action, keys)| (action.name(), keys.as_str()))
        .collect();
    assert_eq!(
        all,
        [
            ("toggle-tree", "e"),
            ("quick-switcher", "ff"),
            ("search", "fg"),
            ("recent-pages", "fb"),
            ("resume-search", "fr"),
            ("history", "gg"),
            ("close-page", "q"),
            ("board", "bb"),
            ("today", "bt"),
            ("toggle-preview", "p"),
            ("copy-for-claude", "c"),
            ("mode-write", "1"),
            ("mode-plan", "2"),
            ("mode-review", "3"),
            ("mode-insights", "4"),
            ("mode-today", "5"),
            ("zen", "z"),
        ]
    );
}

#[test]
fn a_binding_changed_in_config_toml_keeps_the_others_at_their_defaults() {
    let env = TempSpace::empty();
    write_config(
        &env,
        "[keys]\nleader = \",\"\n\n[keys.leader_bindings]\ntoggle-tree = \"t\"\n",
    );

    let keys = env.config().load_settings().unwrap().keys;

    assert_eq!(keys.leader, ",");
    assert_eq!(binding(&keys, LeaderAction::ToggleTree), "t");
    assert_eq!(binding(&keys, LeaderAction::QuickSwitcher), "ff");
    assert_eq!(keys.leader_bindings.len(), 17);
}

#[test]
fn an_empty_binding_unbinds_the_action() {
    let env = TempSpace::empty();
    write_config(&env, "[keys.leader_bindings]\ncopy-for-claude = \"\"\n");

    let keys = env.config().load_settings().unwrap().keys;

    assert_eq!(binding(&keys, LeaderAction::CopyForClaude), "");
}

#[test]
fn an_unknown_action_is_an_error_naming_it() {
    let env = TempSpace::empty();
    write_config(&env, "[keys.leader_bindings]\nlaunch-rockets = \"r\"\n");

    let err = env.config().load_settings().unwrap_err().to_string();

    assert!(err.contains("launch-rockets"), "error was: {err}");
}

#[test]
fn a_binding_that_is_the_start_of_another_is_an_error_naming_both() {
    let env = TempSpace::empty();
    // `f` would run before `ff`, `fg`, … could be typed.
    write_config(&env, "[keys.leader_bindings]\ntoggle-tree = \"f\"\n");

    let err = env.config().load_settings().unwrap_err().to_string();

    assert!(err.contains("toggle-tree"), "error was: {err}");
    assert!(err.contains("quick-switcher"), "error was: {err}");
}

#[test]
fn two_actions_on_the_same_keys_is_an_error() {
    let env = TempSpace::empty();
    write_config(&env, "[keys.leader_bindings]\ntoggle-tree = \"q\"\n");

    let err = env.config().load_settings().unwrap_err().to_string();

    assert!(err.contains("toggle-tree"), "error was: {err}");
    assert!(err.contains("close-page"), "error was: {err}");
}

#[test]
fn a_leader_must_be_space_or_one_character() {
    for leader in ["", "ab"] {
        let env = TempSpace::empty();
        write_config(&env, &format!("[keys]\nleader = \"{leader}\"\n"));

        let err = env.config().load_settings().unwrap_err().to_string();

        assert!(err.contains("leader"), "error was: {err}");
    }
}

#[test]
fn saved_keys_load_back_and_read_as_toml() {
    let env = TempSpace::empty();
    let mut settings = Settings::default();
    settings.keys.leader = ",".to_string();
    settings
        .keys
        .leader_bindings
        .insert(LeaderAction::TogglePreview, "v".to_string());

    env.config().save_settings(&settings).unwrap();

    assert_eq!(env.config().load_settings().unwrap(), settings);
    let text = std::fs::read_to_string(env.config_dir().join("config.toml")).unwrap();
    assert!(
        text.contains("[keys]\nleader = \",\"\n\n[keys.leader_bindings]\ntoggle-tree = \"e\"\n"),
        "{text}"
    );
    assert!(text.contains("toggle-preview = \"v\"\n"), "{text}");
}

#[test]
fn keys_cross_the_ipc_boundary_as_json_with_the_toml_names() {
    let json = serde_json::to_value(Settings::default().keys).unwrap();

    assert_eq!(json["leader"], "space");
    assert_eq!(json["leader_bindings"]["recent-pages"], "fb");
    let back: Keys = serde_json::from_value(json).unwrap();
    assert_eq!(back, Settings::default().keys);
}

#[test]
fn the_app_modes_and_zen_can_be_remapped_like_any_action() {
    let env = TempSpace::empty();
    write_config(
        &env,
        "[keys.leader_bindings]\nmode-plan = \"mp\"\nzen = \"Z\"\n",
    );

    let keys = env.config().load_settings().unwrap().keys;

    assert_eq!(binding(&keys, LeaderAction::ModePlan), "mp");
    assert_eq!(binding(&keys, LeaderAction::Zen), "Z");
    assert_eq!(binding(&keys, LeaderAction::ModeWrite), "1");
}

#[test]
fn a_mode_key_clashing_with_another_binding_is_an_error() {
    let env = TempSpace::empty();
    write_config(&env, "[keys.leader_bindings]\nmode-today = \"z\"\n");

    let err = env.config().load_settings().unwrap_err().to_string();

    assert!(err.contains("mode-today"), "error was: {err}");
    assert!(err.contains("zen"), "error was: {err}");
}
