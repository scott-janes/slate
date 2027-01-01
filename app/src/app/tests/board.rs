//! BOARD and TODAY: the Board, grill rounds, todos, plans, filing, INSIGHTS.

use super::*;

#[test]
fn the_weekly_review_is_the_apps_own_write_and_a_second_run_leaves_it() {
    use slate_core::watcher::ChangeKind;
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    // The review's folder exists before the watcher: inotify attaches a
    // watch for a new folder when its create event is handled, so a file
    // written in the same tick would be missed (macOS never raced here).
    std::fs::create_dir_all(root.path().join("notes/reviews/weekly")).unwrap();
    let (watcher, timing, rx) = watched(&config);
    let today: Date = "2026-12-24".parse().unwrap();

    let notes = WindowSpace::new(&config, "notes", Some(&watcher));
    let review = notes.weekly_review(today).unwrap();
    assert_eq!(
        (review.path.as_str(), review.created),
        ("reviews/weekly/2026-W52.md", true)
    );
    let batch = next_batch(&watcher, &timing, &rx, &["reviews/weekly/2026-W52.md"]);
    assert_eq!(
        batch.changes,
        vec![change(
            "reviews/weekly/2026-W52.md",
            ChangeKind::Added,
            Origin::Own
        )]
    );
    assert!(!notes.weekly_review(today).unwrap().created);
}

#[test]
fn insights_take_a_range_and_refuse_another() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let today: Date = "2026-12-24".parse().unwrap();
    let week = insights(&config, 7, None, today).unwrap();
    assert_eq!(
        (week.from.as_str(), week.spaces.clone()),
        ("2026-12-18", vec!["notes".to_string()])
    );
    assert!(
        insights(&config, 5, None, today)
            .unwrap_err()
            .contains("7, 14, 30 or 90")
    );
}

#[test]
fn grill_round_reads_a_rounds_text_and_nothing_else() {
    let round = grill_round(
        "---\ntype: grill-round\nstatus: awaiting-you\n---\n* [ ] **Q1 — A?**\n  * suggestion: yes\n  * rephrase: please\n",
    )
    .unwrap();

    assert_eq!(round.status, "awaiting-you");
    assert_eq!(round.questions.len(), 1);
    assert!(round.questions[0].rephrase);
    assert_eq!(grill_round("# Just a Page\n* [ ] **Q1 — A?**\n"), None);
}

#[test]
fn the_grill_forms_commands_reopen_a_question_and_ask_for_a_rephrase() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::write(
        root.path().join("notes/plans/round-01.md"),
        "---\ntype: grill-round\nstatus: answered\ndone: 2026-12-24\n---\n* [x] **Q1 — A?**\n  * suggestion: yes\n  * answer: no\n",
    )
    .unwrap();
    let notes = notes(&config);

    let reopened = notes.reopen_grill("plans/round-01.md", "Q1").unwrap();
    let rephrased = notes.rephrase_grill("plans/round-01.md", "Q1").unwrap();

    assert_eq!(
        (reopened[0].state, reopened[0].answer.as_str()),
        (slate_core::grill::QuestionState::Open, "")
    );
    assert!(rephrased[0].rephrase);
    assert_eq!(
        notes.read_page("plans/round-01.md").unwrap(),
        "---\ntype: grill-round\nstatus: awaiting-you\n---\n* [ ] **Q1 — A?**\n  * suggestion: yes\n  * answer:\n  * rephrase: please\n"
    );
    assert!(notes.rephrase_grill("plans/round-01.md", "Q9").is_err());
}

