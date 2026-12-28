//! The Board (one Space's Cards in columns, filtered), the plans tree,
//! Today across every Space, recent Pages and adding a Card, through
//! slate-core's public API on temp dirs. The clock is the `today` argument;
//! modification times are set on the files.

mod support;

use std::time::{Duration, SystemTime};

use jiff::civil::Date;
use slate_core::board::{BoardFilter, BoardView, DoneWindow};
use slate_core::cards::Card;
use slate_core::page_cards::Column;
use slate_core::pages::Author;
use support::{TempSpace, block};

fn day(s: &str) -> Date {
    s.parse().unwrap()
}

/// 2026-01-16 is a Friday; its week starts Monday 2026-01-12.
const TODAY: &str = "2026-01-16";

fn titles(cards: &[Card]) -> Vec<&str> {
    cards.iter().map(|c| c.title.as_str()).collect()
}

/// Sets a file's modification time to `secs` seconds after the epoch.
fn touch(env: &TempSpace, space: &str, path: &str, secs: u64) {
    let file = std::fs::File::options()
        .write(true)
        .open(env.dir_of(space).join(path))
        .unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

/// A plan (the priority example), a ticket in project `slate` for agent
/// `scott`, a blocked Card, a grill round and the Done-dates example.
fn fixture(env: &TempSpace) {
    env.put(
        "projects/aeris/plans/p/plan.md",
        &format!("---\ntype: plan\n---\n{}", block("card-priority", "Input")),
    );
    env.put(
        "Inbox/TICK-001.md",
        "---\ntype: ticket\nproject: slate\n---\n* [ ] Build TICK-001 [status: in-progress] [agent: scott]\n",
    );
    env.put(
        "projects/aeris/notes/today.md",
        &block("card-indented-and-in-code", "Input"),
    );
    env.put(
        "projects/aeris/plans/p/grill/round-01.md",
        &block("grill-round", "Input"),
    );
    env.put("done.md", &block("done-undated", "Input"));
    env.put(
        "more-done.md",
        "* [x] Done Wednesday [status: blocked] [done: 2026-01-14]\n* [x] Done Monday [status: in-progress] [done: 2026-01-12]\n",
    );
}

#[test]
fn the_board_puts_open_cards_in_status_columns_awaiting_you_in_priority_order() {
    let env = TempSpace::new();
    fixture(&env);
    let notes = env.spaces().get(None).unwrap().clone();

    let board = notes.board(&BoardFilter::default(), day(TODAY)).unwrap();

    assert_eq!(
        titles(&board.awaiting),
        [
            "Fix the login loop",
            "Rename the env vars",
            "round 1: 1 of 3 open",
            "Write the changelog",
            "Tidy the README",
        ]
    );
    assert_eq!(titles(&board.in_progress), ["Build TICK-001"]);
    assert_eq!(titles(&board.blocked), ["Renew the cert"]);
    assert!(board.awaiting[2].round.is_some(), "the round is one Card");
}

#[test]
fn done_is_this_week_by_default_newest_first() {
    let env = TempSpace::new();
    fixture(&env);
    let notes = env.spaces().get(None).unwrap().clone();

    let board = notes.board(&BoardFilter::default(), day(TODAY)).unwrap();

    assert_eq!(
        titles(&board.done),
        ["Done Wednesday", "Done this week", "Done Monday"]
    );
}

#[test]
fn done_last_week_and_all_follow_the_format_doc_with_undated_cards_only_under_all() {
    let env = TempSpace::new();
    env.put("done.md", &block("done-undated", "Input"));
    let notes = env.spaces().get(None).unwrap().clone();
    let done = |window| {
        let filter = BoardFilter {
            done: window,
            ..Default::default()
        };
        notes
            .board(&filter, day(TODAY))
            .unwrap()
            .done
            .into_iter()
            .map(|c| c.title)
            .collect::<Vec<_>>()
    };

    assert_eq!(done(DoneWindow::ThisWeek), ["Done this week"]);
    assert_eq!(done(DoneWindow::LastWeek), ["Done last week"]);
    // Newest first; the undated Card last.
    assert_eq!(
        done(DoneWindow::All),
        ["Done this week", "Done last week", "Old card"]
    );
}

#[test]
fn filters_by_project_agent_and_kind_apply_to_every_column() {
    let env = TempSpace::new();
    fixture(&env);
    let notes = env.spaces().get(None).unwrap().clone();
    let board = |filter: BoardFilter| notes.board(&filter, day(TODAY)).unwrap();

    let slate = board(BoardFilter {
        project: Some("slate".into()),
        ..Default::default()
    });
    assert!(slate.awaiting.is_empty() && slate.blocked.is_empty() && slate.done.is_empty());
    assert_eq!(titles(&slate.in_progress), ["Build TICK-001"]);

    let scott = board(BoardFilter {
        agent: Some("scott".into()),
        ..Default::default()
    });
    assert_eq!(titles(&scott.in_progress), ["Build TICK-001"]);
    assert!(scott.awaiting.is_empty());

    let grill = board(BoardFilter {
        kind: Some("grill".into()),
        ..Default::default()
    });
    assert_eq!(titles(&grill.awaiting), ["round 1: 1 of 3 open"]);
    assert!(grill.in_progress.is_empty());
}

#[test]
fn the_board_lists_the_projects_agents_and_kinds_to_filter_by_whatever_the_filter() {
    let env = TempSpace::new();
    fixture(&env);
    let notes = env.spaces().get(None).unwrap().clone();
    let filter = BoardFilter {
        project: Some("slate".into()),
        ..Default::default()
    };

    let board = notes.board(&filter, day(TODAY)).unwrap();

    assert_eq!(board.facets.projects, ["aeris", "slate"]);
    assert_eq!(board.facets.agents, ["claude", "scott"]);
    assert_eq!(board.facets.kinds, ["grill", "plan", "ticket"]);
}

#[test]
fn recently_modified_lists_open_cards_from_the_newest_pages_first() {
    let env = TempSpace::new();
    fixture(&env);
    touch(&env, "notes", "projects/aeris/plans/p/plan.md", 1_000);
    touch(&env, "notes", "Inbox/TICK-001.md", 3_000);
    touch(&env, "notes", "projects/aeris/notes/today.md", 2_000);
    touch(
        &env,
        "notes",
        "projects/aeris/plans/p/grill/round-01.md",
        500,
    );
    touch(&env, "notes", "done.md", 4_000);
    touch(&env, "notes", "more-done.md", 5_000);
    let notes = env.spaces().get(None).unwrap().clone();

    let board = notes.board(&BoardFilter::default(), day(TODAY)).unwrap();

    // Done Cards are left out; a Page's Cards keep their order.
    assert_eq!(
        titles(&board.recent),
        [
            "Build TICK-001",
            "Renew the cert",
            "Fix the login loop",
            "Rename the env vars",
            "Write the changelog",
            "Tidy the README",
            "round 1: 1 of 3 open",
        ]
    );
}

#[test]
fn the_board_gives_each_cards_page_its_modification_time_for_the_cards_age() {
    let env = TempSpace::new();
    fixture(&env);
    touch(&env, "notes", "Inbox/TICK-001.md", 3_000);
    touch(&env, "notes", "done.md", 4_000);
    let notes = env.spaces().get(None).unwrap().clone();

    let board = notes.board(&BoardFilter::default(), day(TODAY)).unwrap();

    assert_eq!(board.modified.get("Inbox/TICK-001.md"), Some(&3_000));
    assert_eq!(board.modified.get("done.md"), Some(&4_000));
    let json = serde_json::to_value(&board).unwrap();
    assert_eq!(json["modified"]["Inbox/TICK-001.md"], 3_000);
}

#[test]
fn a_card_serialises_with_its_id_and_done_date_for_the_app() {
    let env = TempSpace::new();
    env.put("done.md", &block("done-undated", "Input"));
    let notes = env.spaces().get(None).unwrap().clone();
    let board = notes.board(&BoardFilter::default(), day(TODAY)).unwrap();

    let json = serde_json::to_value(&board.done[0]).unwrap();

    assert_eq!(json["id"], board.done[0].id());
    assert_eq!(json["title"], "Done this week");
    assert_eq!(json["done_date"], "2026-01-12");
    assert_eq!(json["line"], 2);
    assert_eq!(json["round"], serde_json::Value::Null);
}

// --- Views: Agent, Personal, All -------------------------------------------

/// The Board fixture plus a todo list and a `status: todo` Card elsewhere.
fn todo_fixture(env: &TempSpace) {
    fixture(env);
    env.put(
        "todo.md",
        "# Todo\n\n* [ ] Book dentist\n* [ ] Paint the shed [status: in-progress]\n\
         * [ ] Wait on the plumber [status: blocked]\n* [x] Buy milk [done: 2026-01-15]\n",
    );
    env.put(
        "Inbox/ask.md",
        "* [ ] Ask Sam [status: todo] [priority: 1]\n",
    );
}

fn board_in(env: &TempSpace, view: BoardView) -> slate_core::board::Board {
    let filter = BoardFilter {
        view,
        ..Default::default()
    };
    env.spaces()
        .get(None)
        .unwrap()
        .board(&filter, day(TODAY))
        .unwrap()
}

#[test]
fn the_agent_view_is_the_default_and_leaves_out_personal_cards() {
    let env = TempSpace::new();
    todo_fixture(&env);

    let board = board_in(&env, BoardView::default());

    assert_eq!(BoardView::default(), BoardView::Agent);
    assert!(board.todo.is_empty());
    assert_eq!(titles(&board.in_progress), ["Build TICK-001"]);
    assert_eq!(titles(&board.blocked), ["Renew the cert"]);
    assert!(!titles(&board.done).contains(&"Buy milk"));
    assert!(board.recent.iter().all(|c| !c.personal()));
}

#[test]
fn the_personal_view_has_to_do_doing_and_done_from_personal_cards_only() {
    let env = TempSpace::new();
    todo_fixture(&env);

    let board = board_in(&env, BoardView::Personal);

    assert_eq!(
        titles(&board.todo),
        ["Ask Sam", "Book dentist", "Wait on the plumber"],
        "every open todo not in progress, priorities first"
    );
    assert_eq!(titles(&board.in_progress), ["Paint the shed"]);
    assert!(board.awaiting.is_empty() && board.blocked.is_empty());
    assert_eq!(titles(&board.done), ["Buy milk"]);
    assert!(board.recent.iter().all(Card::personal));
}

#[test]
fn the_all_view_puts_every_card_in_its_status_column() {
    let env = TempSpace::new();
    todo_fixture(&env);

    let board = board_in(&env, BoardView::All);

    assert_eq!(titles(&board.todo), ["Ask Sam", "Book dentist"]);
    assert_eq!(
        titles(&board.in_progress),
        ["Build TICK-001", "Paint the shed"]
    );
    assert_eq!(
        titles(&board.blocked),
        ["Renew the cert", "Wait on the plumber"]
    );
    assert_eq!(board.awaiting.len(), 5);
    assert!(titles(&board.done).contains(&"Buy milk"));
}

// --- Plans -----------------------------------------------------------------

/// Two plans in different places, one holding a nested folder of tickets.
fn plans_fixture(env: &TempSpace) {
    env.put(
        "Projects/slate/plans/2026-12-24-v1/plan.md",
        "---\ntype: plan\nproject: slate\nstate: grilled\n---\n# Plan — slate v1\n",
    );
    env.put(
        "Projects/slate/plans/2026-12-24-v1/spec/SPEC-001-slate-v1.md",
        "---\ntype: spec\n---\n# SPEC-001 — slate v1\n",
    );
    env.put(
        "Projects/slate/plans/2026-12-24-v1/grill/round-02.md",
        "---\ntype: grill-round\nround: 2\nstatus: awaiting-you\n---\n# Grill — round 2\n\n* [x] **Q1 — A?**\n  * suggestion: a\n* [ ] **Q2 — B?**\n  * suggestion: b\n* [ ] **Q3 — C?**\n  * suggestion: c\n",
    );
    env.put(
        "Projects/slate/plans/2026-12-24-v1/grill/round-01.md",
        &block("grill-round-answered", "After"),
    );
    env.put(
        "Projects/slate/plans/2026-12-24-v1/tickets/TICK-002-pages.md",
        "---\ntype: ticket\nid: TICK-002\nstate: todo\n---\n# TICK-002: Pages\n",
    );
    env.put(
        "Projects/slate/plans/2026-12-24-v1/tickets/TICK-001-scaffold.md",
        "---\ntype: ticket\nstate: done\n---\n# TICK-001: Scaffold\n",
    );
    env.put(
        "Projects/slate/plans/2026-12-10-sw-plugin/plan.md",
        "---\ntype: plan\nstatus: done\ndone: 2026-12-12\n---\n",
    );
    env.put("notes/plan-ideas.md", "# Not a plan folder\n");
}

#[test]
fn plans_are_folders_holding_a_plan_md_anywhere_newest_first() {
    let env = TempSpace::new();
    plans_fixture(&env);
    let notes = env.spaces().get(None).unwrap().clone();

    let plans = notes.plans().unwrap();

    let folders: Vec<&str> = plans.iter().map(|p| p.folder.as_str()).collect();
    assert_eq!(
        folders,
        [
            "Projects/slate/plans/2026-12-24-v1",
            "Projects/slate/plans/2026-12-10-sw-plugin"
        ]
    );
    assert_eq!(plans[0].path, "Projects/slate/plans/2026-12-24-v1/plan.md");
    assert_eq!(plans[0].title, "Plan — slate v1");
    assert_eq!(plans[0].state.as_deref(), Some("grilled"));
    // No heading: the folder's name stands in.
    assert_eq!(plans[1].title, "2026-12-10-sw-plugin");
    assert_eq!(plans[1].state.as_deref(), Some("done"));
    // The column the tree shows and colours by, whatever the stage says.
    assert_eq!(
        (plans[0].column, plans[1].column),
        (Column::Todo, Column::Done)
    );
    // Its done date, for the sidebar's done window (none while open).
    assert_eq!(
        (plans[0].done_date, plans[1].done_date),
        (None, Some("2026-12-12".parse().unwrap()))
    );
}

#[test]
fn a_plan_is_on_the_board_while_open_or_done_inside_its_done_window() {
    use slate_core::board::DoneWindow;
    let env = TempSpace::new();
    plans_fixture(&env);
    env.put(
        "Projects/slate/plans/2026-12-27-search/plan.md",
        "---\ntype: plan\nstatus: done\ndone: 2026-12-27\n---\n# Search\n",
    );
    let notes = env.spaces().get(None).unwrap().clone();
    // A Tuesday: this week starts on Monday 2026-12-28.
    let today: jiff::civil::Date = "2026-12-29".parse().unwrap();
    let on = |window| -> Vec<(String, bool)> {
        notes
            .plans_on_board(window, today)
            .unwrap()
            .into_iter()
            .map(|p| (p.title, p.on_board))
            .collect()
    };

    assert_eq!(
        on(DoneWindow::ThisWeek),
        [
            ("Search".to_string(), false),
            ("Plan — slate v1".to_string(), true),
            ("2026-12-10-sw-plugin".to_string(), false),
        ]
    );
    assert_eq!(
        on(DoneWindow::LastWeek)
            .iter()
            .map(|(_, b)| *b)
            .collect::<Vec<_>>(),
        [true, true, false]
    );
    assert!(on(DoneWindow::All).iter().all(|(_, b)| *b));
}

#[test]
fn a_plan_has_its_spec_grill_rounds_with_open_counts_and_tickets_with_their_state() {
    let env = TempSpace::new();
    plans_fixture(&env);
    let notes = env.spaces().get(None).unwrap().clone();

    let plans = notes.plans().unwrap();
    let v1 = &plans[0];

    let specs: Vec<&str> = v1.specs.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(specs, ["SPEC-001 — slate v1"]);

    let rounds: Vec<(&str, usize, usize, &str)> = v1
        .rounds
        .iter()
        .map(|r| (r.title.as_str(), r.open, r.total, r.status.as_str()))
        .collect();
    assert_eq!(
        rounds,
        [
            ("Grill — round 1 (auth flow)", 0, 2, "answered"),
            ("Grill — round 2", 2, 3, "awaiting-you"),
        ]
    );

    let tickets: Vec<(&str, &str, Option<&str>)> = v1
        .tickets
        .iter()
        .map(|t| (t.id.as_str(), t.title.as_str(), t.state.as_deref()))
        .collect();
    assert_eq!(
        tickets,
        [
            ("TICK-001", "TICK-001: Scaffold", Some("done")),
            ("TICK-002", "TICK-002: Pages", Some("todo")),
        ]
    );
    let columns: Vec<Column> = v1.tickets.iter().map(|t| t.column).collect();
    assert_eq!(columns, [Column::Done, Column::Todo]);
    assert!(plans[1].rounds.is_empty() && plans[1].tickets.is_empty());
}

// --- Today -----------------------------------------------------------------

#[test]
fn today_lists_open_awaiting_in_progress_and_blocked_cards_of_every_space_grouped_by_space() {
    let env = TempSpace::with(&["notes", "work", "gone"]);
    std::fs::remove_dir(env.dir_of("gone")).unwrap();
    fixture(&env);
    env.put_in(
        "work",
        "inbox/todo.md",
        "* [ ] Work thing [status: blocked] [priority: 2]\n* [ ] Ship it [status: awaiting-you]\n* [x] Shipped [status: awaiting-you] [done: 2026-01-16]\n* [ ] Odd one [status: someday]\n",
    );

    let today = env.spaces().today(day(TODAY)).unwrap();

    let spaces: Vec<&str> = today.iter().map(|s| s.space.as_str()).collect();
    assert_eq!(spaces, ["notes", "work"], "missing folders are skipped");
    assert_eq!(titles(&today[0].awaiting)[0], "Fix the login loop");
    assert_eq!(titles(&today[0].in_progress), ["Build TICK-001"]);
    assert_eq!(titles(&today[0].blocked), ["Renew the cert"]);
    assert_eq!(titles(&today[1].awaiting), ["Ship it"]);
    assert_eq!(titles(&today[1].in_progress), Vec::<&str>::new());
    assert_eq!(titles(&today[1].blocked), ["Work thing"]);
    assert!(today[1].blocked.iter().all(|c| c.space == "work"));
}

#[test]
fn today_leaves_out_personal_todos_which_the_todo_lists_show() {
    let env = TempSpace::new();
    env.put(
        "todo.md",
        "* [ ] Book dentist\n* [ ] Mine [status: awaiting-you]\n",
    );
    env.put("plan.md", "* [ ] Agent thing [status: awaiting-you]\n");

    let today = env.spaces().today(day(TODAY)).unwrap();

    assert_eq!(titles(&today[0].awaiting), ["Agent thing"]);
}

#[test]
fn today_lists_the_page_cards_awaiting_you_with_their_kind_and_progress_and_a_rounds_card_once() {
    let env = TempSpace::new();
    env.put(
        "plans/a/plan.md",
        "---\ntype: plan\nstate: draft\n---\n# Plan A\n* [x] one\n* [ ] two\n",
    );
    env.put(
        "plans/b/plan.md",
        "---\ntype: plan\nstate: draft\npriority: 1\n---\n# Plan B\n",
    );
    env.put(
        "plans/a/tickets/TICK-001.md",
        "---\ntype: ticket\nstate: todo\n---\n# TICK-001\n",
    );
    env.put(
        "plans/a/tickets/TICK-002.md",
        "---\ntype: ticket\nstate: review\n---\n# TICK-002\n",
    );
    env.put("plans/a/grill/round-01.md", &block("grill-round", "Input"));
    env.put(
        "plans/c/plan.md",
        "---\ntype: plan\nstate: done\n---\n# Done plan\n",
    );

    let today = env.spaces().today(day(TODAY)).unwrap();

    let pages: Vec<(&str, Option<&str>, usize, usize)> = today[0]
        .pages
        .iter()
        .map(|p| {
            (
                p.title.as_str(),
                p.kind.as_deref(),
                p.progress.open,
                p.progress.total,
            )
        })
        .collect();
    assert_eq!(
        pages,
        [
            ("Plan B", Some("plan"), 0, 0),
            ("Grill: Plan A #1", Some("grill"), 1, 3),
            ("Plan A", Some("plan"), 1, 2),
            ("TICK-002", Some("ticket"), 0, 0),
        ]
    );
    assert!(
        today[0]
            .awaiting
            .iter()
            .all(|c| c.kind.as_deref() != Some("grill")),
        "the round shows once, as its Page card: {:?}",
        titles(&today[0].awaiting)
    );
}

// --- Recent Pages ----------------------------------------------------------

#[test]
fn recent_pages_are_the_most_recently_modified_first_up_to_a_limit() {
    let env = TempSpace::new();
    env.put("a.md", "# A\n");
    env.put("plans/b.md", "# B\n");
    env.put("c.md", "# C\n");
    env.put(".hidden/d.md", "# D\n");
    touch(&env, "notes", "a.md", 2_000);
    touch(&env, "notes", "plans/b.md", 3_000);
    touch(&env, "notes", "c.md", 1_000);
    let notes = env.spaces().get(None).unwrap().clone();

    let recent = notes.recent_pages(2).unwrap();

    let got: Vec<(&str, i64)> = recent
        .iter()
        .map(|p| (p.path.as_str(), p.modified))
        .collect();
    assert_eq!(got, [("plans/b.md", 3_000), ("a.md", 2_000)]);
}

// --- Adding a Card ---------------------------------------------------------

#[test]
fn adding_a_card_appends_it_to_the_page_awaiting_you_making_the_page_if_needed() {
    let env = TempSpace::new();
    env.put(
        "inbox/cards.md",
        "# Cards\n\n* [ ] First [status: blocked]\n",
    );
    let notes = env.spaces().get(None).unwrap().clone();

    notes
        .add_card("inbox/cards.md", "  Second one  ", Author::User)
        .unwrap();
    notes
        .add_card("inbox/new.md", "Third", Author::User)
        .unwrap();

    assert_eq!(
        env.contents("inbox/cards.md"),
        "# Cards\n\n* [ ] First [status: blocked]\n* [ ] Second one [status: awaiting-you]\n"
    );
    assert_eq!(
        env.contents("inbox/new.md"),
        "* [ ] Third [status: awaiting-you]\n"
    );
}

#[test]
fn a_card_title_must_be_one_non_empty_line() {
    let env = TempSpace::new();
    env.put("inbox/cards.md", "x");
    let notes = env.spaces().get(None).unwrap().clone();

    assert!(
        notes
            .add_card("inbox/cards.md", "  ", Author::User)
            .is_err()
    );
    assert!(
        notes
            .add_card("inbox/cards.md", "two\nlines", Author::User)
            .is_err()
    );
    assert_eq!(env.contents("inbox/cards.md"), "x");
}

#[test]
fn a_card_is_added_on_its_own_line_when_the_page_has_no_final_newline() {
    let env = TempSpace::new();
    env.put("inbox/cards.md", "# Cards");
    let notes = env.spaces().get(None).unwrap().clone();

    notes
        .add_card("inbox/cards.md", "New", Author::User)
        .unwrap();

    assert_eq!(
        env.contents("inbox/cards.md"),
        "# Cards\n* [ ] New [status: awaiting-you]\n"
    );
}

// --- The format doc's Plans examples ---------------------------------------

/// Writes each `Page `<path>`:` block of example `id` into the Space.
fn put_pages(env: &TempSpace, id: &str) {
    for b in support::example(id) {
        if let Some(path) = b
            .label
            .strip_prefix("Page `")
            .and_then(|r| r.strip_suffix('`'))
        {
            env.put(path, &b.text);
        }
    }
}

#[test]
fn plans_discovery() {
    let env = TempSpace::new();
    put_pages(&env, "plans-discovery");
    let notes = env.spaces().get(None).unwrap().clone();

    let plans = notes.plans().unwrap();

    // Reads as: the two plan folders, newest first.
    let folders: Vec<(&str, &str, Option<&str>)> = plans
        .iter()
        .map(|p| (p.folder.as_str(), p.title.as_str(), p.state.as_deref()))
        .collect();
    assert_eq!(
        folders,
        [
            (
                "Projects/slate/plans/2026-12-24-v1",
                "slate v1",
                Some("doing")
            ),
            (
                "Projects/slate/plans/2026-12-10-sw-plugin",
                "2026-12-10-sw-plugin",
                None
            ),
        ]
    );
    let v1 = &plans[0];
    let specs: Vec<&str> = v1.specs.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(specs, ["SPEC-001 — slate v1"]);
    let rounds: Vec<(&str, usize, usize)> = v1
        .rounds
        .iter()
        .map(|r| (r.path.as_str(), r.open, r.total))
        .collect();
    assert_eq!(
        rounds,
        [("Projects/slate/plans/2026-12-24-v1/grill/round-01.md", 1, 2)]
    );
    let tickets: Vec<(&str, &str, Option<&str>)> = v1
        .tickets
        .iter()
        .map(|t| (t.id.as_str(), t.title.as_str(), t.state.as_deref()))
        .collect();
    assert_eq!(
        tickets,
        [
            ("TICK-002", "TICK-002: Pages", Some("todo")),
            ("notes", "Ticket notes", None)
        ]
    );
}

#[test]
fn board_add_card() {
    let env = TempSpace::new();
    env.put("Inbox/cards.md", &block("board-add-card", "Before"));
    let notes = env.spaces().get(None).unwrap().clone();

    let written = notes
        .add_inbox_card("Review TICK-008", Author::User)
        .unwrap();

    assert_eq!(written.path(), support::page_of("board-add-card"));
    assert_eq!(
        env.contents("Inbox/cards.md"),
        block("board-add-card", "After")
    );
}

#[test]
fn board_add_card_new_page() {
    let env = TempSpace::new();
    let notes = env.spaces().get(None).unwrap().clone();

    let written = notes
        .add_inbox_card("Review TICK-008", Author::User)
        .unwrap();

    assert_eq!(written.path(), support::page_of("board-add-card-new-page"));
    assert_eq!(
        env.contents("inbox/cards.md"),
        block("board-add-card-new-page", "After")
    );
}

/// The Board rule in Today: its In progress and Blocked are the Board's
/// (Page cards from `board_cards`), then line Cards on other Pages.
#[test]
fn today_takes_in_progress_and_blocked_page_cards_from_the_board() {
    let env = TempSpace::new();
    env.put(
        "plans/a/plan.md",
        "---\ntype: plan\nstate: active\n---\n# Plan A\n* [ ] Step [status: in-progress]\n",
    );
    env.put(
        "plans/a/tickets/TICK-001.md",
        "---\ntype: ticket\nstate: blocked\n---\n# TICK-001\n",
    );
    env.put("inbox/cards.md", "* [ ] Loose [status: in-progress]\n");

    let today = env.spaces().today(day(TODAY)).unwrap();

    let paths = |cards: &[slate_core::page_cards::PageCard]| -> Vec<String> {
        cards.iter().map(|c| c.path.clone()).collect()
    };
    assert_eq!(paths(&today[0].pages_in_progress), ["plans/a/plan.md"]);
    assert_eq!(
        paths(&today[0].pages_blocked),
        ["plans/a/tickets/TICK-001.md"]
    );
    assert_eq!(
        titles(&today[0].in_progress),
        ["Loose"],
        "Step is on the plan's card"
    );
}
