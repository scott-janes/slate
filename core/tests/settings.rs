//! App settings (`[appearance]`, `[editor]`, `[preview]`) in the same `config.toml` as the
//! Spaces, through slate-core's public API, on temp dirs only.

mod support;

use std::collections::BTreeMap;

use slate_core::code_review::{CodeReviewSettings, CodeView, OpenIn, ReviewStyle};
use slate_core::lsp::ServerSettings;
use slate_core::semantic::SemanticSettings;
use slate_core::session::AppMode;

use slate_core::settings::{
    Appearance, Editor, Keys, LineNumbers, LineWidth, Preview, PreviewLayout, SYSTEM_MONOSPACE,
    Settings, Startup, Theme, Updates, default_font,
};
use support::TempSpace;

fn write_config(env: &TempSpace, toml: &str) {
    std::fs::create_dir_all(env.config_dir()).unwrap();
    std::fs::write(env.config_dir().join("config.toml"), toml).unwrap();
}

fn config_text(env: &TempSpace) -> String {
    std::fs::read_to_string(env.config_dir().join("config.toml")).unwrap()
}

fn custom() -> Settings {
    Settings {
        appearance: Appearance {
            theme: Theme::CatppuccinLatte,
            font_family: Some("Menlo".to_string()),
            font_size: 16,
        },
        editor: Editor {
            vim: false,
            line_width: LineWidth::Column(80),
            line_numbers: LineNumbers::Absolute,
            show_frontmatter: true,
        },
        preview: Preview {
            layout: PreviewLayout::PreviewOnly,
            scroll_sync: false,
        },
        startup: Startup {
            space: Some("work".to_string()),
            restore_session: false,
            mode: AppMode::Write,
        },
        keys: Keys::default(),
        agents: Default::default(),
        notifications: Default::default(),
        history: Default::default(),
        semantic: SemanticSettings {
            enabled: true,
            ..SemanticSettings::default()
        },
        updates: Default::default(),
        code_review: CodeReviewSettings {
            view: CodeView::ByCommit,
            open_in: OpenIn::Last,
            last_style: ReviewStyle::Diff,
            large_in_tour: false,
            large: 500,
            tour: false,
            servers: BTreeMap::from([(
                "gopls".to_string(),
                ServerSettings {
                    command: "gopls -remote=auto".to_string(),
                    off: true,
                },
            )]),
        },
    }
}

#[test]
fn without_a_config_file_the_settings_are_the_defaults() {
    let env = TempSpace::empty();

    let settings = env.config().load_settings().unwrap();

    assert_eq!(
        settings,
        Settings {
            appearance: Appearance {
                theme: Theme::TokyoNightMoon,
                font_family: None,
                font_size: 14,
            },
            editor: Editor {
                vim: true,
                line_width: LineWidth::Full,
                line_numbers: LineNumbers::Relative,
                // The frontmatter hides behind pills until shown.
                show_frontmatter: false,
            },
            preview: Preview {
                layout: PreviewLayout::SideBySide,
                scroll_sync: true,
            },
            startup: Startup {
                space: None,
                restore_session: true,
                mode: AppMode::Today,
            },
            keys: Keys::default(),
            agents: Default::default(),
            notifications: Default::default(),
            history: Default::default(),
            // Semantic search is off until it is turned on (the model downloads then).
            semantic: SemanticSettings {
                enabled: false,
                ..SemanticSettings::default()
            },
            code_review: CodeReviewSettings {
                view: CodeView::ByFile,
                open_in: OpenIn::Hunks,
                last_style: ReviewStyle::Hunks,
                large_in_tour: true,
                large: 300,
                tour: true,
                servers: BTreeMap::new(),
            },
            updates: Updates {
                check: true,
                install_without_app: true,
            },
        }
    );
    assert!(
        !env.config_dir().exists(),
        "loading must not create the config dir"
    );
}

#[test]
fn a_config_with_only_spaces_has_the_default_settings() {
    let env = TempSpace::new();

    assert_eq!(env.config().load_settings().unwrap(), Settings::default());
}

