//! Quick capture and notifications.

use super::*;

#[test]
fn quick_capture_saves_into_the_default_space_and_says_where() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let day: Date = "2026-12-24".parse().unwrap();
    let note = Capture::Note("Plan a CSV import".to_string());
    let todo = Capture::Todo("Book dentist".to_string());
    let target = |space: &str, path: &str| CaptureTarget {
        space: space.to_string(),
        path: path.to_string(),
    };

    assert_eq!(
        capture_target(&config, &note).unwrap(),
        target("notes", "inbox/plan-a-csv-import.md")
    );
    let watchers = SpaceWatchers::default();
    assert_eq!(
        capture(&config, |s| watchers.share(s), &note, day).unwrap(),
        target("notes", "inbox/plan-a-csv-import.md")
    );
    // Never over it: the next one takes the next name.
    assert_eq!(
        capture(&config, |s| watchers.share(s), &note, day).unwrap(),
        target("notes", "inbox/plan-a-csv-import-2.md")
    );
    assert_eq!(
        capture(&config, |s| watchers.share(s), &todo, day).unwrap(),
        target("notes", "todo.md")
    );
    assert_eq!(
        std::fs::read_to_string(root.path().join("notes/todo.md")).unwrap(),
        "* [ ] Book dentist\n"
    );
    assert!(
        capture(
            &config,
            |s| watchers.share(s),
            &Capture::Todo(" ".to_string()),
            day
        )
        .is_err()
    );
}

#[test]
fn quick_capture_opens_in_the_focused_window_else_the_default_spaces_else_the_first() {
    let mut windows = Windows::default();
    assert_eq!(capture_window(&windows, None, "notes"), None);
    windows.open("main", "work", None);
    windows.open("space-1", "notes", None);

    assert_eq!(
        capture_window(&windows, Some("main"), "notes").as_deref(),
        Some("main")
    );
    assert_eq!(
        capture_window(&windows, None, "notes").as_deref(),
        Some("space-1")
    );
    assert_eq!(
        capture_window(&windows, Some("gone"), "home").as_deref(),
        Some("main")
    );
}

#[test]
fn a_run_is_told_to_the_notifier_once_it_has_ended() {
    let mut run = crate::agent::RunRecord {
        id: 7,
        space: "notes".to_string(),
        page: "plans/v1/plan.md".to_string(),
        plan: None,
        plan_uid: None,
        agent: AgentKind::Claude,
        mode: RunMode::Headless,
        command: String::new(),
        prompt: String::new(),
        session: None,
        started: 1,
        ended: None,
        exit_code: None,
        pages: Vec::new(),
        running: true,
        ticket: None,
        worktree: None,
    };
    assert!(finished_run(&run).is_none());
    run.running = false;
    assert!(finished_run(&run).is_none(), "not started yet");
    run.ended = Some(2);
    run.exit_code = Some(0);
    let finished = finished_run(&run).unwrap();
    assert_eq!(
        (
            finished.id,
            finished.space.as_str(),
            finished.page.as_str(),
            finished.agent.as_str(),
            finished.exit_code
        ),
        (7, "notes", "plans/v1/plan.md", "Claude Code", Some(0))
    );
}

#[test]
fn a_notification_click_opens_its_page_by_its_path_link() {
    let note = Notification {
        space: "notes".to_string(),
        path: "plans/v1/plan.md".to_string(),
        line: None,
        title: String::new(),
        body: String::new(),
    };
    let link = notification_link(&note);
    assert_eq!(link, "slate://notes/open/plans/v1/plan");
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::create_dir_all(root.path().join("notes/plans/v1")).unwrap();
    std::fs::write(root.path().join("notes/plans/v1/plan.md"), "# V1\n").unwrap();
    let target = route_link(&config, &Windows::default(), &link).unwrap();
    assert_eq!(target.path, "plans/v1/plan.md");
}
