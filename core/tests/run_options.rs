//! Run with options…: a plan's open tickets to pick from (ready, waiting,
//! or Blocked and not pickable) beside its best Ticket Run Plan, and the
//! run the user picked, checked before it starts.

mod support;

use slate_core::agents::{AgentKind, AgentsSettings};
use slate_core::page_cards::Column;
use slate_core::ticket_runs::{RunChoice, SessionChoice, TicketRunMode, TicketRunPlan};
use support::TempSpace;

const PLAN: &str = "plans/2026-12-28-csv-import/plan.md";

fn ticket_path(n: u32) -> String {
    format!("plans/2026-12-28-csv-import/tickets/TICK-00{n}-t.md")
}

fn ticket(env: &TempSpace, n: u32, front: &str) {
    env.put(
        &ticket_path(n),
        &format!("---\ntype: ticket\nid: TICK-00{n}\n{front}---\n# TICK-00{n}: Step {n}\n"),
    );
}

/// TICK-001 done; 002 and 003 ready; 004 waits on 002; 005 Blocked.
fn plan() -> TempSpace {
    let env = TempSpace::new();
    env.put(PLAN, "---\ntype: plan\n---\n# CSV import\n");
    ticket(&env, 1, "status: done\n");
    ticket(&env, 2, "status: todo\nblocked_by: [TICK-001]\n");
    ticket(&env, 3, "status: todo\n");
    ticket(&env, 4, "status: todo\nblocked_by: [TICK-002]\n");
    ticket(&env, 5, "status: blocked\n");
    env
}

fn choice(n: u32, column: Column, ready: bool, waits_on: &[&str]) -> RunChoice {
    RunChoice {
        path: ticket_path(n),
        id: format!("TICK-00{n}"),
        title: format!("TICK-00{n}: Step {n}"),
        column,
        ready,
        waits_on: waits_on.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn the_options_are_the_best_run_and_the_open_tickets_to_pick_from() {
    let env = plan();
    let space = env.spaces().default_space().clone();
    let options = space.run_options(PLAN, &AgentsSettings::default()).unwrap();

    assert_eq!(
        options.best,
        TicketRunPlan {
            plan: PLAN.to_string(),
            mode: TicketRunMode::Parallel,
            tickets: vec![
                ticket_path(2),
                ticket_path(3),
                ticket_path(4),
                ticket_path(5)
            ],
            max_at_once: 3,
            agent: AgentKind::Claude,
            session: SessionChoice::NewPerTicket,
        }
    );
    assert_eq!(
        options.tickets,
        vec![
            choice(2, Column::Todo, true, &[]),
            choice(3, Column::Todo, true, &[]),
            choice(4, Column::Todo, false, &["TICK-002"]),
            choice(5, Column::Blocked, false, &[]),
        ]
    );
}

fn picked(mode: TicketRunMode, tickets: &[u32], max: u32, session: SessionChoice) -> TicketRunPlan {
    TicketRunPlan {
        plan: PLAN.to_string(),
        mode,
        tickets: tickets.iter().map(|&n| ticket_path(n)).collect(),
        max_at_once: max,
        agent: AgentKind::OpenCode,
        session,
    }
}

#[test]
fn a_picked_run_is_checked_and_put_in_order() {
    let env = plan();
    let space = env.spaces().default_space().clone();

    // In order: blocker order (TICK-003 has no blockers, 004 after 002), one at a time.
    let run = space
        .checked_run(picked(
            TicketRunMode::Continuous,
            &[4, 3, 2],
            3,
            SessionChoice::Plan,
        ))
        .unwrap();
    assert_eq!(
        run.tickets,
        vec![ticket_path(3), ticket_path(2), ticket_path(4)]
    );
    assert_eq!(run.max_at_once, 1);
    assert_eq!(run.session, SessionChoice::Plan);
    assert_eq!(run.agent, AgentKind::OpenCode);

    // Parallel: id order, max kept within 1–10.
    let run = space
        .checked_run(picked(
            TicketRunMode::Parallel,
            &[3, 2],
            40,
            SessionChoice::NewPerTicket,
        ))
        .unwrap();
    assert_eq!(run.tickets, vec![ticket_path(2), ticket_path(3)]);
    assert_eq!(run.max_at_once, 10);
}

#[test]
fn a_picked_run_is_refused_with_why() {
    let env = plan();
    let space = env.spaces().default_space().clone();
    let refused = |run| space.checked_run(run).unwrap_err();

    assert_eq!(
        refused(picked(
            TicketRunMode::Parallel,
            &[2, 3],
            2,
            SessionChoice::Plan
        )),
        "A parallel run gives each ticket a new session: the plan's session is for a run in order"
    );
    assert_eq!(
        refused(picked(
            TicketRunMode::Parallel,
            &[2, 5],
            2,
            SessionChoice::NewPerTicket
        )),
        "TICK-005 is Blocked: unblock it first"
    );
    assert_eq!(
        refused(picked(
            TicketRunMode::Continuous,
            &[1],
            1,
            SessionChoice::NewPerTicket
        )),
        "TICK-001 is Done already"
    );
    ticket(&env, 3, "status: doing\n");
    assert_eq!(
        refused(picked(
            TicketRunMode::Continuous,
            &[3, 4],
            1,
            SessionChoice::NewPerTicket
        )),
        "TICK-003 is building already"
    );
    assert_eq!(
        refused(picked(
            TicketRunMode::Parallel,
            &[],
            2,
            SessionChoice::NewPerTicket
        )),
        "Pick at least one ticket"
    );
    let mut stranger = picked(
        TicketRunMode::Parallel,
        &[2],
        2,
        SessionChoice::NewPerTicket,
    );
    stranger
        .tickets
        .push("plans/other/tickets/TICK-009-x.md".to_string());
    assert_eq!(
        refused(stranger),
        "plans/other/tickets/TICK-009-x.md is not a ticket of this plan"
    );
}