#[test]
fn reads_appearance_and_editor_from_config_toml() {
    let env = TempSpace::empty();
    write_config(
        &env,
        r#"
[appearance]
theme = "catppuccin-latte"
font_family = "Menlo"
font_size = 16

[editor]
vim = false
line_width = 80
line_numbers = "absolute"
show_frontmatter = true

[preview]
layout = "preview-only"
scroll_sync = false

[startup]
space = "work"
restore_session = false
mode = "write"

[semantic]
enabled = true

[code_review]
view = "by-commit"
open_in = "last"
last_style = "diff"
large_in_tour = false
large = 500
tour = false

[code_review.servers.gopls]
command = "gopls -remote=auto"
off = true
"#,
    );

    assert_eq!(env.config().load_settings().unwrap(), custom());
}

#[test]
fn keys_left_out_take_their_defaults() {
    let env = TempSpace::empty();
    write_config(
        &env,
        "[appearance]\ntheme = \"tokyo-night-day\"\n\n[editor]\nline_width = \"full\"\n",
    );

    let settings = env.config().load_settings().unwrap();

    assert_eq!(settings.appearance.theme, Theme::TokyoNightDay);
    assert_eq!(settings.appearance.font_size, 14);
    assert!(settings.editor.vim);
    assert_eq!(settings.editor.line_width, LineWidth::Full);
}

#[test]
fn every_theme_reads_by_its_kebab_case_name() {
    let names = [
        ("tokyo-night-moon", Theme::TokyoNightMoon),
        ("tokyo-night-storm", Theme::TokyoNightStorm),
        ("tokyo-night-night", Theme::TokyoNightNight),
        ("tokyo-night-day", Theme::TokyoNightDay),
        ("catppuccin-mocha", Theme::CatppuccinMocha),
        ("catppuccin-latte", Theme::CatppuccinLatte),
        ("slate-dark", Theme::SlateDark),
        ("slate-light", Theme::SlateLight),
    ];
    for (name, theme) in names {
        let env = TempSpace::empty();
        write_config(&env, &format!("[appearance]\ntheme = \"{name}\"\n"));
        assert_eq!(
            env.config().load_settings().unwrap().appearance.theme,
            theme
        );
    }
}

#[test]
fn an_unknown_theme_is_an_error_naming_it() {
    let env = TempSpace::empty();
    write_config(&env, "[appearance]\ntheme = \"solarized\"\n");

    let err = env.config().load_settings().unwrap_err().to_string();

    assert!(err.contains("solarized"), "error was: {err}");
}

#[test]
fn a_font_size_outside_8_to_48_is_an_error() {
    for size in [7, 49] {
        let env = TempSpace::empty();
        write_config(&env, &format!("[appearance]\nfont_size = {size}\n"));

        let err = env.config().load_settings().unwrap_err().to_string();

        assert!(err.contains("font_size"), "error was: {err}");
    }
}

#[test]
fn a_line_width_outside_40_to_240_columns_is_an_error() {
    for width in ["39", "241", "\"wide\""] {
        let env = TempSpace::empty();
        write_config(&env, &format!("[editor]\nline_width = {width}\n"));

        let err = env.config().load_settings().unwrap_err().to_string();

        assert!(err.contains("line_width"), "error was: {err}");
    }
}

#[test]
fn saved_settings_load_back_and_read_as_toml() {
    let env = TempSpace::empty();

    env.config().save_settings(&custom()).unwrap();

    assert_eq!(env.config().load_settings().unwrap(), custom());
    assert!(
        config_text(&env).starts_with(
            "[appearance]\ntheme = \"catppuccin-latte\"\nfont_family = \"Menlo\"\nfont_size = 16\n\n\
             [editor]\nvim = false\nline_width = 80\nline_numbers = \"absolute\"\nshow_frontmatter = true\n\n\
             [preview]\nlayout = \"preview-only\"\nscroll_sync = false\n\n\
             [startup]\nspace = \"work\"\nrestore_session = false\nmode = \"write\"\n\n[keys]\n"
        ),
        "{}",
        config_text(&env)
    );
}

#[test]
fn a_default_font_is_not_written() {
    let env = TempSpace::empty();

    env.config().save_settings(&Settings::default()).unwrap();

    assert!(
        !config_text(&env).contains("font_family"),
        "{}",
        config_text(&env)
    );
    assert!(
        config_text(&env).contains("line_width = \"full\""),
        "{}",
        config_text(&env)
    );
}

