//! The Board rule ("The Board rule" in `docs/space-format.md`): which Page
//! cards the agent Board shows, plans rolling up their tickets, the Done
//! window from `done:`, action labels, grill round titles and approving a
//! spec, through slate-core's public API on temp dirs with a fixed today.

mod support;

use jiff::civil::Date;
use slate_core::board::{BoardCard, BoardFilter, DoneWindow, PageBoard};
use slate_core::page_cards::{ActionKind, Column, PageCard, PageCardError};
use slate_core::pages::Author;
use support::{TempSpace, block, example, page_of};

fn day(s: &str) -> Date {
    s.parse().unwrap()
}

const TODAY: &str = "2026-01-16";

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

fn board(env: &TempSpace, filter: &BoardFilter) -> PageBoard {
    let notes = env.spaces().get(None).unwrap().clone();
    notes.page_board(filter, day(TODAY)).unwrap()
}

fn pages(cards: &[BoardCard]) -> Vec<&PageCard> {
    cards
        .iter()
        .map(|c| match c {
            BoardCard::Page(p) => p,
            BoardCard::Line(_) => panic!("a line Card in the Agent view"),
        })
        .collect()
}

fn paths(cards: &[BoardCard]) -> Vec<&str> {
    cards.iter().map(BoardCard::path).collect()
}

fn action(card: &PageCard) -> Option<&str> {
    card.action.as_ref().map(|a| a.label.as_str())
}

#[test]
fn board_rule() {
    let env = TempSpace::new();
    put_pages(&env, "board-rule");

    let b = board(&env, &BoardFilter::default());

    let awaiting = pages(&b.awaiting);
    let read: Vec<(&str, &str, Option<&str>)> = awaiting
        .iter()
        .map(|c| (c.path.as_str(), c.title.as_str(), action(c)))
        .collect();
    assert_eq!(
        read,
        [
            (
                "plans/auth/grill/round-02.md",
                "Grill: Auth #2",
                Some("Answer 2 questions")
            ),
            (
                "plans/auth/spec/SPEC-001.md",
                "SPEC-001 — Auth",
                Some("Approve spec")
            ),
            (
                "plans/auth/tickets/TICK-002-login.md",
                "TICK-002: Login",
                Some("Review TICK-002")
            ),
        ]
    );
    let kinds: Vec<ActionKind> = awaiting
        .iter()
        .map(|c| c.action.as_ref().unwrap().kind)
        .collect();
    assert_eq!(
        kinds,
        [ActionKind::Answer, ActionKind::Approve, ActionKind::Review]
    );
    assert_eq!(paths(&b.todo), ["inbox/stray-ticket.md"]);
    assert_eq!(
        paths(&b.in_progress),
        [
            "plans/auth/plan.md",
            "plans/auth/tickets/TICK-001-schema.md"
        ]
    );
    assert!(b.blocked.is_empty());
    assert_eq!(paths(&b.done), ["notes/release.md"]);

    let plan = pages(&b.in_progress)[0];
    let rollup = plan.tickets.as_ref().expect("a plan rolls up its tickets");
    assert_eq!((rollup.open, rollup.total), (3, 4));
    let listed: Vec<(&str, &str, Column)> = rollup
        .tickets
        .iter()
        .map(|t| (t.id.as_str(), t.state.as_deref().unwrap(), t.column))
        .collect();
    assert_eq!(
        listed,
        [
            ("TICK-001", "doing", Column::InProgress),
            ("TICK-002", "review", Column::AwaitingYou),
            ("TICK-003", "todo", Column::Todo),
            ("TICK-004", "done", Column::Done),
        ]
    );
    // Recently modified never holds rolled-up tickets or non-cards.
    assert!(
        b.recent
            .iter()
            .all(|c| !c.path().contains("TICK-003") && c.path() != "notes/scratch.md")
    );
}

