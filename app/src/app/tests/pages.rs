//! Page commands through `WindowSpace`: saves and conflicts, tasks,
//! file ops, pins, templates, links, images, Copy for agent.

use super::*;

#[test]
fn a_save_based_on_text_the_disk_no_longer_has_writes_nothing_and_returns_the_disks_text() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::write(root.path().join("notes/b.md"), "# B, by Claude\n").unwrap();

    let saved = notes(&config).save_page("b.md", "# B\n", "# B, mine\n");

    assert_eq!(
        saved.unwrap(),
        Saved::Changed {
            disk: "# B, by Claude\n".to_string()
        }
    );
    assert_eq!(
        serde_json::to_value(Saved::Saved).unwrap(),
        serde_json::json!({ "kind": "saved" })
    );
    assert_eq!(
        notes(&config).read_page("b.md").unwrap(),
        "# B, by Claude\n"
    );
}

#[test]
fn a_conflicts_losing_side_is_kept_in_the_spaces_data_folder() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let at: DateTime = "2026-12-24T09:30:00".parse().unwrap();

    let kept = notes(&config)
        .keep_conflict("plans/a.md", "# mine\n", at)
        .unwrap();

    assert_eq!(
        kept,
        root.path()
            .join("data/notes/conflicts/plans/a.2026-12-24T09-30-00.md")
    );
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "# mine\n");
}

#[test]
fn pages_are_read_in_the_named_space() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::create_dir_all(root.path().join("home/work")).unwrap();
    std::fs::write(root.path().join("home/work/b.md"), "# Work B\n").unwrap();
    add_space(
        &config,
        "work",
        &root.path().join("home/work").display().to_string(),
    )
    .unwrap();

    assert_eq!(
        WindowSpace::new(&config, "work", None)
            .read_page("b.md")
            .unwrap(),
        "# Work B\n"
    );
    assert_eq!(notes(&config).read_page("b.md").unwrap(), "# B\n");
}

#[test]
fn git_state_is_none_for_a_space_that_is_not_a_repo_and_the_branch_once_it_is() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());

    assert_eq!(notes(&config).git_state().unwrap(), None);

    create_space(&config, "notes").unwrap();
    let state = notes(&config).git_state().unwrap().expect("a git repo");
    // plans/a.md and b.md, not committed yet.
    assert_eq!(state.uncommitted, 2, "{state:?}");
}

#[test]
fn the_sidebars_page_commands_make_move_and_delete_pages_and_folders_in_the_space() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let notes = notes(&config);

    notes.create_page("inbox/idea.md").unwrap();
    notes.create_folder("archive/2026").unwrap();
    notes.move_page("plans/a.md", "archive/a.md").unwrap();
    let copy = notes
        .delete_page("b.md", "2026-12-24T09:30:00".parse().unwrap())
        .unwrap();
    assert_eq!(
        copy,
        root.path()
            .join("data/notes/trash/b.2026-12-24T09-30-00.md")
    );
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "# B\n");

    let view = space(&config, "notes", None, AppMode::Write).unwrap();
    assert_eq!(view.pages, ["archive/a.md", "inbox/idea.md"]);
    assert_eq!(view.folders, ["archive", "archive/2026", "inbox", "plans"]);
    assert_eq!(
        notes.create_page("inbox/idea.md"),
        Err("there is already a Page `inbox/idea.md` in Space `notes`".to_string())
    );
    assert!(notes.move_page("archive/a.md", "../out.md").is_err());
    assert!(!root.path().join("out.md").exists());
}

#[test]
fn a_saved_page_reads_back_and_keeps_its_uid() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());

    let notes = notes(&config);
    let read = notes.read_page("plans/a.md").unwrap();
    let saved = notes.save_page("plans/a.md", &read, "# A, edited\n");

    assert_eq!(saved.unwrap(), Saved::Saved);
    assert_eq!(
        notes.read_page("plans/a.md").unwrap(),
        "---\nuid: k3f9x2qa\n---\n# A, edited\n"
    );
}