#[test]
fn saving_settings_keeps_the_spaces() {
    let env = TempSpace::with(&["notes", "work"]);

    env.config().save_settings(&custom()).unwrap();

    let names: Vec<String> = env
        .spaces()
        .list()
        .iter()
        .map(|s| s.name().to_string())
        .collect();
    assert_eq!(names, ["notes", "work"]);
    assert_eq!(env.config().load_settings().unwrap(), custom());
}

#[test]
fn saving_spaces_keeps_the_settings() {
    let env = TempSpace::new();
    env.config().save_settings(&custom()).unwrap();

    let mut spaces = env.spaces();
    spaces.add("work", "~/work", false).unwrap();
    env.config().save(&spaces).unwrap();

    assert_eq!(env.config().load_settings().unwrap(), custom());
    assert_eq!(env.spaces().list().len(), 2);
}

#[test]
fn the_default_font_is_monaspace_neon_nf_when_installed() {
    let installed = ["Menlo", "Monaspace Neon", "Monaspace Neon NF"];

    assert_eq!(default_font(&installed), "Monaspace Neon NF");
}

#[test]
fn the_default_font_is_monaspace_neon_without_the_nf_build() {
    let installed = ["Menlo", "Monaspace Neon", "Monaspace Argon NF"];

    assert_eq!(default_font(&installed), "Monaspace Neon");
}

#[test]
fn the_default_font_is_the_system_monospace_without_monaspace_neon() {
    let installed = ["Menlo", "Monaspace Argon"];

    assert_eq!(default_font(&installed), SYSTEM_MONOSPACE);
    assert_eq!(SYSTEM_MONOSPACE, "ui-monospace");
}

#[test]
fn the_chosen_font_is_used_while_installed_otherwise_the_default() {
    let mut appearance = Settings::default().appearance;
    appearance.font_family = Some("Menlo".to_string());

    assert_eq!(appearance.font(&["Menlo", "Monaspace Neon"]), "Menlo");
    assert_eq!(appearance.font(&["Monaspace Neon"]), "Monaspace Neon");

    appearance.font_family = None;
    assert_eq!(
        appearance.font(&["Menlo", "Monaspace Neon NF"]),
        "Monaspace Neon NF"
    );
}

#[test]
fn the_system_monospace_can_be_chosen_without_being_an_installed_family() {
    let mut appearance = Settings::default().appearance;
    appearance.font_family = Some(SYSTEM_MONOSPACE.to_string());

    assert_eq!(appearance.font(&["Monaspace Neon NF"]), SYSTEM_MONOSPACE);
}

#[test]
fn settings_cross_the_ipc_boundary_as_json_with_the_toml_names() {
    let mut json = serde_json::to_value(custom()).unwrap();
    // `keys` has its own test (tests/keys.rs).
    let keys = json.as_object_mut().unwrap().remove("keys").unwrap();
    assert_eq!(keys["leader"], "space");
    // `agents` has its own test (tests/agents.rs).
    let agents = json.as_object_mut().unwrap().remove("agents").unwrap();
    assert_eq!(agents["default"], "claude");
    assert_eq!(agents["opencode"]["headless"], "opencode run <prompt>");
    let notifications = json
        .as_object_mut()
        .unwrap()
        .remove("notifications")
        .unwrap();
    assert_eq!(
        notifications,
        serde_json::json!({
            "enabled": true, "muted_spaces": [], "quiet_hours": false,
            "quiet_from": "22:00", "quiet_to": "08:00",
            "priority_one_only": false, "agent_runs": true
        })
    );

    assert_eq!(
        json,
        serde_json::json!({
            "appearance": { "theme": "catppuccin-latte", "font_family": "Menlo", "font_size": 16 },
            "editor": { "vim": false, "line_width": 80, "line_numbers": "absolute", "show_frontmatter": true },
            "preview": { "layout": "preview-only", "scroll_sync": false },
            "startup": { "space": "work", "restore_session": false, "mode": "write" },
            "history": { "quiet_seconds": 60, "off": [], "auto_sync_spaces": [], "sync_without_app": false },
            "semantic": { "enabled": true, "model": "all-MiniLM-L6-v2" },
            "updates": { "check": true, "install_without_app": true },
            "code_review": {
                "view": "by-commit",
                "open_in": "last",
                "last_style": "diff",
                "large_in_tour": false,
                "large": 500,
                "tour": false,
                "servers": { "gopls": { "command": "gopls -remote=auto", "off": true } }
            }
        })
    );
    json["keys"] = keys;
    json["notifications"] = notifications;
    let back: Settings = serde_json::from_value(json).unwrap();
    assert_eq!(back, custom());
}

