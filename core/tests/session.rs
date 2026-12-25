//! The session (which windows were open on which Space and Page) and which
//! windows open on start, through slate-core's public API, on temp dirs only.

mod support;

use slate_core::session::{AppMode, Density, Session, SessionWindow, startup_windows};
use slate_core::settings::Startup;
use support::TempSpace;

fn window(space: &str, page: Option<&str>) -> SessionWindow {
    SessionWindow {
        space: space.to_string(),
        page: page.map(str::to_string),
        mode: None,
        density: None,
    }
}

fn session(windows: &[SessionWindow]) -> Session {
    Session {
        windows: windows.to_vec(),
    }
}

const RESTORE: Startup = Startup {
    space: None,
    restore_session: true,
    mode: AppMode::Today,
};

/// A window opened fresh (not restored): in the start mode.
fn fresh(space: &str) -> SessionWindow {
    SessionWindow {
        mode: Some(AppMode::Today),
        ..window(space, None)
    }
}

#[test]
fn without_a_session_file_the_session_is_empty() {
    let env = TempSpace::empty();

    assert_eq!(env.config().load_session().unwrap(), Session::default());
    assert!(!env.config_dir().exists());
}

#[test]
fn a_saved_session_loads_back_from_its_own_file() {
    let env = TempSpace::with(&["notes", "work"]);
    let saved = session(&[window("notes", Some("plans/a.md")), window("work", None)]);

    env.config().save_session(&saved).unwrap();

    assert_eq!(env.config().load_session().unwrap(), saved);
    let text = std::fs::read_to_string(env.config_dir().join("session.toml")).unwrap();
    assert_eq!(
        text,
        "[[window]]\nspace = \"notes\"\npage = \"plans/a.md\"\n\n[[window]]\nspace = \"work\"\n"
    );
    assert_eq!(
        env.spaces().list().len(),
        2,
        "the Spaces config is untouched"
    );
}

#[test]
fn a_session_file_that_is_not_toml_is_an_error_naming_it() {
    let env = TempSpace::empty();
    std::fs::create_dir_all(env.config_dir()).unwrap();
    std::fs::write(env.config_dir().join("session.toml"), "[[window]\n").unwrap();

    let err = env.config().load_session().unwrap_err().to_string();

    assert!(err.contains("session.toml"), "{err}");
}

#[test]
fn startup_reopens_the_last_sessions_windows_and_pages() {
    let env = TempSpace::with(&["notes", "work"]);
    let last = session(&[window("work", Some("a.md")), window("notes", None)]);

    let windows = startup_windows(&env.spaces(), &RESTORE, &last);

    assert_eq!(windows, last.windows);
}

#[test]
fn startup_leaves_out_spaces_no_longer_configured_and_repeats() {
    let env = TempSpace::with(&["notes", "work"]);
    let last = session(&[
        window("gone", Some("a.md")),
        window("work", Some("a.md")),
        window("work", Some("b.md")),
    ]);

    let windows = startup_windows(&env.spaces(), &RESTORE, &last);

    assert_eq!(windows, [window("work", Some("a.md"))]);
}

#[test]
fn with_no_session_startup_opens_the_default_space() {
    let env = TempSpace::with(&["notes", "work"]);

    let windows = startup_windows(&env.spaces(), &RESTORE, &Session::default());

    assert_eq!(windows, [fresh("notes")]);
}

#[test]
fn without_restoring_startup_opens_the_chosen_space_only() {
    let env = TempSpace::with(&["notes", "work"]);
    let last = session(&[window("notes", Some("a.md"))]);
    let startup = Startup {
        space: Some("work".to_string()),
        restore_session: false,
        mode: AppMode::Today,
    };

    let windows = startup_windows(&env.spaces(), &startup, &last);

    assert_eq!(windows, [fresh("work")]);
}

#[test]
fn a_chosen_startup_space_no_longer_configured_falls_back_to_the_default() {
    let env = TempSpace::with(&["notes", "work"]);
    let startup = Startup {
        space: Some("gone".to_string()),
        restore_session: false,
        mode: AppMode::Today,
    };

    let windows = startup_windows(&env.spaces(), &startup, &Session::default());

    assert_eq!(windows, [fresh("notes")]);
}