#[test]
fn board_rule_plan_done() {
    let env = TempSpace::new();
    put_pages(&env, "board-rule-plan-done");

    let b = board(&env, &BoardFilter::default());

    assert_eq!(paths(&b.done), ["plans/billing/plan.md"]);
    let rollup = pages(&b.done)[0].tickets.clone().unwrap();
    assert_eq!((rollup.open, rollup.total), (0, 1));

    // Every window leaves them out while the plan is in Done.
    let all = board(
        &env,
        &BoardFilter {
            done: DoneWindow::All,
            ..Default::default()
        },
    );
    assert_eq!(paths(&all.done), ["plans/billing/plan.md"]);
}

#[test]
fn a_done_grill_round_of_an_open_plan_stays_in_done_by_its_own_date() {
    let env = TempSpace::new();
    env.put(
        "plans/x/plan.md",
        "---\ntype: plan\nstate: active\n---\n# X\n",
    );
    env.put(
        "plans/x/grill/round-01.md",
        "---\ntype: grill-round\nstatus: answered\ndone: 2026-01-12\n---\n# R\n\n* [x] **Q1 — A?**\n  * answer: a\n",
    );
    env.put(
        "plans/x/grill/round-00.md",
        "---\ntype: grill-round\nstatus: answered\ndone: 2026-01-02\n---\n# R\n\n* [x] **Q1 — A?**\n  * answer: a\n",
    );

    let b = board(&env, &BoardFilter::default());

    assert_eq!(paths(&b.done), ["plans/x/grill/round-01.md"]);
    assert_eq!(pages(&b.done)[0].title, "Grill: X #1");
}

#[test]
fn the_done_window_is_seven_days_after_done_and_never_the_file_time() {
    let env = TempSpace::new();
    env.put(
        "a.md",
        "---\nstatus: done\ndone: 2026-01-09\n---\n# Seven\n",
    );
    env.put(
        "b.md",
        "---\nstatus: done\ndone: 2026-01-08\n---\n# Eight\n",
    );
    env.put(
        "c.md",
        "---\nstatus: done\n---\n# Undated, written just now\n",
    );
    env.put(
        "d.md",
        "---\nstatus: done\ndone: 2026-01-16\n---\n# Today\n",
    );

    let b = board(&env, &BoardFilter::default());

    assert_eq!(paths(&b.done), ["d.md", "a.md"]);
}

#[test]
fn a_ticket_is_its_own_card_only_awaiting_in_progress_or_blocked() {
    let env = TempSpace::new();
    env.put(
        "plans/p/plan.md",
        "---\ntype: plan\nstate: ready\n---\n# P\n",
    );
    for (name, state) in [
        ("a", "review"),
        ("b", "todo"),
        ("c", "doing"),
        ("d", "blocked"),
        ("e", "done"),
    ] {
        env.put(
            &format!("plans/p/tickets/TICK-00{name}.md"),
            &format!("---\ntype: ticket\nstate: {state}\ndone: 2026-01-15\n---\n# {name}\n"),
        );
    }
    // A ticket with no plan is its own card in any column.
    env.put(
        "notes/loose.md",
        "---\ntype: ticket\nstate: todo\n---\n# Loose\n",
    );

    let b = board(&env, &BoardFilter::default());

    assert_eq!(paths(&b.awaiting), ["plans/p/tickets/TICK-00a.md"]);
    assert_eq!(paths(&b.todo), ["notes/loose.md", "plans/p/plan.md"]);
    assert_eq!(paths(&b.in_progress), ["plans/p/tickets/TICK-00c.md"]);
    assert_eq!(paths(&b.blocked), ["plans/p/tickets/TICK-00d.md"]);
    assert!(b.done.is_empty(), "a done ticket is counted on its plan");
    let rollup = pages(&b.todo)[1].tickets.clone().unwrap();
    assert_eq!((rollup.open, rollup.total), (4, 5));
}