#[test]
fn every_preview_layout_reads_by_its_kebab_case_name() {
    for (name, layout) in [
        ("side-by-side", PreviewLayout::SideBySide),
        ("hidden", PreviewLayout::Hidden),
        ("preview-only", PreviewLayout::PreviewOnly),
    ] {
        let env = TempSpace::empty();
        write_config(&env, &format!("[preview]\nlayout = \"{name}\"\n"));

        let settings = env.config().load_settings().unwrap();

        assert_eq!(settings.preview.layout, layout, "{name}");
        assert!(settings.preview.scroll_sync, "{name}");
    }
}

#[test]
fn an_unknown_preview_layout_is_an_error_naming_it() {
    let env = TempSpace::empty();
    write_config(&env, "[preview]\nlayout = \"stacked\"\n");

    let err = env.config().load_settings().unwrap_err().to_string();

    assert!(err.contains("stacked"), "error was: {err}");
}

#[test]
fn startup_opens_the_default_space_and_restores_the_session_unless_changed() {
    let env = TempSpace::empty();
    write_config(&env, "[startup]\nspace = \"work\"\n");

    let startup = env.config().load_settings().unwrap().startup;

    assert_eq!(
        startup,
        Startup {
            space: Some("work".to_string()),
            restore_session: true,
            mode: AppMode::Today,
        }
    );
}

#[test]
fn the_default_startup_space_is_not_written() {
    let env = TempSpace::empty();

    env.config().save_settings(&Settings::default()).unwrap();

    let text = config_text(&env);
    assert!(
        text.contains("[startup]\nrestore_session = true\nmode = \"today\"\n\n[keys]"),
        "{text}"
    );
}

#[test]
fn settings_and_spaces_saved_from_two_threads_at_once_keep_each_others_changes() {
    let env = TempSpace::with(&["notes"]);
    let config = env.config();
    let names: Vec<String> = (0..20).map(|i| format!("space-{i}")).collect();
    for name in &names {
        std::fs::create_dir_all(env.home().join(name)).unwrap();
    }

    std::thread::scope(|s| {
        let spaces = config.clone();
        let home = env.home();
        let names = &names;
        s.spawn(move || {
            for name in names {
                spaces.add_space(name, &home.join(name)).unwrap();
            }
        });
        let settings = config.clone();
        s.spawn(move || {
            for size in 10..30 {
                let mut changed = custom();
                changed.appearance.font_size = size;
                settings.save_settings(&changed).unwrap();
            }
        });
    });

    let listed: Vec<String> = config
        .load()
        .unwrap()
        .list()
        .iter()
        .map(|s| s.name().to_string())
        .collect();
    assert_eq!(listed.len(), 21, "{listed:?}");
    assert_eq!(config.load_settings().unwrap().appearance.font_size, 29);
}

#[test]
fn a_fresh_start_opens_in_the_start_mode_today_unless_changed() {
    let env = TempSpace::empty();
    write_config(&env, "[startup]\nmode = \"plan\"\n");

    assert_eq!(
        env.config().load_settings().unwrap().startup.mode,
        AppMode::Plan
    );
    assert_eq!(Startup::default().mode, AppMode::Today);
}

#[test]
fn history_commits_every_space_after_a_minute_unless_set_otherwise() {
    let env = TempSpace::empty();
    let defaults = env.config().load_settings().unwrap().history;
    assert_eq!(defaults.quiet(), std::time::Duration::from_secs(60));
    assert!(defaults.auto_commit("notes"));

    write_config(&env, "[history]\nquiet_seconds = 1\noff = [\"work\"]\n");
    let history = env.config().load_settings().unwrap().history;

    assert_eq!(
        history.quiet(),
        std::time::Duration::from_secs(5),
        "at least 5 s"
    );
    assert!(!history.auto_commit("work"));
    assert!(history.auto_commit("notes"));
}

