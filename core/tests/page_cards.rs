//! Page cards ("Page cards" in `docs/space-format/cards.md`): the agent Board's
//! one card per Page, its columns from frontmatter, moving one (writing its
//! `status:` or `state:`), Done dates and adding one, through slate-core's
//! public API on temp dirs. The clock is the `today` argument.

mod support;

use std::time::{Duration, SystemTime};

use jiff::civil::Date;
use slate_core::board::{BoardCard, BoardFilter, BoardView, DoneWindow};
use slate_core::page_cards::{Column, PageCardError, PageEdit};
use slate_core::pages::Author;
use support::{TempSpace, block, example, page_of};

fn day(s: &str) -> Date {
    s.parse().unwrap()
}

/// 2026-01-16 is a Friday; its week starts Monday 2026-01-12.
const TODAY: &str = "2026-01-16";

/// Writes each `Page `<path>`:` block of example `id` into the Space.
fn put_pages(env: &TempSpace, id: &str) {
    for b in example(id) {
        if let Some(path) = b
            .label
            .strip_prefix("Page `")
            .and_then(|r| r.strip_suffix('`'))
        {
            env.put(path, &b.text);
        }
    }
}

fn touch(env: &TempSpace, path: &str, secs: u64) {
    let file = std::fs::File::options()
        .write(true)
        .open(env.dir().join(path))
        .unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

fn paths(cards: &[BoardCard]) -> Vec<&str> {
    cards.iter().map(BoardCard::path).collect()
}

#[test]
fn page_cards() {
    let env = TempSpace::new();
    put_pages(&env, "page-cards");
    let notes = env.spaces().get(None).unwrap().clone();

    let cards = notes.page_cards().unwrap();

    // Reads as: the example's five Page cards, in path order; scratch.md isn't one.
    let read: Vec<(&str, &str, Option<&str>, Column)> = cards
        .iter()
        .map(|c| {
            (
                c.path.as_str(),
                c.title.as_str(),
                c.kind.as_deref(),
                c.column,
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            ("notes/release.md", "Release notes", None, Column::Done),
            (
                "plans/auth/grill/round-01.md",
                "Grill — round 1",
                Some("grill"),
                Column::AwaitingYou
            ),
            ("plans/auth/plan.md", "Auth", Some("plan"), Column::Todo),
            (
                "plans/auth/spec/SPEC-001.md",
                "SPEC-001 — Auth",
                Some("spec"),
                Column::Blocked
            ),
            (
                "plans/auth/tickets/TICK-001-schema.md",
                "TICK-001: Schema",
                Some("ticket"),
                Column::Doing
            ),
        ]
    );
    let release = &cards[0];
    assert_eq!(release.done_date, Some(day("2026-01-15")));
    assert_eq!((release.progress.open, release.progress.total), (0, 0));
    let round = cards[1].round.expect("a round counts its questions");
    assert_eq!((round.open, round.total), (1, 2));
    let plan = &cards[2];
    assert_eq!(plan.priority, Some(2));
    assert_eq!((plan.progress.open, plan.progress.total), (2, 3));
    let ticket = &cards[4];
    assert_eq!((ticket.progress.open, ticket.progress.total), (1, 2));
    assert_eq!(ticket.agent, "claude");
}

#[test]
fn the_column_comes_from_status_then_state_then_to_do() {
    let env = TempSpace::new();
    let states = [
        ("draft", Column::AwaitingYou),
        ("review", Column::AwaitingYou),
        ("grilling", Column::Doing),
        ("grilled", Column::Todo),
        ("specced", Column::Todo),
        ("ready", Column::Todo),
        ("todo", Column::Todo),
        ("doing", Column::Doing),
        ("in-progress", Column::Doing),
        ("active", Column::Doing),
        ("blocked", Column::Blocked),
        ("paused", Column::Blocked),
        ("done", Column::Done),
        ("moved", Column::Done),
        ("someday", Column::Todo),
    ];
    for (state, _) in states {
        env.put(
            &format!("t/{state}.md"),
            &format!("---\ntype: ticket\nstate: {state}\n---\n"),
        );
    }
    env.put("s/none.md", "---\ntype: spec\n---\n# None\n");
    env.put("s/plan.md", "# A plan.md without a type\n");
    env.put(
        "s/status.md",
        "---\nstate: done\nstatus: awaiting-you\n---\n",
    );
    env.put("s/as-state.md", "---\nstatus: paused\n---\n");
    env.put("todo.md", "---\nstatus: todo\n---\n* [ ] Book dentist\n");
    let notes = env.spaces().get(None).unwrap().clone();

    let cards = notes.page_cards().unwrap();
    let column = |path: &str| {
        cards
            .iter()
            .find(|c| c.path == path)
            .unwrap_or_else(|| panic!("no Page card {path}"))
            .column
    };

    for (state, want) in states {
        assert_eq!(column(&format!("t/{state}.md")), want, "state: {state}");
    }
    assert_eq!(column("s/none.md"), Column::Todo);
    assert_eq!(column("s/plan.md"), Column::Todo);
    assert_eq!(column("s/status.md"), Column::AwaitingYou, "status wins");
    assert_eq!(column("s/as-state.md"), Column::Blocked);
    assert!(
        cards.iter().all(|c| c.path != "todo.md"),
        "todo.md is never a Page card"
    );
}

#[test]
fn a_grill_round_is_done_when_answered_with_its_done_date() {
    let env = TempSpace::new();
    env.put(
        "p/grill/round-02.md",
        &block("grill-round-answered", "After"),
    );
    let notes = env.spaces().get(None).unwrap().clone();

    let cards = notes.page_cards().unwrap();

    assert_eq!(cards[0].column, Column::Done);
    assert_eq!(cards[0].done_date, Some(day("2026-01-15")));
}

#[test]
fn the_agent_board_has_page_cards_in_columns_priorities_first_and_done_in_its_window() {
    let env = TempSpace::new();
    put_pages(&env, "page-cards");
    env.put(
        "notes/TICK-002-urgent.md",
        "---\ntype: ticket\nstate: todo\npriority: 1\n---\n# TICK-002\n",
    );
    env.put(
        "notes/old.md",
        "---\nstatus: done\ndone: 2026-01-05\n---\n# Old\n",
    );
    env.put("notes/undated.md", "---\nstatus: done\n---\n# Undated\n");
    let notes = env.spaces().get(None).unwrap().clone();

    let board = notes
        .page_board(&BoardFilter::default(), day(TODAY))
        .unwrap();

    assert_eq!(paths(&board.awaiting), ["plans/auth/grill/round-01.md"]);
    assert_eq!(
        paths(&board.todo),
        ["notes/TICK-002-urgent.md", "plans/auth/plan.md"]
    );
    assert_eq!(
        paths(&board.in_progress),
        ["plans/auth/tickets/TICK-001-schema.md"]
    );
    assert_eq!(paths(&board.blocked), ["plans/auth/spec/SPEC-001.md"]);
    assert_eq!(paths(&board.done), ["notes/release.md"]);
    assert_eq!(board.facets.kinds, ["grill", "plan", "spec", "ticket"]);

    let all = notes
        .page_board(
            &BoardFilter {
                done: DoneWindow::All,
                ..Default::default()
            },
            day(TODAY),
        )
        .unwrap();
    assert_eq!(
        paths(&all.done),
        ["notes/release.md", "notes/old.md", "notes/undated.md"]
    );
    let last = notes
        .page_board(
            &BoardFilter {
                done: DoneWindow::LastWeek,
                ..Default::default()
            },
            day(TODAY),
        )
        .unwrap();
    assert_eq!(paths(&last.done), ["notes/old.md"]);
}

#[test]
fn a_column_sorts_by_priority_then_since_and_each_card_knows_its_age() {
    let env = TempSpace::new();
    env.put(
        "notes/a.md",
        "---\nstatus: doing\nsince: 2026-01-10\n---\n# A\n",
    );
    env.put(
        "notes/b.md",
        "---\nstatus: doing\nsince: 2026-01-02\n---\n# B\n",
    );
    env.put(
        "notes/c.md",
        "---\nstatus: doing\npriority: 2\nsince: 2026-01-15\n---\n# C\n",
    );
    // No `since:`: it counts from its file's last change, noon on 2026-01-07
    // where the test runs (the Board reads the date in the local time zone).
    env.put("notes/d.md", "---\nstatus: doing\n---\n# D\n");
    let noon = jiff::civil::date(2026, 1, 7).at(12, 0, 0, 0);
    let at = jiff::tz::TimeZone::system().to_timestamp(noon).unwrap();
    touch(&env, "notes/d.md", at.as_second() as u64);
    // A `since:` after today (written by hand) is no age, not a negative one.
    env.put(
        "notes/e.md",
        "---\nstatus: doing\nsince: 2026-02-01\n---\n# E\n",
    );
    let notes = env.spaces().get(None).unwrap().clone();

    let board = notes
        .page_board(&BoardFilter::default(), day(TODAY))
        .unwrap();

    assert_eq!(
        paths(&board.in_progress),
        [
            "notes/c.md",
            "notes/b.md",
            "notes/d.md",
            "notes/a.md",
            "notes/e.md"
        ]
    );
    let ages: Vec<Option<i32>> = board
        .in_progress
        .iter()
        .map(|c| match c {
            BoardCard::Page(p) => p.age_days,
            BoardCard::Line(_) => None,
        })
        .collect();
    assert_eq!(ages, [Some(1), Some(14), Some(9), Some(6), Some(0)]);
    let json = serde_json::to_value(&board.in_progress[1]).unwrap();
    assert_eq!(json["page"]["since"], "2026-01-02");
    assert_eq!(json["page"]["age_days"], 14);
}

#[test]
fn an_active_ticket_sits_right_after_its_plan_card_and_names_its_plan() {
    let env = TempSpace::new();
    put_pages(&env, "board-order-ticket-after-plan");
    let notes = env.spaces().get(None).unwrap().clone();

    let board = notes
        .page_board(&BoardFilter::default(), day(TODAY))
        .unwrap();

    // By priority then age alone, TICK-001 (oldest) would come second.
    assert_eq!(
        paths(&board.in_progress),
        [
            "notes/x.md",
            "notes/y.md",
            "plans/p/plan.md",
            "plans/p/tickets/TICK-001-a.md"
        ]
    );
    let json = serde_json::to_value(&board.in_progress[3]).unwrap();
    assert_eq!(json["page"]["plan_title"], "Auth");
}

#[test]
fn an_untyped_page_in_tickets_is_a_ticket_only_under_a_plan() {
    let env = TempSpace::new();
    env.put("plans/p/plan.md", "---\ntype: plan\n---\n# P\n");
    env.put("plans/p/tickets/TICK-001-a.md", "# TICK-001: A\n");
    // No plan above it: a support desk's tickets, say. Not a card.
    env.put("support/tickets/printer.md", "# Printer jam\n");
    let notes = env.spaces().get(None).unwrap().clone();

    let cards: Vec<String> = notes
        .linked_page_cards()
        .unwrap()
        .into_iter()
        .map(|c| c.path)
        .collect();

    assert_eq!(cards, ["plans/p/plan.md", "plans/p/tickets/TICK-001-a.md"]);
}

#[test]
fn the_agent_board_filters_by_kind_and_recent_is_open_page_cards_newest_first() {
    let env = TempSpace::new();
    put_pages(&env, "page-cards");
    touch(&env, "plans/auth/plan.md", 3_000);
    touch(&env, "plans/auth/spec/SPEC-001.md", 2_000);
    touch(&env, "plans/auth/grill/round-01.md", 1_000);
    touch(&env, "plans/auth/tickets/TICK-001-schema.md", 500);
    touch(&env, "notes/release.md", 4_000);
    let notes = env.spaces().get(None).unwrap().clone();

    let board = notes
        .page_board(&BoardFilter::default(), day(TODAY))
        .unwrap();
    assert_eq!(
        paths(&board.recent),
        [
            "plans/auth/plan.md",
            "plans/auth/spec/SPEC-001.md",
            "plans/auth/grill/round-01.md",
            "plans/auth/tickets/TICK-001-schema.md",
        ]
    );
    assert_eq!(board.modified.get("plans/auth/plan.md"), Some(&3_000));

    let tickets = notes
        .page_board(
            &BoardFilter {
                kind: Some("ticket".into()),
                ..Default::default()
            },
            day(TODAY),
        )
        .unwrap();
    assert!(tickets.todo.is_empty() && tickets.blocked.is_empty());
    assert_eq!(
        paths(&tickets.in_progress),
        ["plans/auth/tickets/TICK-001-schema.md"]
    );
}

#[test]
fn the_personal_view_keeps_todos_one_card_per_line_and_all_has_both() {
    let env = TempSpace::new();
    put_pages(&env, "page-cards");
    env.put(
        "todo.md",
        "# Todo\n\n* [ ] Book dentist\n* [ ] Paint the shed [status: in-progress]\n",
    );
    let notes = env.spaces().get(None).unwrap().clone();

    let personal = notes
        .page_board(
            &BoardFilter {
                view: BoardView::Personal,
                ..Default::default()
            },
            day(TODAY),
        )
        .unwrap();
    let titles = |cards: &[BoardCard]| -> Vec<String> {
        cards
            .iter()
            .map(|c| match c {
                BoardCard::Line(c) => c.title.clone(),
                BoardCard::Page(p) => p.title.clone(),
            })
            .collect()
    };
    assert_eq!(titles(&personal.todo), ["Book dentist"]);
    assert_eq!(titles(&personal.in_progress), ["Paint the shed"]);
    assert!(personal.awaiting.is_empty());
    assert!(matches!(personal.todo[0], BoardCard::Line(_)));

    let all = notes
        .page_board(
            &BoardFilter {
                view: BoardView::All,
                ..Default::default()
            },
            day(TODAY),
        )
        .unwrap();
    assert_eq!(titles(&all.todo), ["Auth", "Book dentist"]);
    assert_eq!(
        titles(&all.in_progress),
        ["TICK-001: Schema", "Paint the shed"]
    );
    assert_eq!(titles(&all.awaiting), ["Grill: Auth #1"]);
}

#[test]
fn a_page_card_serialises_like_a_card_with_its_page_fields() {
    let env = TempSpace::new();
    put_pages(&env, "page-cards");
    let notes = env.spaces().get(None).unwrap().clone();
    let board = notes
        .page_board(&BoardFilter::default(), day(TODAY))
        .unwrap();

    let json = serde_json::to_value(&board.todo[0]).unwrap();

    assert_eq!(json["id"], "plans/auth/plan.md");
    assert_eq!(json["path"], "plans/auth/plan.md");
    assert_eq!(json["line"], 1);
    assert_eq!(json["status"], "todo");
    assert_eq!(json["done"], false);
    assert_eq!(json["personal"], false);
    assert_eq!(json["priority"], 2);
    assert_eq!(json["page"]["column"], "todo");
    assert_eq!(json["page"]["status"], "todo");
    assert_eq!(json["page"]["stage"], "grilled");
    assert_eq!(json["page"]["progress"]["open"], 2);
    assert_eq!(json["page"]["progress"]["total"], 3);
    let done = serde_json::to_value(&board.done[0]).unwrap();
    assert_eq!(done["done"], true);
    assert_eq!(done["done_date"], "2026-01-15");
}

/// Moves the `Before:` Page of example `id` to `column` and checks `After:`.
fn move_example(id: &str, column: Column) {
    let env = TempSpace::new();
    let path = page_of(id);
    env.put(&path, &block(id, "Before"));
    let notes = env.spaces().get(None).unwrap().clone();

    let edited = notes
        .set_page(
            &path,
            &PageEdit {
                column: Some(column),
                ..Default::default()
            },
            Author::User,
            day(TODAY),
        )
        .unwrap();

    assert_eq!(env.contents(&path), block(id, "After"), "example {id}");
    assert_eq!(edited.card.column, column);
    assert_eq!(edited.written.path(), path);
}

#[test]
fn page_card_move_state() {
    move_example("page-card-move-state", Column::Blocked);
}

#[test]
fn page_card_move_done() {
    move_example("page-card-move-done", Column::Done);
}

#[test]
fn page_card_move_no_state_word() {
    move_example("page-card-move-no-state-word", Column::Blocked);
}

#[test]
fn page_card_move_out_of_done() {
    move_example("page-card-move-out-of-done", Column::Todo);
}

#[test]
fn page_card_move_since() {
    move_example("page-card-move-since", Column::Doing);
}

#[test]
fn page_card_move_blocked_reason() {
    let id = "page-card-move-blocked-reason";
    let env = TempSpace::new();
    let path = page_of(id);
    env.put(&path, &block(id, "Before"));
    let notes = env.spaces().get(None).unwrap().clone();

    let edited = notes
        .set_page(
            &path,
            &PageEdit {
                column: Some(Column::Blocked),
                reason: Some("waiting on the API key".into()),
                ..Default::default()
            },
            Author::User,
            day(TODAY),
        )
        .unwrap();

    assert_eq!(env.contents(&path), block(id, "After"));
    assert_eq!(
        edited.card.blocked_reason.as_deref(),
        Some("waiting on the API key")
    );
}

#[test]
fn page_card_move_out_of_blocked() {
    move_example("page-card-move-out-of-blocked", Column::Doing);
}

#[test]
fn moving_to_blocked_again_without_a_reason_keeps_the_one_there() {
    let env = TempSpace::new();
    let page = "---\nstatus: blocked\nblocked_reason: old\n---\n# Idea\n";
    env.put("notes/idea.md", page);
    let notes = env.spaces().get(None).unwrap().clone();

    for reason in [None, Some("   ")] {
        notes
            .set_page(
                "notes/idea.md",
                &PageEdit {
                    column: Some(Column::Blocked),
                    reason: reason.map(String::from),
                    ..Default::default()
                },
                Author::User,
                day(TODAY),
            )
            .unwrap();
        assert_eq!(env.contents("notes/idea.md"), page, "{reason:?}");
    }
}

#[test]
fn a_reason_with_any_other_column_is_ignored_and_a_reason_alone_changes_nothing() {
    let env = TempSpace::new();
    env.put("notes/idea.md", "---\nstatus: todo\n---\n# Idea\n");
    let notes = env.spaces().get(None).unwrap().clone();
    let set = |edit: PageEdit| notes.set_page("notes/idea.md", &edit, Author::User, day(TODAY));

    set(PageEdit {
        column: Some(Column::Doing),
        reason: Some("ignored\neven on two lines".into()),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(
        env.contents("notes/idea.md"),
        "---\nstatus: doing\nsince: 2026-01-16\n---\n# Idea\n"
    );
    let err = set(PageEdit {
        reason: Some("why".into()),
        ..Default::default()
    })
    .unwrap_err();
    assert!(matches!(err, PageCardError::NothingToChange), "{err}");
}

#[test]
fn a_blocked_reason_is_one_line_and_trimmed() {
    let env = TempSpace::new();
    env.put("notes/idea.md", "---\nstatus: doing\n---\n# Idea\n");
    let notes = env.spaces().get(None).unwrap().clone();
    let block = |reason: &str| {
        notes.set_page(
            "notes/idea.md",
            &PageEdit {
                column: Some(Column::Blocked),
                reason: Some(reason.into()),
                ..Default::default()
            },
            Author::User,
            day(TODAY),
        )
    };

    let err = block("two\nlines").unwrap_err();
    assert!(matches!(err, PageCardError::BadReason { .. }), "{err}");
    let edited = block("  needs a design  ").unwrap();
    assert_eq!(
        edited.card.blocked_reason.as_deref(),
        Some("needs a design")
    );
    assert!(
        env.contents("notes/idea.md")
            .contains("\nblocked_reason: needs a design\n")
    );
}

#[test]
fn a_blank_blocked_reason_is_no_reason() {
    let card = slate_core::page_cards::PageCard::read(
        "notes",
        "notes/idea.md",
        "---\nstatus: blocked\nblocked_reason: \n---\n# Idea\n",
    )
    .unwrap();
    assert_eq!(card.blocked_reason, None);
}

#[test]
fn since_stays_when_the_column_does_not_change() {
    let env = TempSpace::new();
    let page = "---\nstatus: doing\nsince: 2026-01-02\n---\n# Idea\n";
    env.put("notes/idea.md", page);
    let notes = env.spaces().get(None).unwrap().clone();
    let set = |edit: PageEdit| {
        notes
            .set_page("notes/idea.md", &edit, Author::User, day(TODAY))
            .unwrap()
    };

    set(PageEdit {
        column: Some(Column::Doing),
        ..Default::default()
    });
    assert_eq!(env.contents("notes/idea.md"), page);
    set(PageEdit {
        priority: Some(2),
        ..Default::default()
    });
    assert_eq!(
        env.contents("notes/idea.md"),
        "---\nstatus: doing\nsince: 2026-01-02\npriority: 2\n---\n# Idea\n"
    );
}

#[test]
fn moving_writes_the_column_word_for_every_type_and_never_state() {
    for ty in ["plan", "spec", "ticket", "review"] {
        for column in Column::ALL {
            let env = TempSpace::new();
            env.put(
                "p.md",
                &format!("---\ntype: {ty}\nstate: draft\nid: X\n---\n"),
            );
            let notes = env.spaces().get(None).unwrap().clone();
            notes
                .set_page(
                    "p.md",
                    &PageEdit {
                        column: Some(column),
                        ..Default::default()
                    },
                    Author::User,
                    day(TODAY),
                )
                .unwrap();
            let text = env.contents("p.md");
            let word = column.as_str();
            let head = match ty {
                // Not a Page card by its type: its old word only moves to
                // `stage:`, and `status:` is added.
                "review" => format!("---\ntype: {ty}\nstage: draft\nid: X\nstatus: {word}\n"),
                _ => format!("---\ntype: {ty}\nstatus: {word}\nstage: draft\nid: X\n"),
            };
            assert!(text.starts_with(&head), "{ty} to {column:?}: {text}");
            assert!(!text.contains("state:"), "{ty} to {column:?}: {text}");
        }
    }
}

#[test]
fn a_page_with_neither_gets_status_and_priority_and_ticking_are_frontmatter_too() {
    let env = TempSpace::new();
    env.put("notes/idea.md", "---\nstatus: blocked\n---\n# Idea\n");
    env.put("plans/x/plan.md", "# X\n");
    let notes = env.spaces().get(None).unwrap().clone();
    let set = |path: &str, edit: PageEdit| {
        notes
            .set_page(path, &edit, Author::User, day(TODAY))
            .unwrap()
    };

    set(
        "plans/x/plan.md",
        PageEdit {
            column: Some(Column::Doing),
            ..Default::default()
        },
    );
    assert_eq!(
        env.contents("plans/x/plan.md"),
        "---\nstatus: doing\nsince: 2026-01-16\n---\n# X\n"
    );

    set(
        "notes/idea.md",
        PageEdit {
            priority: Some(1),
            ..Default::default()
        },
    );
    let ticked = set(
        "notes/idea.md",
        PageEdit {
            done: Some(true),
            ..Default::default()
        },
    );
    assert_eq!(ticked.card.column, Column::Done);
    assert_eq!(
        env.contents("notes/idea.md"),
        "---\nstatus: done\npriority: 1\ndone: 2026-01-16\nsince: 2026-01-16\n---\n# Idea\n"
    );
    let unticked = set(
        "notes/idea.md",
        PageEdit {
            done: Some(false),
            ..Default::default()
        },
    );
    assert_eq!(unticked.card.column, Column::Todo);
    assert_eq!(
        env.contents("notes/idea.md"),
        "---\nstatus: todo\npriority: 1\nsince: 2026-01-16\n---\n# Idea\n"
    );
}

#[test]
fn a_grill_round_is_not_moved_by_hand_and_bad_edits_are_refused() {
    let env = TempSpace::new();
    let round = "plans/auth/grill/round-01.md";
    env.put(round, &block("grill-round", "Input"));
    env.put("notes/idea.md", "---\nstatus: todo\n---\n");
    let notes = env.spaces().get(None).unwrap().clone();
    let set = |path: &str, edit: PageEdit| notes.set_page(path, &edit, Author::User, day(TODAY));

    let err = set(
        round,
        PageEdit {
            column: Some(Column::Done),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(matches!(err, PageCardError::GrillRound { .. }));
    assert!(err.to_string().contains("answered"), "{err}");
    let err = set(
        round,
        PageEdit {
            done: Some(true),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(matches!(err, PageCardError::GrillRound { .. }));
    assert_eq!(env.contents(round), block("grill-round", "Input"));

    let err = set(
        "notes/idea.md",
        PageEdit {
            priority: Some(4),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(matches!(err, PageCardError::BadPriority { value: 4 }));
    let err = set("notes/idea.md", PageEdit::default()).unwrap_err();
    assert!(matches!(err, PageCardError::NothingToChange));
    assert!(matches!(
        set(
            "notes/missing.md",
            PageEdit {
                column: Some(Column::Todo),
                ..Default::default()
            }
        ),
        Err(PageCardError::Page(_))
    ));
}

#[test]
fn board_add_page_card() {
    let env = TempSpace::new();
    let notes = env.spaces().get(None).unwrap().clone();

    let written = notes
        .add_page_card("Review TICK-008", Author::User, day(TODAY))
        .unwrap();

    let path = page_of("board-add-page-card");
    assert_eq!(written.path(), path);
    assert_eq!(env.contents(&path), block("board-add-page-card", "After"));
    let again = notes.add_page_card("Review TICK-008", Author::User, day(TODAY));
    assert!(again.is_err(), "an existing Page is never replaced");
    assert!(notes.add_page_card("  ", Author::User, day(TODAY)).is_err());
}
