//! Spaces and windows: the session, switching, listing and adding Spaces.

use super::*;

#[test]
fn a_command_for_the_space_a_window_showed_before_a_switch_is_refused() {
    let mut windows = Windows::default();
    windows.open("main", "notes", None);

    assert_eq!(windows.space_checked("main", "notes"), Ok("notes"));
    windows.switch("main", "work");
    assert_eq!(
        windows.space_checked("main", "notes"),
        Err("this window shows Space `work` now, not `notes`".to_string())
    );
}

#[test]
fn switching_to_a_space_another_window_shows_names_that_window_and_changes_nothing() {
    let mut windows = Windows::default();
    windows.open("main", "notes", Some("a.md".to_string()));
    windows.open("space-2", "work", None);

    assert_eq!(windows.switch("main", "work"), Some("space-2".to_string()));
    assert_eq!(windows.space_of("main"), Some("notes"));
    assert_eq!(windows.page_of("main"), Some("a.md"));
    assert_eq!(windows.switch("space-2", "work"), None, "its own Space");
}

#[test]
fn a_window_that_fails_to_open_is_taken_back_out_of_the_session() {
    let windows = Mutex::new(Windows::default());
    windows.lock().unwrap().open("main", "notes", None);
    let before = windows.lock().unwrap().session();

    let err = open_window_with(&windows, "work", None, None, |_| {
        Err("no window".to_string())
    });
    let opened = open_window_with(&windows, "chalk", None, None, |_| Ok(())).unwrap();

    assert_eq!(err, Err("no window".to_string()));
    assert_eq!(windows.lock().unwrap().showing("work"), None);
    let mut after = before.windows.clone();
    after.push(SessionWindow {
        space: "chalk".to_string(),
        page: None,
        mode: None,
        density: None,
    });
    assert_eq!(windows.lock().unwrap().session().windows, after);
    assert_eq!(
        windows.lock().unwrap().showing("chalk"),
        Some(opened.as_str())
    );
}

#[test]
fn space_lists_a_spaces_pages_and_the_page_to_reopen() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());

    assert_eq!(
        space(&config, "notes", Some("b.md"), AppMode::Review).unwrap(),
        SpaceView {
            name: "notes".to_string(),
            path: root.path().join("notes"),
            exists: true,
            pages: vec!["b.md".to_string(), "plans/a.md".to_string()],
            folders: vec!["plans".to_string()],
            private: Vec::new(),
            page: Some("b.md".to_string()),
            mode: AppMode::Review,
        }
    );
}

#[test]
fn a_space_whose_folder_is_missing_has_no_pages_until_created() {
    let root = tempfile::tempdir().unwrap();
    let config = SpacesConfig::new(root.path().join("config"), root.path().join("home"))
        .with_cache_root(root.path().join("cache"));

    let missing = space(&config, "chalk", None, AppMode::Write).unwrap();
    create_space(&config, "chalk").unwrap();
    WindowSpace::new(&config, "chalk", None)
        .save_page("a.md", "", "# A\n")
        .unwrap();
    let created = space(&config, "chalk", None, AppMode::Write).unwrap();

    assert_eq!((missing.exists, missing.pages.len()), (false, 0));
    assert_eq!(missing.path, root.path().join("home/chalk"));
    assert!(created.exists);
    assert_eq!(created.pages, ["a.md"]);
    assert!(root.path().join("home/chalk/.git").is_dir());
}

#[test]
fn spaces_lists_each_with_its_default_mcp_access_and_folder() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::create_dir_all(root.path().join("home/work")).unwrap();

    add_space(
        &config,
        "work",
        &root.path().join("home/work").display().to_string(),
    )
    .unwrap();
    set_mcp_access(&config, "work", McpAccess::ReadOnly).unwrap();
    let listed = spaces(&config).unwrap();

    assert_eq!(
        listed,
        [
            SpaceInfo {
                name: "notes".to_string(),
                path: root.path().join("notes"),
                default: true,
                mcp: McpAccess::ReadWrite,
                exists: true,
            },
            SpaceInfo {
                name: "work".to_string(),
                path: root.path().join("home/work"),
                default: false,
                mcp: McpAccess::ReadOnly,
                exists: true,
            },
        ]
    );
    assert_eq!(
        serde_json::to_value(&listed[1]).unwrap()["mcp"],
        "read-only"
    );
}