#[test]
fn toggling_a_task_ticks_a_card_with_its_done_date_and_returns_the_page() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let notes = notes(&config);
    notes
        .save_page(
            "b.md",
            "# B\n",
            "# B\n* [ ] Ship [status: in-progress]\n- [ ] plain\n",
        )
        .unwrap();
    let today: Date = "2026-12-24".parse().unwrap();

    let card = notes.toggle_task("b.md", 2, "* [ ] Ship [status: in-progress]", today);
    let plain = notes.toggle_task("b.md", 3, "- [ ] plain", today);

    let after = "# B\n* [x] Ship [status: in-progress] [done: 2026-12-24]\n- [x] plain\n";
    assert_eq!(
        card.unwrap(),
        ToggledTask {
            done: true,
            text: "# B\n* [x] Ship [status: in-progress] [done: 2026-12-24]\n- [ ] plain\n"
                .to_string(),
        }
    );
    assert_eq!(
        plain.unwrap(),
        ToggledTask {
            done: true,
            text: after.to_string(),
        }
    );
    assert_eq!(notes.read_page("b.md").unwrap(), after);
}

#[test]
fn toggling_a_line_that_changed_is_an_error_and_changes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let today: Date = "2026-12-24".parse().unwrap();

    let notes = notes(&config);

    let err = notes
        .toggle_task("b.md", 1, "- [ ] gone", today)
        .unwrap_err();

    assert!(err.contains("line 1 of `b.md`"), "{err}");
    assert_eq!(notes.read_page("b.md").unwrap(), "# B\n");
}

#[test]
fn pins_follow_a_page_moved_or_deleted_from_the_app() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let notes = notes(&config);
    notes.pin_page("b").unwrap();
    notes.pin_page("k3f9x2qa").unwrap();
    assert_eq!(notes.pins().unwrap(), ["b.md", "plans/a.md"]);

    notes.move_page("b.md", "done/b.md").unwrap();
    let at = "2026-12-24T10:00:00".parse().unwrap();
    notes.delete_page("plans/a.md", at).unwrap();

    assert_eq!(notes.pins().unwrap(), ["done/b.md"]);
    assert_eq!(
        notes.pin_page("nope").unwrap_err(),
        "no Page `nope.md` in Space `notes`"
    );
}

#[test]
fn new_from_template_lands_in_the_inbox_and_new_template_in_templates() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let today: Date = "2026-12-24".parse().unwrap();

    let made = notes(&config).create_template("Meeting").unwrap();
    let page = notes(&config)
        .create_from_template("Meeting", "Standup", None, today)
        .unwrap();
    let listed = notes(&config).templates().unwrap();

    assert_eq!(made, "templates/Meeting.md");
    assert_eq!(page, "inbox/Standup.md");
    assert_eq!(listed[0].name, "Plan");
    assert_eq!(listed[0].source, "built-in");
    let meeting = listed.iter().find(|t| t.name == "Meeting").unwrap();
    assert_eq!(meeting.source, "space");
    assert_eq!(meeting.path.as_deref(), Some("templates/Meeting.md"));
}

#[test]
fn moving_a_page_by_its_uid_marks_its_old_path_removed_as_the_apps_own() {
    use slate_core::watcher::ChangeKind;
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let (watcher, timing, rx) = watched(&config);

    let notes = WindowSpace::new(&config, "notes", Some(&watcher));
    notes.move_page("k3f9x2qa", "c.md").unwrap();
    let batch = next_batch(&watcher, &timing, &rx, &["c.md", "plans/a.md"]);

    assert_eq!(
        batch.changes,
        [
            change("c.md", ChangeKind::Added, Origin::Own),
            change("plans/a.md", ChangeKind::Removed, Origin::Own),
        ]
    );
}

#[test]
fn copy_link_gives_a_page_a_uid_once_and_returns_its_stable_link() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());

    let first = notes(&config).copy_link("b.md").unwrap();
    let again = notes(&config).copy_link("b.md").unwrap();
    let kept = notes(&config).copy_link("plans/a.md").unwrap();

    let uid = first.strip_prefix("slate://notes/page/").unwrap();
    assert_eq!(uid.len(), 8, "{first}");
    assert_eq!(again, first);
    assert_eq!(
        std::fs::read_to_string(root.path().join("notes/b.md")).unwrap(),
        format!("---\nuid: {uid}\n---\n# B\n")
    );
    assert_eq!(kept, "slate://notes/page/k3f9x2qa");
}

