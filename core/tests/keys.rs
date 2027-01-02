//! Keybindings (`[keys]` in config.toml): the leader and the leader
//! bindings by action name, defaulting to the user's Neovim setup. Through
//! slate-core's public API, on temp dirs only.

mod support;

use slate_core::platform::Os;
use slate_core::settings::{
    GlobalAction, Keys, LEADER_GROUPS, LeaderAction, RESERVED_SHORTCUTS, Settings,
};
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
            ("sync", "gs"),
            ("close-page", "q"),
            ("board", "bb"),
            ("today", "bt"),
            ("toggle-preview", "p"),
            ("copy-for-claude", "c"),
            ("copy-link", "yy"),
            ("copy-file-ref", "yf"),
            ("copy-code", "yc"),
            ("mode-write", "1"),
            ("mode-plan", "2"),
            ("mode-review", "3"),
            ("mode-insights", "ti"),
            ("mode-today", "4"),
            ("zen", "z"),
            ("command-palette", ":"),
            ("harpoon-add", "ha"),
            ("harpoon-menu", "hh"),
            ("harpoon-1", "h1"),
            ("harpoon-2", "h2"),
            ("harpoon-3", "h3"),
            ("harpoon-4", "h4"),
            ("new-from-template", "nt"),
            ("new-template", "nT"),
            ("settings", ","),
            ("help", "?"),
            ("agent-run", "aa"),
            ("agent-pick", "as"),
            ("agent-run-options", "ao"),
            ("agent-panel", "ap"),
            ("diff-inline", "gd"),
            ("review-style", "gv"),
            ("weekly-review", "tw"),
            ("format", "="),
        ]
    );
    assert_eq!(LeaderAction::Format.label(), "Format Page");
}

#[test]
fn a_binding_changed_in_config_toml_keeps_the_others_at_their_defaults() {
    let env = TempSpace::empty();
    write_config(
        &env,
        "[keys]\nleader = \",\"\n\n[keys.leader_bindings]\ntoggle-tree = \"x\"\n",
    );

    let keys = env.config().load_settings().unwrap().keys;

    assert_eq!(keys.leader, ",");
    assert_eq!(binding(&keys, LeaderAction::ToggleTree), "x");
    assert_eq!(binding(&keys, LeaderAction::QuickSwitcher), "ff");
    assert_eq!(keys.leader_bindings.len(), 40);
}

#[test]
fn copy_link_saved_on_its_old_default_y_reads_as_y_y_so_the_y_group_can_be_typed() {
    let env = TempSpace::empty();
    // As slate saved every binding before `SPC y` became the Copy group.
    write_config(
        &env,
        "[keys.leader_bindings]\ncopy-for-claude = \"c\"\ncopy-link = \"y\"\n",
    );

    let keys = env.config().load_settings().unwrap().keys;

    assert_eq!(binding(&keys, LeaderAction::CopyLink), "yy");
    assert_eq!(binding(&keys, LeaderAction::CopyFileRef), "yf");
    assert_eq!(binding(&keys, LeaderAction::CopyCode), "yc");
    assert_eq!(
        LeaderAction::CopyFileRef.label(),
        "Copy file:line reference"
    );
    assert_eq!(
        LeaderAction::CopyCode.label(),
        "Copy selection as code block"
    );
    assert!(LEADER_GROUPS.contains(&("y", "Copy")));
}