#[test]
fn adding_a_space_with_a_taken_name_is_an_error() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());

    let err = add_space(&config, "notes", &root.path().display().to_string()).unwrap_err();

    assert!(err.contains("`notes` is listed twice"), "{err}");
}

#[test]
fn windows_track_their_space_and_page_as_the_session() {
    let mut windows = Windows::default();
    windows.open("main", "notes", Some("a.md".to_string()));
    let second = windows.new_label();
    windows.open(&second, "work", None);
    windows.set_page(&second, Some("b.md".to_string()));

    assert_eq!(windows.showing("work"), Some(second.as_str()));
    assert_eq!(windows.showing("gone"), None);
    assert_ne!(second, "main");
    assert_eq!(
        windows.session(),
        Session {
            windows: vec![
                SessionWindow {
                    space: "notes".to_string(),
                    page: Some("a.md".to_string()),
                    mode: None,
                    density: None,
                },
                SessionWindow {
                    space: "work".to_string(),
                    page: Some("b.md".to_string()),
                    mode: None,
                    density: None,
                },
            ],
        }
    );

    assert_eq!(windows.switch("main", "chalk"), None);
    assert_eq!(windows.space_of("main"), Some("chalk"));
    assert_eq!(windows.page_of("main"), None);
}

#[test]
fn a_windows_app_mode_is_kept_in_the_session_and_across_a_space_switch() {
    let mut windows = Windows::default();
    windows.open("main", "notes", Some("a.md".to_string()));
    assert_eq!(windows.mode_of("main"), AppMode::Write);

    windows.set_mode("main", AppMode::Plan);
    windows.switch("main", "work");

    assert_eq!(windows.mode_of("main"), AppMode::Plan);
    assert_eq!(windows.session().windows[0].mode, Some(AppMode::Plan));
    windows.set_mode("main", AppMode::Write);
    assert_eq!(
        windows.session().windows[0].mode,
        None,
        "WRITE, the default, is left out of session.toml"
    );
}

#[test]
fn a_windows_board_density_is_kept_in_the_session_and_across_a_space_switch() {
    let mut windows = Windows::default();
    windows.open("main", "notes", None);
    assert_eq!(windows.density_of("main"), Density::Comfortable);

    windows.set_density("main", Density::Compact);
    windows.switch("main", "work");

    assert_eq!(windows.density_of("main"), Density::Compact);
    assert_eq!(windows.session().windows[0].density, Some(Density::Compact));
    windows.set_density("main", Density::Comfortable);
    assert_eq!(
        windows.session().windows[0].density,
        None,
        "comfortable, the default, is left out of session.toml"
    );
}

#[test]
fn a_window_reopened_from_the_session_gets_its_mode_back() {
    let windows = Mutex::new(Windows::default());

    let label = open_window_with(&windows, "work", None, Some(AppMode::Today), |_| Ok(())).unwrap();

    assert_eq!(windows.lock().unwrap().mode_of(&label), AppMode::Today);
}

#[test]
fn closing_a_window_drops_it_from_the_session_but_the_last_one_stays() {
    let mut windows = Windows::default();
    windows.open("main", "notes", None);
    let second = windows.new_label();
    windows.open(&second, "work", None);

    windows.close("main");
    windows.close(&second);

    assert_eq!(
        windows.session().windows,
        [SessionWindow {
            space: "work".to_string(),
            page: None,
            mode: None,
            density: None,
        }]
    );
    assert_ne!(windows.new_label(), second, "labels aren't reused");
}