#[test]
fn a_ticket_joins_the_plan_its_plan_key_names_before_its_folder() {
    let env = TempSpace::new();
    env.put(
        "projects/a/plans/2026-01-01-one/plan.md",
        "---\ntype: plan\n---\n# One\n",
    );
    env.put(
        "projects/a/plans/2026-01-02-two/plan.md",
        "---\ntype: plan\n---\n# Two\n",
    );
    // In one's folder, but naming two.
    env.put(
        "projects/a/plans/2026-01-01-one/tickets/TICK-001.md",
        "---\ntype: ticket\nplan: 2026-01-02-two\nstate: todo\n---\n# T1\n",
    );
    // Outside any plan folder, naming one.
    env.put(
        "projects/a/loose/TICK-002.md",
        "---\ntype: ticket\nplan: 2026-01-01-one\nstate: todo\n---\n# T2\n",
    );
    // Naming a plan no Space has: its folder's plan.
    env.put(
        "projects/a/plans/2026-01-02-two/tickets/TICK-003.md",
        "---\ntype: ticket\nplan: missing\nstate: todo\n---\n# T3\n",
    );

    let b = board(&env, &BoardFilter::default());

    let plans = pages(&b.todo);
    let ids = |title: &str| -> Vec<String> {
        plans
            .iter()
            .find(|p| p.title == title)
            .unwrap()
            .tickets
            .as_ref()
            .unwrap()
            .tickets
            .iter()
            .map(|t| t.id.clone())
            .collect()
    };
    assert_eq!(ids("One"), ["TICK-002"]);
    assert_eq!(ids("Two"), ["TICK-001", "TICK-003"]);
    assert_eq!(plans.len(), 2, "every ticket rolled up");
}

#[test]
fn action_labels_say_the_one_thing_to_do() {
    let env = TempSpace::new();
    env.put(
        "plans/p/plan.md",
        "---\ntype: plan\nstate: draft\n---\n# P\n",
    );
    env.put(
        "plans/p/grill/round-01.md",
        "---\ntype: grill-round\nstatus: awaiting-you\n---\n# R\n\n* [ ] **Q1 — A?**\n  * answer:\n* [x] **Q2 — B?**\n  * answer:\n",
    );
    env.put(
        "plans/p/tickets/TICK-011-themes.md",
        "---\ntype: ticket\nstate: review\n---\n# Themes\n",
    );
    env.put(
        "notes/untitled-ticket.md",
        "---\ntype: ticket\nstate: review\n---\n# Untitled\n",
    );
    env.put(
        "inbox/Review TICK-008.md",
        "---\nstatus: awaiting-you\n---\n# Review TICK-008\n",
    );
    // Not awaiting you: no action.
    env.put(
        "plans/p/tickets/TICK-012.md",
        "---\ntype: ticket\nstate: doing\n---\n# Doing\n",
    );

    let b = board(&env, &BoardFilter::default());

    let read: Vec<(&str, Option<&str>)> = pages(&b.awaiting)
        .iter()
        .map(|c| (c.path.as_str(), action(c)))
        .collect();
    assert_eq!(
        read,
        [
            ("inbox/Review TICK-008.md", Some("Open page")),
            ("notes/untitled-ticket.md", Some("Review Untitled")),
            ("plans/p/grill/round-01.md", Some("Answer 1 question")),
            ("plans/p/plan.md", Some("Review plan")),
            (
                "plans/p/tickets/TICK-011-themes.md",
                Some("Review TICK-011")
            ),
        ]
    );
    assert_eq!(action(pages(&b.in_progress)[0]), None);
}

#[test]
fn a_grill_round_takes_its_number_from_round_then_file_name_then_place() {
    let env = TempSpace::new();
    env.put("plans/p/plan.md", "---\ntype: plan\n---\n# CSV import\n");
    let round = |n: &str| {
        format!(
            "---\ntype: grill-round\nstatus: awaiting-you{n}\n---\n# Heading\n\n* [ ] **Q1 — A?**\n  * answer:\n"
        )
    };
    env.put("plans/p/grill/a-first.md", &round(""));
    env.put("plans/p/grill/b-keyed.md", &round("\nround: 5"));
    env.put("plans/p/grill/c-round-07.md", &round(""));
    env.put("notes/r.md", &round(""));

    let b = board(&env, &BoardFilter::default());

    let titles: Vec<&str> = pages(&b.awaiting)
        .iter()
        .map(|c| c.title.as_str())
        .collect();
    assert_eq!(
        titles,
        [
            "Heading",
            "Grill: CSV import #1",
            "Grill: CSV import #5",
            "Grill: CSV import #7"
        ]
    );
}