#[test]
fn the_boards_commands_move_tick_and_prioritise_cards_and_answer_grill_rounds() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::write(
        root.path().join("notes/b.md"),
        "# B\n* [ ] Ship [status: awaiting-you]\n",
    )
    .unwrap();
    std::fs::write(
        root.path().join("notes/plans/round-01.md"),
        "---\ntype: grill-round\n---\n# Round\n\n* [ ] **Q1 — A?**\n  * suggestion: yes\n* [ ] **Q2 — B?**\n  * suggestion: no\n",
    )
    .unwrap();
    let notes = notes(&config);
    let today: Date = "2026-12-24".parse().unwrap();
    let board = line_board(&notes, &BoardFilter::default(), today);
    let ship = board.awaiting.iter().find(|c| c.title == "Ship").unwrap();

    let moved = notes
        .set_card(
            &ship.id(),
            &CardEdit {
                status: Some(CardStatus::Blocked),
                priority: Some(1),
                ..Default::default()
            },
            today,
        )
        .unwrap();
    let ticked = notes
        .set_card(
            &moved.id(),
            &CardEdit {
                done: Some(true),
                ..Default::default()
            },
            today,
        )
        .unwrap();
    let questions = notes
        .answer_grill("plans/round-01.md", "Q2", Some("maybe"), today)
        .unwrap();
    let added = notes.add_card("Call the bank").unwrap();

    assert!(ticked.done);
    assert_eq!(
        notes.read_page("b.md").unwrap(),
        "# B\n* [x] Ship [status: blocked] [priority: 1] [done: 2026-12-24]\n"
    );
    assert_eq!(
        questions
            .iter()
            .map(|q| (q.id.as_str(), q.answer.as_str()))
            .collect::<Vec<_>>(),
        [("Q1", ""), ("Q2", "maybe")]
    );
    assert_eq!(
        notes.grill_questions("plans/round-01.md").unwrap(),
        questions
    );
    assert!(notes.grill_questions("b.md").is_err());
    assert_eq!(added, "inbox/cards.md");
    assert_eq!(
        notes.read_page("inbox/cards.md").unwrap(),
        "* [ ] Call the bank [status: awaiting-you]\n"
    );
    let plans = notes.plans_on_board(DoneWindow::ThisWeek, today).unwrap();
    assert!(plans.is_empty());
    let today_all = today_fn(&config, today);
    assert_eq!(today_all[0].space, "notes");
    let titles: Vec<&str> = today_all[0]
        .awaiting
        .iter()
        .map(|c| c.title.as_str())
        .collect();
    assert_eq!(titles, ["Call the bank"]);
    // The grill round shows once, as its Page card.
    let pages: Vec<&str> = today_all[0].pages.iter().map(|p| p.path.as_str()).collect();
    assert_eq!(pages, ["plans/round-01.md"]);
}

fn today_fn(config: &SpacesConfig, day: Date) -> Vec<SpaceToday> {
    today(config, day).unwrap()
}

#[test]
fn the_todo_commands_add_push_and_make_a_plan_and_list_every_spaces_todos() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let notes = notes(&config);
    let today: Date = "2026-12-24".parse().unwrap();

    notes.add_todo("Book dentist").unwrap();
    notes.add_todo("Draft slate modes").unwrap();
    let lists = todos(&config, today).unwrap();
    let dentist = lists[0].today[0].id();
    let draft = lists[0].today[1].id();
    let pushed = notes.push_todo(&dentist, today).unwrap();
    let made = notes.make_plan(&draft, today).unwrap();
    notes.add_todo("Gone soon").unwrap();
    let gone = todos(&config, today).unwrap()[0].today[0].clone();
    assert_eq!(gone.title, "Gone soon");
    let gone = gone.id();
    notes.delete_todo(&gone).unwrap();

    assert_eq!(lists.len(), 1);
    assert_eq!(
        pushed.due.map(|d| d.to_string()).as_deref(),
        Some("2026-12-25")
    );
    assert_eq!(made, "inbox/Draft slate modes.md");
    assert_eq!(
        notes.read_page("todo.md").unwrap(),
        "* [ ] Book dentist [due: 2026-12-25]\n* [x] [[inbox/Draft slate modes]] [done: 2026-12-24]\n"
    );
    assert!(notes.read_page(&made).unwrap().contains("type: plan"));
    let board = line_board(
        &notes,
        &serde_json::from_value(serde_json::json!({ "view": "personal" })).unwrap(),
        today,
    );
    assert_eq!(board.todo.len(), 1);
}

