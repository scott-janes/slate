//! Changing plans from BOARD's sidebar: a new ticket, a new grill round and
//! the next state of a plan or ticket ("Plans" in `docs/space-format/plans.md`),
//! through slate-core's public API on temp dirs with a fixed `today`.

mod support;

use jiff::civil::Date;
use slate_core::pages::Author;
use slate_core::plans::PlanError;
use support::{TempSpace, block, example, page_of};

const TODAY: &str = "2026-01-16";

fn day(s: &str) -> Date {
    s.parse().unwrap()
}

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

/// The path named in an example's `After (…), `<path>`` label.
fn after_path(id: &str) -> String {
    let label = example(id)
        .into_iter()
        .find(|b| b.label.starts_with("After"))
        .unwrap()
        .label;
    label.rsplit('`').nth(1).unwrap().to_string()
}

#[test]
fn plan_add_ticket() {
    let env = TempSpace::new();
    put_pages(&env, "plan-add-ticket");
    let notes = env.spaces().get(None).unwrap().clone();

    let written = notes
        .add_ticket(
            "plans/2026-01-14-auth",
            "Login form & errors",
            Author::User,
            day("2026-01-16"),
        )
        .unwrap();

    let path = after_path("plan-add-ticket");
    assert_eq!(written.path(), path);
    assert_eq!(env.contents(&path), block("plan-add-ticket", "After"));
}

#[test]
fn the_first_ticket_of_a_plan_is_tick_001() {
    let env = TempSpace::new();
    env.put("p/plan.md", "# P\n");
    let notes = env.spaces().get(None).unwrap().clone();

    let written = notes
        .add_ticket("p", "  Set up!  ", Author::User, day("2026-01-16"))
        .unwrap();

    assert_eq!(written.path(), "p/tickets/TICK-001-set-up.md");
}

#[test]
fn a_ticket_or_round_needs_a_plan_folder() {
    let env = TempSpace::new();
    env.put("notes/a.md", "# A\n");
    let notes = env.spaces().get(None).unwrap().clone();

    let ticket = notes.add_ticket("notes", "X", Author::User, day("2026-01-16"));
    let round = notes.add_grill_round("notes", Author::User, day("2026-01-16"));

    assert!(
        matches!(ticket, Err(PlanError::NotAPlan { .. })),
        "{ticket:?}"
    );
    assert!(
        matches!(round, Err(PlanError::NotAPlan { .. })),
        "{round:?}"
    );
    assert_eq!(
        ticket.unwrap_err().to_string(),
        "`notes` isn't a plan: a plan is a folder holding a plan.md"
    );
}

#[test]
fn plan_add_grill_round() {
    let env = TempSpace::new();
    put_pages(&env, "plan-add-grill-round");
    let notes = env.spaces().get(None).unwrap().clone();

    let written = notes
        .add_grill_round("plans/2026-01-14-auth", Author::User, day("2026-01-16"))
        .unwrap();

    let path = after_path("plan-add-grill-round");
    assert_eq!(written.path(), path);
    assert_eq!(env.contents(&path), block("plan-add-grill-round", "After"));
}

#[test]
fn the_first_grill_round_is_round_01() {
    let env = TempSpace::new();
    env.put("p/plan.md", "# P\n");
    let notes = env.spaces().get(None).unwrap().clone();

    let written = notes
        .add_grill_round("p", Author::User, day("2026-01-16"))
        .unwrap();

    assert_eq!(written.path(), "p/grill/round-01.md");
}

#[test]
fn plan_state_cycle() {
    let env = TempSpace::new();
    let path = page_of("plan-state-cycle");
    env.put(&path, &block("plan-state-cycle", "Before"));
    let notes = env.spaces().get(None).unwrap().clone();

    let cycled = notes.cycle_state(&path, Author::User, day(TODAY)).unwrap();

    assert_eq!(cycled.state, "awaiting-you");
    assert_eq!(env.contents(&path), block("plan-state-cycle", "After"));
}

#[test]
fn plan_state_old() {
    let env = TempSpace::new();
    let path = page_of("plan-state-old");
    env.put(&path, &block("plan-state-old", "Before"));
    let notes = env.spaces().get(None).unwrap().clone();

    let cycled = notes.cycle_state(&path, Author::User, day(TODAY)).unwrap();

    assert_eq!(cycled.state, "awaiting-you");
    assert_eq!(env.contents(&path), block("plan-state-old", "After"));
}

#[test]
fn plan_state_added() {
    let env = TempSpace::new();
    let path = page_of("plan-state-added");
    env.put(&path, &block("plan-state-added", "Before"));
    let notes = env.spaces().get(None).unwrap().clone();

    let cycled = notes.cycle_state(&path, Author::User, day(TODAY)).unwrap();

    assert_eq!(cycled.state, "awaiting-you");
    assert_eq!(env.contents(&path), block("plan-state-added", "After"));
}

#[test]
fn states_wrap_around_and_unknown_ones_start_the_cycle() {
    let env = TempSpace::new();
    env.put("p/plan.md", "---\nstate: done\n---\n");
    env.put("p/tickets/TICK-001.md", "---\nstate: grilled\n---\n");
    let notes = env.spaces().get(None).unwrap().clone();

    let plan = notes
        .cycle_state("p/plan.md", Author::User, day(TODAY))
        .unwrap();
    let ticket = notes
        .cycle_state("p/tickets/TICK-001.md", Author::User, day(TODAY))
        .unwrap();

    assert_eq!(plan.state, "awaiting-you");
    assert_eq!(ticket.state, "todo");
    assert_eq!(
        env.contents("p/plan.md"),
        "---\nstatus: awaiting-you\nsince: 2026-01-16\n---\n"
    );
}

#[test]
fn cycling_out_of_blocked_removes_the_blocked_reason() {
    let env = TempSpace::new();
    env.put(
        "p/plan.md",
        "---\nstatus: blocked\nblocked_reason: waiting\n---\n# P\n",
    );
    let notes = env.spaces().get(None).unwrap().clone();

    let cycled = notes
        .cycle_state("p/plan.md", Author::User, day(TODAY))
        .unwrap();

    assert_eq!(cycled.state, "done");
    assert_eq!(
        env.contents("p/plan.md"),
        "---\nstatus: done\nsince: 2026-01-16\n---\n# P\n"
    );
}

#[test]
fn a_page_that_is_neither_a_plan_nor_a_ticket_has_no_state_to_cycle() {
    let env = TempSpace::new();
    env.put("p/plan.md", "# P\n");
    env.put("p/spec/SPEC-001.md", "---\ntype: spec\nstate: draft\n---\n");
    let notes = env.spaces().get(None).unwrap().clone();

    let err = notes
        .cycle_state("p/spec/SPEC-001.md", Author::User, day(TODAY))
        .unwrap_err();

    assert_eq!(
        err.to_string(),
        "`p/spec/SPEC-001.md` isn't a plan or a ticket, so it has no status to cycle"
    );
    assert_eq!(
        env.contents("p/spec/SPEC-001.md"),
        "---\ntype: spec\nstate: draft\n---\n"
    );
}