#[test]
fn four_modes_on_spc_1_to_4_and_insights_on_spc_t_i_even_when_saved_on_the_old_defaults() {
    let env = TempSpace::empty();
    // As slate saved every binding while INSIGHTS was SPC 4 and TODAY SPC 5.
    write_config(
        &env,
        "[keys.leader_bindings]\nmode-review = \"3\"\nmode-insights = \"4\"\nmode-today = \"5\"\n",
    );

    let keys = env.config().load_settings().unwrap().keys;

    assert_eq!(binding(&keys, LeaderAction::ModeReview), "3");
    assert_eq!(binding(&keys, LeaderAction::ModeToday), "4");
    assert_eq!(binding(&keys, LeaderAction::ModeInsights), "ti");
    assert_eq!(LeaderAction::ModeInsights.label(), "Insights");
    assert!(LEADER_GROUPS.contains(&("t", "Insights")));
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
    // Still `mode-plan` in config.toml since the mode became BOARD.
    assert_eq!(LeaderAction::ModePlan.name(), "mode-plan");
    assert_eq!(LeaderAction::ModePlan.label(), "BOARD");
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

fn shortcut(keys: &Keys, action: GlobalAction) -> &str {
    keys.shortcuts[&action].as_str()
}

#[test]
fn the_global_shortcuts_default_to_the_switcher_palette_capture_and_preview_keys() {
    let keys = Settings::default().keys;

    let all: Vec<(&str, &str)> = keys
        .shortcuts
        .iter()
        .map(|(action, keys)| (action.name(), keys.as_str()))
        .collect();
    assert_eq!(
        all,
        [
            ("quick-switcher", "cmd+p"),
            ("command-palette", "cmd+shift+p"),
            ("quick-capture", "cmd+shift+space"),
            ("toggle-preview", "cmd+\\"),
            ("run-agent", "cmd+enter"),
        ]
    );
}

#[test]
fn a_shortcut_changed_in_config_toml_keeps_the_others() {
    let env = TempSpace::empty();
    write_config(
        &env,
        "[keys.shortcuts]\nquick-switcher = \"cmd+k\"\ntoggle-preview = \"\"\n",
    );

    let keys = env.config().load_settings().unwrap().keys;

    assert_eq!(shortcut(&keys, GlobalAction::QuickSwitcher), "cmd+k");
    assert_eq!(shortcut(&keys, GlobalAction::TogglePreview), "");
    assert_eq!(shortcut(&keys, GlobalAction::CommandPalette), "cmd+shift+p");
}

#[test]
fn two_shortcuts_on_the_same_keys_are_refused_naming_both() {
    let mut keys = Keys::default();
    keys.shortcuts
        .insert(GlobalAction::TogglePreview, "cmd+p".to_string());

    let err = keys.validate().unwrap_err();

    assert!(err.contains("quick-switcher"), "{err}");
    assert!(err.contains("toggle-preview"), "{err}");
}

#[test]
fn a_shortcut_slate_or_macos_already_uses_is_refused_saying_what_it_does() {
    for (taken, what) in [
        ("cmd+,", "Settings"),
        ("cmd+shift+o", "Space switcher"),
        ("ctrl+h", "pane"),
        ("cmd+c", "Copy"),
    ] {
        let mut keys = Keys::default();
        keys.shortcuts
            .insert(GlobalAction::CommandPalette, taken.to_string());

        let err = keys.validate_on(Os::Mac).unwrap_err();

        assert!(
            err.contains("command-palette") && err.contains(what),
            "{taken}: {err}"
        );
    }
}

#[test]
fn off_macos_cmd_is_ctrl_so_it_takes_the_ctrl_keys() {
    let with = |shortcut: &str| {
        let mut keys = Keys::default();
        keys.shortcuts
            .insert(GlobalAction::TogglePreview, shortcut.to_string());
        keys
    };
    for os in [Os::Linux, Os::Windows] {
        // The defaults stand, though the picker and the grill have Ctrl+P and Ctrl+Enter too.
        assert_eq!(Keys::default().validate_on(os), Ok(()));
        let err = with("cmd+j").validate_on(os).unwrap_err();
        assert!(err.contains("focus the pane below"), "{err}");
        let err = with("ctrl+shift+p").validate_on(os).unwrap_err();
        assert!(err.contains("command-palette"), "{err}");
    }
    assert_eq!(with("cmd+j").validate_on(Os::Mac), Ok(()));
    assert_eq!(with("ctrl+shift+p").validate_on(Os::Mac), Ok(()));
}

#[test]
fn slates_own_ctrl_keys_in_the_grill_and_the_picker_are_reserved() {
    for (taken, what) in [
        ("ctrl+s", "grill"),
        ("ctrl+y", "grill"),
        ("ctrl+c", "rephrase"),
        ("ctrl+n", "picker"),
        ("ctrl+p", "picker"),
        ("ctrl+v", "picker"),
        ("ctrl+x", "picker"),
        ("ctrl+u", "preview"),
        ("ctrl+d", "preview"),
        ("ctrl+q", "picker"),
    ] {
        let mut keys = Keys::default();
        keys.shortcuts
            .insert(GlobalAction::QuickSwitcher, taken.to_string());

        let err = keys.validate().unwrap_err();

        assert!(
            err.contains("quick-switcher") && err.contains(what),
            "{taken}: {err}"
        );
    }
    // Each reserved shortcut is listed once.
    for (i, (k, _)) in RESERVED_SHORTCUTS.iter().enumerate() {
        assert!(
            !RESERVED_SHORTCUTS[i + 1..].iter().any(|(o, _)| o == k),
            "{k}"
        );
    }
}

#[test]
fn every_leader_action_has_a_label_and_every_group_prefix_starts_a_binding() {
    for action in LeaderAction::ALL {
        assert!(!action.label().is_empty(), "{}", action.name());
    }
    assert_eq!(LeaderAction::QuickSwitcher.label(), "Quick switcher");
    assert_eq!(LeaderAction::CommandPalette.label(), "Command palette");
    for (prefix, label) in LEADER_GROUPS {
        assert!(!label.is_empty());
        assert!(
            LeaderAction::ALL
                .iter()
                .any(|a| a.default_keys().len() > prefix.len()
                    && a.default_keys().starts_with(prefix)),
            "{prefix}"
        );
    }
}

#[test]
fn a_shortcut_needs_cmd_ctrl_or_alt_with_its_modifiers_in_order_and_a_known_key() {
    for bad in [
        "p",
        "shift+p",
        "shift+cmd+p",
        "cmd+cmd+p",
        "hyper+p",
        "cmd+P",
        "cmd+pageup",
        "cmd+",
    ] {
        let mut keys = Keys::default();
        keys.shortcuts
            .insert(GlobalAction::QuickSwitcher, bad.to_string());

        let err = keys.validate().unwrap_err();

        assert!(err.contains("quick-switcher"), "{bad}: {err}");
    }
    for good in [
        "ctrl+alt+space",
        "alt+shift+f5",
        "cmd+/",
        "cmd++",
        "alt+enter",
    ] {
        let mut keys = Keys::default();
        keys.shortcuts
            .insert(GlobalAction::QuickSwitcher, good.to_string());

        assert_eq!(keys.validate(), Ok(()), "{good}");
    }
}

#[test]
fn saving_keys_that_clash_is_refused_and_writes_nothing() {
    let env = TempSpace::empty();
    let mut settings = Settings::default();
    settings
        .keys
        .leader_bindings
        .insert(LeaderAction::Zen, "h".to_string());

    let err = env
        .config()
        .save_settings(&settings)
        .unwrap_err()
        .to_string();

    assert!(err.contains("zen") && err.contains("harpoon-add"), "{err}");
    assert!(!env.config_dir().join("config.toml").exists());
}

#[test]
fn shortcuts_cross_the_ipc_boundary_with_the_toml_names() {
    let json = serde_json::to_value(Settings::default().keys).unwrap();

    assert_eq!(json["shortcuts"]["command-palette"], "cmd+shift+p");
    assert_eq!(json["leader_bindings"]["harpoon-1"], "h1");
}