#[test]
fn the_board_command_shows_page_cards_and_set_page_and_add_page_card_write_frontmatter() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::create_dir_all(root.path().join("notes/plans/v1/tickets")).unwrap();
    std::fs::write(
        root.path().join("notes/plans/v1/tickets/TICK-001.md"),
        "---\ntype: ticket\nstate: todo\n---\n# TICK-001\n\n* [ ] Step [status: awaiting-you]\n",
    )
    .unwrap();
    let notes = notes(&config);
    let today: Date = "2026-12-24".parse().unwrap();

    let board = notes.board(&BoardFilter::default(), today).unwrap();
    let paths: Vec<&str> = board.todo.iter().map(|c| c.path()).collect();
    assert_eq!(paths, ["plans/v1/tickets/TICK-001.md"]);
    assert!(
        board.awaiting.is_empty(),
        "line Cards aren't on the agent Board"
    );

    let moved = notes
        .set_page(
            "plans/v1/tickets/TICK-001.md",
            &serde_json::from_value(serde_json::json!({ "column": "in-progress" })).unwrap(),
            today,
        )
        .unwrap();
    assert_eq!(moved.title, "TICK-001");
    assert!(
        notes
            .read_page("plans/v1/tickets/TICK-001.md")
            .unwrap()
            .contains("status: doing\n")
    );
    let added = notes.add_page_card("Review it", today).unwrap();
    assert_eq!(added, "inbox/Review it.md");
    let board = notes.board(&BoardFilter::default(), today).unwrap();
    assert_eq!(board.awaiting[0].path(), "inbox/Review it.md");
}

#[test]
fn approve_spec_sets_ready_and_refuses_another_page() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::create_dir_all(root.path().join("notes/spec")).unwrap();
    std::fs::write(
        root.path().join("notes/spec/SPEC-001.md"),
        "---\ntype: spec\nstate: draft\n---\n# S\n",
    )
    .unwrap();
    let notes = notes(&config);

    let card = notes
        .approve_spec("spec/SPEC-001.md", "2026-12-24".parse().unwrap())
        .unwrap();

    assert_eq!(card.stage.as_deref(), Some("ready"));
    assert_eq!(card.status.as_deref(), Some("todo"));
    assert!(
        notes
            .approve_spec("inbox/missing.md", "2026-12-24".parse().unwrap())
            .is_err()
    );
}

#[test]
fn the_header_pills_set_type_and_stage_through_the_window_and_say_why_not() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::create_dir_all(root.path().join("notes/plans/v1")).unwrap();
    std::fs::write(
        root.path().join("notes/plans/v1/plan.md"),
        "---\ntype: plan\nstage: draft\n---\n# V1\n",
    )
    .unwrap();
    let notes = notes(&config);

    notes.set_page_stage("plans/v1/plan.md", "grilled").unwrap();
    notes.set_page_type("plans/v1/plan.md", "spec").unwrap();

    assert_eq!(
        std::fs::read_to_string(root.path().join("notes/plans/v1/plan.md")).unwrap(),
        "---\ntype: spec\nstage: grilled\n---\n# V1\n"
    );
    let err = notes
        .set_page_stage("plans/v1/plan.md", "specced")
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "`specced` isn't a spec's stage: a spec's are draft, ready"
    );
}

#[test]
fn the_plan_sidebars_commands_add_a_ticket_and_a_grill_round_and_cycle_a_state() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::create_dir_all(root.path().join("notes/plans/v1")).unwrap();
    std::fs::write(root.path().join("notes/plans/v1/plan.md"), "# V1\n").unwrap();
    let notes = notes(&config);
    let today: Date = "2026-12-24".parse().unwrap();

    let ticket = notes.add_ticket("plans/v1", "Board keys", today).unwrap();
    let round = notes.add_grill_round("plans/v1", today).unwrap();
    let state = notes.cycle_state(&ticket, today).unwrap();
    let refused = notes.cycle_state(&round, today).unwrap_err();

    assert_eq!(ticket, "plans/v1/tickets/TICK-001-board-keys.md");
    assert_eq!(round, "plans/v1/grill/round-01.md");
    assert_eq!(state, "doing");
    assert!(refused.contains("no status to cycle"), "{refused}");
    let plans = notes.plans_on_board(DoneWindow::ThisWeek, today).unwrap();
    assert_eq!(plans[0].tickets[0].state.as_deref(), Some("doing"));
    assert_eq!(plans[0].rounds.len(), 1);
}