#[test]
fn sessions_saved_from_two_threads_at_once_all_succeed_and_one_of_them_is_kept() {
    let env = TempSpace::with(&["notes", "work"]);
    let config = env.config();
    let a = session(&[window("notes", Some("a.md"))]);
    let b = session(&[window("work", Some("b.md"))]);

    std::thread::scope(|s| {
        for saved in [&a, &b] {
            let config = config.clone();
            s.spawn(move || {
                for _ in 0..200 {
                    config.save_session(saved).unwrap();
                }
            });
        }
    });

    let kept = config.load_session().unwrap();
    assert!(kept == a || kept == b, "{kept:?}");
    let leftovers: Vec<_> = std::fs::read_dir(env.config_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n != "config.toml" && n != "session.toml")
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

#[test]
fn a_windows_app_mode_is_saved_with_it_and_restored_on_start() {
    let env = TempSpace::with(&["notes", "work"]);
    let plan = SessionWindow {
        mode: Some(AppMode::Plan),
        ..window("notes", Some("plans/a.md"))
    };
    let saved = session(&[plan.clone(), window("work", None)]);

    env.config().save_session(&saved).unwrap();

    let text = std::fs::read_to_string(env.config_dir().join("session.toml")).unwrap();
    assert_eq!(
        text,
        "[[window]]\nspace = \"notes\"\npage = \"plans/a.md\"\nmode = \"plan\"\n\n[[window]]\nspace = \"work\"\n"
    );
    let loaded = env.config().load_session().unwrap();
    assert_eq!(loaded, saved);
    assert_eq!(
        startup_windows(&env.spaces(), &RESTORE, &loaded)[0].mode,
        Some(AppMode::Plan)
    );
}

#[test]
fn every_app_mode_reads_by_its_name() {
    let env = TempSpace::with(&["notes"]);
    for (name, mode) in [
        ("write", AppMode::Write),
        ("plan", AppMode::Plan),
        ("review", AppMode::Review),
        ("insights", AppMode::Insights),
        ("today", AppMode::Today),
    ] {
        std::fs::create_dir_all(env.config_dir()).unwrap();
        std::fs::write(
            env.config_dir().join("session.toml"),
            format!("[[window]]\nspace = \"notes\"\nmode = \"{name}\"\n"),
        )
        .unwrap();
        assert_eq!(
            env.config().load_session().unwrap().windows[0].mode,
            Some(mode)
        );
    }
}

#[test]
fn a_fresh_start_opens_in_the_start_mode_and_a_restored_window_keeps_its_own() {
    let env = TempSpace::with(&["notes", "work"]);
    let write_start = Startup {
        mode: AppMode::Write,
        ..RESTORE
    };

    let fresh_windows = startup_windows(&env.spaces(), &write_start, &Session::default());
    let restored = startup_windows(&env.spaces(), &RESTORE, &session(&[window("work", None)]));

    assert_eq!(fresh_windows[0].mode, Some(AppMode::Write));
    // Restored: its own mode (none written is WRITE), not the start mode.
    assert_eq!(restored, [window("work", None)]);
}

#[test]
fn a_windows_board_density_is_saved_with_it_and_restored_on_start() {
    let env = TempSpace::with(&["notes"]);
    let compact = SessionWindow {
        mode: Some(AppMode::Plan),
        density: Some(Density::Compact),
        ..window("notes", None)
    };

    env.config()
        .save_session(&session(std::slice::from_ref(&compact)))
        .unwrap();

    let text = std::fs::read_to_string(env.config_dir().join("session.toml")).unwrap();
    assert_eq!(
        text,
        "[[window]]\nspace = \"notes\"\nmode = \"plan\"\ndensity = \"compact\"\n"
    );
    let loaded = env.config().load_session().unwrap();
    assert_eq!(
        startup_windows(&env.spaces(), &RESTORE, &loaded)[0].density,
        Some(Density::Compact)
    );
}