#[test]
fn no_space_syncs_by_itself_until_it_is_named() {
    let env = TempSpace::empty();
    assert!(
        !env.config()
            .load_settings()
            .unwrap()
            .history
            .auto_sync("notes")
    );

    // An older slate wrote `auto_sync = true` for every Space: not asked for.
    write_config(&env, "[history]\nauto_sync = true\n");
    assert!(
        !env.config()
            .load_settings()
            .unwrap()
            .history
            .auto_sync("notes")
    );

    write_config(&env, "[history]\nauto_sync_spaces = [\"notes\"]\n");
    let history = env.config().load_settings().unwrap().history;
    assert!(history.auto_sync("notes"));
    assert!(!history.auto_sync("work"));
}

#[test]
fn a_code_review_opens_by_file_until_by_commit_is_chosen() {
    let env = TempSpace::empty();
    let view = || env.config().load_settings().unwrap().code_review.view;
    assert_eq!(view(), CodeView::ByFile);

    let mut settings = env.config().load_settings().unwrap();
    settings.code_review.view = CodeView::ByCommit;
    env.config().save_settings(&settings).unwrap();

    assert!(config_text(&env).contains("[code_review]\nview = \"by-commit\"\n"));
    assert_eq!(view(), CodeView::ByCommit);
}

#[test]
fn code_reviews_open_in_hunks_until_diff_or_the_last_used_is_chosen() {
    let env = TempSpace::empty();
    let opens = || {
        let settings = env.config().load_settings().unwrap().code_review;
        (settings.open_in, settings.last_style)
    };
    assert_eq!(opens(), (OpenIn::Hunks, ReviewStyle::Hunks));

    let mut settings = env.config().load_settings().unwrap();
    settings.code_review.open_in = OpenIn::Last;
    settings.code_review.last_style = ReviewStyle::Diff;
    env.config().save_settings(&settings).unwrap();
    assert!(config_text(&env).contains("open_in = \"last\"\nlast_style = \"diff\"\n"));
    assert_eq!(opens(), (OpenIn::Last, ReviewStyle::Diff));

    write_config(&env, "[code_review]\nopen_in = \"diff\"\n");
    assert_eq!(opens(), (OpenIn::Diff, ReviewStyle::Hunks));
    write_config(
        &env,
        "[code_review]\nopen_in = \"tour\"\nlast_style = \"tour\"\n",
    );
    assert_eq!(opens(), (OpenIn::Tour, ReviewStyle::Tour));
}

#[test]
fn a_code_review_style_slate_does_not_know_is_hunks() {
    let env = TempSpace::empty();
    write_config(
        &env,
        "[code_review]\nview = \"by-commit\"\nopen_in = \"slides\"\nlast_style = \"slides\"\n",
    );
    let settings = env.config().load_settings().unwrap().code_review;
    assert_eq!(settings.view, CodeView::ByCommit);
    assert_eq!(settings.open_in, OpenIn::Hunks);
    assert_eq!(settings.last_style, ReviewStyle::Hunks);
}

#[test]
fn what_is_set_of_a_language_server_is_kept_until_it_is_put_back() {
    let env = TempSpace::empty();
    write_config(
        &env,
        "[code_review.servers.rust-analyzer]\ncommand = \"ra-multiplex\"\n\n[code_review.servers.gopls]\noff = true\n",
    );
    let set = |command: &str, off| ServerSettings {
        command: command.to_string(),
        off,
    };
    let mut settings = env.config().load_settings().unwrap();
    assert_eq!(
        settings.code_review.servers,
        BTreeMap::from([
            ("rust-analyzer".to_string(), set("ra-multiplex", false)),
            ("gopls".to_string(), set("", true)),
        ])
    );

    settings.code_review.servers.remove("gopls");
    env.config().save_settings(&settings).unwrap();
    assert_eq!(env.config().load_settings().unwrap(), settings);
    assert!(!config_text(&env).contains("gopls"));

    settings.code_review.servers.clear();
    env.config().save_settings(&settings).unwrap();
    assert!(!config_text(&env).contains("servers"));
}