#[test]
fn a_pasted_image_is_saved_beside_its_page_and_read_back_as_a_data_url() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());

    // "iVBORw0K" is base64 for the PNG signature's first bytes.
    let first = notes(&config)
        .save_image("plans/a.md", "png", "iVBORw0K")
        .unwrap();
    let second = notes(&config)
        .save_image("plans/a.md", "png", "iVBORw0K")
        .unwrap();
    let shown = notes(&config).page_image("plans/a.md", &first).unwrap();
    let bad = notes(&config)
        .save_image("plans/a.md", "png", "not base64!")
        .unwrap_err();
    let outside = notes(&config)
        .page_image("plans/a.md", "../../x.png")
        .unwrap_err();

    assert_eq!(first, "assets/a-1.png");
    assert_eq!(second, "assets/a-2.png");
    assert_eq!(
        std::fs::read(root.path().join("notes/plans/assets/a-1.png")).unwrap(),
        b"\x89PNG\r\n"
    );
    assert_eq!(shown, "data:image/png;base64,iVBORw0K");
    assert!(bad.starts_with("the pasted image isn't readable"), "{bad}");
    assert!(
        outside.contains("isn't an image file inside Space"),
        "{outside}"
    );
}

#[test]
fn copy_for_agent_gives_the_pages_next_step_with_its_slate_link() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let env = super::agents::agent_env(root.path());
    std::fs::create_dir_all(root.path().join("notes/plans/tickets")).unwrap();
    let ticket = root.path().join("notes/plans/tickets/TICK-001.md");
    std::fs::write(&ticket, "---\ntype: ticket\nuid: k3f9x2qa\n---\n# T\n").unwrap();
    let plan = root.path().join("notes/plans/plan.md");
    std::fs::write(&plan, "---\ntype: plan\nstage: draft\n---\n# P\n").unwrap();
    let copy = |path: &str, step| notes(&config).copy_for_agent(path, step, &env);

    assert_eq!(
        copy("plans/tickets/TICK-001.md", None).unwrap(),
        "/sw:build \"slate://notes/page/k3f9x2qa\""
    );
    // A Page with no uid gets one, and the link names it.
    let copied = copy("plans/plan.md", None).unwrap();
    let text = std::fs::read_to_string(&plan).unwrap();
    let uid = text.lines().find_map(|l| l.strip_prefix("uid: ")).unwrap();
    assert_eq!(copied, format!("/sw:grill \"slate://notes/page/{uid}\""));
    // A step asked for is the one copied, whatever the Page's own is.
    assert_eq!(
        copy("plans/tickets/TICK-001.md", Some("grill")).unwrap(),
        "/sw:grill \"slate://notes/page/k3f9x2qa\""
    );
    assert!(
        copy("b.md", None)
            .unwrap_err()
            .starts_with("Copy for agent has no `/sw:` command for `b.md`")
    );
    assert!(
        !std::fs::read_to_string(root.path().join("notes/b.md"))
            .unwrap()
            .contains("uid:"),
        "a refused copy writes nothing"
    );
}

#[test]
fn copy_for_agent_follows_the_agent_the_step_runs_with() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let env = super::agents::agent_env(root.path());
    let ticket = root.path().join("notes/t.md");
    let before = "---\ntype: ticket\n---\n# T\n";
    std::fs::write(&ticket, before).unwrap();
    let mut settings = config.load_settings().unwrap();
    settings.agents.default = slate_core::agents::AgentKind::OpenCode;
    config.save_settings(&settings).unwrap();

    let refused = notes(&config)
        .copy_for_agent("t.md", None, &env)
        .unwrap_err();
    assert!(refused.contains("can't find the sw skills"), "{refused}");
    assert_eq!(std::fs::read_to_string(&ticket).unwrap(), before);

    settings.agents.sw_skills = "/skills".into();
    config.save_settings(&settings).unwrap();
    std::fs::write(&ticket, "---\ntype: ticket\nuid: k3f9x2qa\n---\n# T\n").unwrap();
    assert_eq!(
        notes(&config)
            .copy_for_agent("t.md", None, &env)
            .unwrap()
            .replace('\\', "/"),
        "Read the skill at /skills/build/SKILL.md and follow it, with the argument \"slate://notes/page/k3f9x2qa\"."
    );
}