#[test]
fn today_has_the_same_awaiting_you_and_action_labels() {
    let env = TempSpace::new();
    put_pages(&env, "board-rule");

    let today = env.spaces().today(day(TODAY)).unwrap();

    let read: Vec<(&str, &str, Option<&str>)> = today[0]
        .pages
        .iter()
        .map(|c| (c.path.as_str(), c.title.as_str(), action(c)))
        .collect();
    let b = board(&env, &BoardFilter::default());
    let on_board: Vec<(&str, &str, Option<&str>)> = pages(&b.awaiting)
        .iter()
        .map(|c| (c.path.as_str(), c.title.as_str(), action(c)))
        .collect();
    assert_eq!(read, on_board);
}

#[test]
fn page_cards_on_the_board_leaves_rolled_up_tickets_out_unless_asked() {
    let env = TempSpace::new();
    put_pages(&env, "board-rule");
    let notes = env.spaces().get(None).unwrap().clone();

    let shown = notes.board_cards(day(TODAY), false).unwrap();
    let with = notes.board_cards(day(TODAY), true).unwrap();

    let p = |cards: &[PageCard]| -> Vec<String> { cards.iter().map(|c| c.path.clone()).collect() };
    assert_eq!(
        p(&shown),
        [
            "inbox/stray-ticket.md",
            "notes/release.md",
            "plans/auth/grill/round-02.md",
            "plans/auth/plan.md",
            "plans/auth/spec/SPEC-001.md",
            "plans/auth/tickets/TICK-001-schema.md",
            "plans/auth/tickets/TICK-002-login.md",
        ]
    );
    let rolled: Vec<(&str, Option<&str>)> = with
        .iter()
        .filter(|c| c.rolled_up)
        .map(|c| (c.path.as_str(), c.plan.as_deref()))
        .collect();
    assert_eq!(
        rolled,
        [
            (
                "plans/auth/tickets/TICK-003-logout.md",
                Some("plans/auth/plan.md")
            ),
            (
                "plans/auth/tickets/TICK-004-tokens.md",
                Some("plans/auth/plan.md")
            ),
        ]
    );
    assert_eq!(with.len(), shown.len() + 2);
}

#[test]
fn approve_spec() {
    let env = TempSpace::new();
    let path = page_of("approve-spec");
    env.put(&path, &block("approve-spec", "Before"));
    let notes = env.spaces().get(None).unwrap().clone();

    let edited = notes.approve_spec(&path, Author::User).unwrap();

    assert_eq!(env.contents(&path), block("approve-spec", "After"));
    assert_eq!(edited.card.column, Column::Todo);
}

#[test]
fn approving_drops_a_status_and_only_takes_a_spec() {
    let env = TempSpace::new();
    env.put(
        "s.md",
        "---\ntype: spec\nstate: draft\nstatus: awaiting-you\n---\n# S\n",
    );
    env.put("t.md", "---\ntype: ticket\nstate: review\n---\n# T\n");
    let notes = env.spaces().get(None).unwrap().clone();

    notes.approve_spec("s.md", Author::User).unwrap();
    let err = notes.approve_spec("t.md", Author::User).unwrap_err();

    assert_eq!(
        env.contents("s.md"),
        "---\ntype: spec\nstate: ready\n---\n# S\n"
    );
    assert!(matches!(err, PageCardError::NotASpec { .. }), "{err}");
    assert_eq!(
        env.contents("t.md"),
        "---\ntype: ticket\nstate: review\n---\n# T\n"
    );
}

/// A draft plan waits on you, and `<cr>` opens it in WRITE (Help 04's
/// table): its action is Open, labelled "Review plan".
#[test]
fn a_draft_plan_awaits_you_and_its_action_opens_it() {
    let env = TempSpace::new();
    env.put(
        "plans/p/plan.md",
        "---\ntype: plan\nstate: draft\n---\n# P\n",
    );

    let b = board(&env, &BoardFilter::default());

    let plan = pages(&b.awaiting)[0];
    assert_eq!(plan.path, "plans/p/plan.md");
    let act = plan.action.as_ref().unwrap();
    assert_eq!(
        (act.kind, act.label.as_str()),
        (ActionKind::Open, "Review plan")
    );
}
