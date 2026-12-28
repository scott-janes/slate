//! The Ticket Run Plan: a plan's best defaults (parallel when two or more
//! tickets are ready, else one ticket; Settings → Agents' run mode and max
//! at once) and what to start now, given the running set.

mod support;

use slate_core::agents::{AgentKind, AgentsSettings, RunModeDefault};
use slate_core::ticket_runs::{SessionChoice, TicketRunMode, TicketRunPlan};
use support::TempSpace;

const PLAN: &str = "plans/2026-12-28-csv-import/plan.md";

fn ticket_path(n: u32) -> String {
    format!("plans/2026-12-28-csv-import/tickets/TICK-00{n}-t.md")
}

fn ticket(env: &TempSpace, n: u32, front: &str) -> String {
    let path = ticket_path(n);
    env.put(
        &path,
        &format!("---\ntype: ticket\nid: TICK-00{n}\n{front}---\n# TICK-00{n}: T\n"),
    );
    path
}

/// TICK-001 and TICK-002 ready, TICK-003 waits on both, TICK-004 on 003.
fn fan_in() -> TempSpace {
    let env = TempSpace::new();
    env.put(PLAN, "---\ntype: plan\n---\n# CSV import\n");
    ticket(&env, 1, "status: todo\n");
    ticket(&env, 2, "status: todo\n");
    ticket(&env, 3, "status: todo\nblocked_by: [TICK-001, TICK-002]\n");
    ticket(&env, 4, "status: todo\nblocked_by: [TICK-003]\n");
    env
}

#[test]
fn two_ready_tickets_make_a_parallel_run_of_the_plans_open_tickets() {
    let env = fan_in();
    let space = env.spaces().default_space().clone();

    let run = space
        .ticket_run_plan(PLAN, &AgentsSettings::default())
        .unwrap();
    assert_eq!(
        run,
        TicketRunPlan {
            plan: PLAN.to_string(),
            mode: TicketRunMode::Parallel,
            tickets: (1..=4).map(ticket_path).collect(),
            max_at_once: 3,
            agent: AgentKind::Claude,
            session: SessionChoice::NewPerTicket,
        }
    );
    assert_eq!(run.label(&space).unwrap(), "Run 2 in parallel");
}

#[test]
fn one_ready_ticket_or_the_one_ticket_setting_builds_one_ticket() {
    let env = TempSpace::new();
    env.put(PLAN, "---\ntype: plan\n---\n# CSV import\n");
    ticket(&env, 1, "status: done\n");
    ticket(&env, 2, "status: todo\nblocked_by: [TICK-001]\n");
    ticket(&env, 3, "status: todo\nblocked_by: [TICK-002]\n");
    let space = env.spaces().default_space().clone();
    let run = space
        .ticket_run_plan(PLAN, &AgentsSettings::default())
        .unwrap();
    assert_eq!(run.mode, TicketRunMode::One);
    assert_eq!(run.tickets, vec![ticket_path(2)]);
    assert_eq!(run.session, SessionChoice::Plan);
    assert_eq!(run.label(&space).unwrap(), "Build TICK-002");

    let env = fan_in();
    let space = env.spaces().default_space().clone();
    let one = AgentsSettings {
        run_mode: RunModeDefault::One,
        ..AgentsSettings::default()
    };
    let run = space.ticket_run_plan(PLAN, &one).unwrap();
    assert_eq!(run.mode, TicketRunMode::One);
    assert_eq!(run.tickets, vec![ticket_path(1)]);
}

#[test]
fn a_parallel_run_starts_ready_tickets_up_to_max_then_what_done_unblocks() {
    let env = TempSpace::new();
    env.put(PLAN, "---\ntype: plan\n---\n# CSV import\n");
    for n in 1..=4 {
        ticket(&env, n, "status: todo\n");
    }
    ticket(&env, 5, "status: todo\nblocked_by: [TICK-001]\n");
    let space = env.spaces().default_space().clone();
    let settings = AgentsSettings {
        max_at_once: 2,
        ..AgentsSettings::default()
    };
    let run = space.ticket_run_plan(PLAN, &settings).unwrap();
    assert_eq!(run.label(&space).unwrap(), "Run 4 in parallel");

    let start = space.tickets_to_start(&run, &[]).unwrap();
    assert_eq!(start, vec![ticket_path(1), ticket_path(2)]);
    // Both running (in Doing): nothing more until one ends.
    ticket(&env, 1, "status: doing\n");
    ticket(&env, 2, "status: doing\n");
    let running = [ticket_path(1), ticket_path(2)];
    assert!(space.tickets_to_start(&run, &running).unwrap().is_empty());

    // TICK-001 Done: a slot frees; the next ready by id is TICK-003, then
    // TICK-005 (unblocked) waits for the slot after.
    ticket(&env, 1, "status: done\n");
    let running = [ticket_path(2)];
    assert_eq!(
        space.tickets_to_start(&run, &running).unwrap(),
        vec![ticket_path(3)]
    );
}

#[test]
fn a_ticket_awaiting_you_unblocks_nothing_and_holds_its_slot_until_it_ends() {
    let env = fan_in();
    let space = env.spaces().default_space().clone();
    let run = space
        .ticket_run_plan(PLAN, &AgentsSettings::default())
        .unwrap();
    ticket(&env, 1, "status: done\n");
    ticket(&env, 2, "status: awaiting-you\n");

    // TICK-003 still waits on TICK-002; nothing else is ready.
    assert!(space.tickets_to_start(&run, &[]).unwrap().is_empty());
    ticket(&env, 2, "status: done\n");
    assert_eq!(
        space.tickets_to_start(&run, &[]).unwrap(),
        vec![ticket_path(3)]
    );
}

#[test]
fn only_the_runs_own_tickets_start_and_none_already_in_doing() {
    let env = fan_in();
    let space = env.spaces().default_space().clone();
    let mut run = space
        .ticket_run_plan(PLAN, &AgentsSettings::default())
        .unwrap();
    run.tickets = vec![ticket_path(2), ticket_path(3)];
    assert_eq!(
        space.tickets_to_start(&run, &[]).unwrap(),
        vec![ticket_path(2)]
    );

    ticket(&env, 2, "status: doing\n");
    assert!(space.tickets_to_start(&run, &[]).unwrap().is_empty());
}