#[test]
fn filing_an_unfiled_plan_moves_it_into_the_project_and_lists_the_project() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::create_dir_all(root.path().join("notes/inbox")).unwrap();
    std::fs::write(
        root.path().join("notes/inbox/2026-12-24-csv.md"),
        "---\ntype: plan\n---\n# CSV\n",
    )
    .unwrap();
    let notes = notes(&config);
    let today: Date = "2026-12-24".parse().unwrap();

    assert_eq!(notes.unfiled().unwrap()[0].path, "inbox/2026-12-24-csv.md");
    let plan = notes
        .file_plan("inbox/2026-12-24-csv.md", "budget", today)
        .unwrap();

    assert_eq!(plan, "projects/budget/plans/2026-12-24-csv/plan.md");
    assert!(notes.unfiled().unwrap().is_empty());
    assert_eq!(notes.projects().unwrap()[0].name, "budget");
    assert_eq!(notes.projects().unwrap()[0].plans, 1);
}

#[test]
fn a_board_filter_and_card_change_read_from_the_uis_json() {
    let filter: BoardFilter =
        serde_json::from_value(serde_json::json!({ "project": "slate", "done": "last-week" }))
            .unwrap();
    let change: CardEdit =
        serde_json::from_value(serde_json::json!({ "priority": 2, "status": "in-progress" }))
            .unwrap();

    assert_eq!(filter.project.as_deref(), Some("slate"));
    assert_eq!(filter.done, slate_core::board::DoneWindow::LastWeek);
    assert_eq!(change.priority, Some(2));
    assert_eq!(change.status, Some(CardStatus::InProgress));
}

/// The Board and the next step read agent activity from the presence
/// folder: a ticket an agent works on holds back its plan's others.
#[test]
fn agent_activity_guards_the_board_and_the_next_step() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let dir = root.path().join("notes/plans/v1");
    std::fs::create_dir_all(dir.join("tickets")).unwrap();
    std::fs::write(
        dir.join("plan.md"),
        "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# V1\n",
    )
    .unwrap();
    for n in [1, 2] {
        std::fs::write(
            dir.join(format!("tickets/TICK-00{n}.md")),
            format!("---\ntype: ticket\nid: TICK-00{n}\nstatus: todo\n---\n# TICK-00{n}: T\n"),
        )
        .unwrap();
    }
    let notes = notes(&config);
    let today: Date = "2026-12-24".parse().unwrap();
    let ticket2 = "plans/v1/tickets/TICK-002.md";
    assert_eq!(
        notes
            .next_step(ticket2, Some(AgentKind::Claude))
            .unwrap()
            .guard,
        None
    );

    slate_core::activity::record(
        &config.presence_dir(),
        &slate_core::activity::Activity {
            session: "s1".into(),
            agent: AgentKind::Claude,
            space: "notes".into(),
            page: "plans/v1/tickets/TICK-001.md".into(),
            state: slate_core::activity::ActivityState::Working,
            at: slate_core::presence::now_seconds(),
        },
    )
    .unwrap();

    let busy = slate_core::in_progress::Guard::Busy {
        id: "TICK-001".into(),
        on: None,
    };
    let board = notes.board(&BoardFilter::default(), today).unwrap();
    let plan = board
        .todo
        .iter()
        .chain(&board.in_progress)
        .find_map(|c| match c {
            slate_core::board::BoardCard::Page(p) if p.path == "plans/v1/plan.md" => Some(p),
            _ => None,
        })
        .expect("the plan's card");
    assert_eq!((plan.run, plan.guard.as_deref()), (None, Some(&busy)));
    let step = notes.next_step(ticket2, Some(AgentKind::Claude)).unwrap();
    assert_eq!(step.guard, Some(busy));
}
