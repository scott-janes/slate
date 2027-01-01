//! The Ticket Run Plan: a plan's best defaults (parallel when two or more
//! tickets are ready, else its open tickets in order, else one ticket;
//! Settings → Agents' run mode and max at once) and what to start now, given the tickets the run started.

mod support;

use slate_core::agents::{AgentKind, AgentsSettings, RunModeDefault};
use slate_core::page_cards::Column;
use slate_core::ticket_runs::{RunStop, SessionChoice, StopWhy, TicketRunMode, TicketRunPlan};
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
        .ticket_run_plan(PLAN, &AgentsSettings::default(), None)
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
fn one_open_ticket_or_the_one_ticket_setting_builds_one_ticket() {
    let env = TempSpace::new();
    env.put(PLAN, "---\ntype: plan\n---\n# CSV import\n");
    ticket(&env, 1, "status: done\n");
    ticket(&env, 2, "status: todo\nblocked_by: [TICK-001]\n");
    let space = env.spaces().default_space().clone();
    let run = space
        .ticket_run_plan(PLAN, &AgentsSettings::default(), None)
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
    let run = space.ticket_run_plan(PLAN, &one, None).unwrap();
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
    let run = space.ticket_run_plan(PLAN, &settings, None).unwrap();
    assert_eq!(run.label(&space).unwrap(), "Run 4 in parallel, 2 at once");

    let start = space.tickets_to_start(&run, &[]).unwrap();
    assert_eq!(start, vec![ticket_path(1), ticket_path(2)]);
    // Both running (in Doing): nothing more until one ends.
    ticket(&env, 1, "status: doing\n");
    ticket(&env, 2, "status: doing\n");
    let running = [ticket_path(1), ticket_path(2)];
    assert!(space.tickets_to_start(&run, &running).unwrap().is_empty());

    // TICK-001 Done: its slot frees; the next ready by id is TICK-003, then
    // TICK-005 (unblocked) waits for the slot after.
    ticket(&env, 1, "status: done\n");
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
        .ticket_run_plan(PLAN, &AgentsSettings::default(), None)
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
        .ticket_run_plan(PLAN, &AgentsSettings::default(), None)
        .unwrap();
    run.tickets = vec![ticket_path(2), ticket_path(3)];
    assert_eq!(
        space.tickets_to_start(&run, &[]).unwrap(),
        vec![ticket_path(2)]
    );

    ticket(&env, 2, "status: doing\n");
    assert!(space.tickets_to_start(&run, &[]).unwrap().is_empty());
}

/// A chain: TICK-001 done, TICK-002 ready, TICK-003 after it, TICK-004
/// after TICK-003 (ids out of order with the chain: TICK-004 is first).
fn chain() -> TempSpace {
    let env = TempSpace::new();
    env.put(PLAN, "---\ntype: plan\n---\n# CSV import\n");
    ticket(&env, 1, "status: done\n");
    ticket(&env, 2, "status: todo\nblocked_by: [TICK-004]\n");
    ticket(&env, 3, "status: todo\nblocked_by: [TICK-002]\n");
    ticket(&env, 4, "status: todo\nblocked_by: [TICK-001]\n");
    env
}

#[test]
fn fewer_than_two_ready_make_a_continuous_run_of_the_open_tickets_in_blocker_order() {
    let env = chain();
    let space = env.spaces().default_space().clone();
    let run = space
        .ticket_run_plan(PLAN, &AgentsSettings::default(), None)
        .unwrap();
    assert_eq!(
        run,
        TicketRunPlan {
            plan: PLAN.to_string(),
            mode: TicketRunMode::Continuous,
            tickets: vec![ticket_path(4), ticket_path(2), ticket_path(3)],
            max_at_once: 1,
            agent: AgentKind::Claude,
            session: SessionChoice::NewPerTicket,
        }
    );
    assert_eq!(run.label(&space).unwrap(), "Run 3 in order");
}

#[test]
fn settings_can_make_an_in_order_run_use_the_plans_session() {
    let env = chain();
    let space = env.spaces().default_space().clone();
    let settings = AgentsSettings {
        in_order_session: SessionChoice::Plan,
        ..AgentsSettings::default()
    };
    let run = space.ticket_run_plan(PLAN, &settings, None).unwrap();
    assert_eq!(run.mode, TicketRunMode::Continuous);
    assert_eq!(run.session, SessionChoice::Plan);

    // A parallel run keeps a new session per ticket whatever it says.
    let env = fan_in();
    let space = env.spaces().default_space().clone();
    let run = space.ticket_run_plan(PLAN, &settings, None).unwrap();
    assert_eq!(run.session, SessionChoice::NewPerTicket);
}

#[test]
fn a_continuous_run_starts_one_ticket_at_a_time_and_the_next_at_its_done() {
    let env = chain();
    let space = env.spaces().default_space().clone();
    let run = space
        .ticket_run_plan(PLAN, &AgentsSettings::default(), None)
        .unwrap();

    assert_eq!(
        space.tickets_to_start(&run, &[]).unwrap(),
        vec![ticket_path(4)]
    );
    ticket(&env, 4, "status: doing\nblocked_by: [TICK-001]\n");
    let started = [ticket_path(4)];
    assert!(space.tickets_to_start(&run, &started).unwrap().is_empty());
    assert_eq!(space.run_stopped(&run, &started).unwrap(), None);

    ticket(&env, 4, "status: done\nblocked_by: [TICK-001]\n");
    assert_eq!(
        space.tickets_to_start(&run, &started).unwrap(),
        vec![ticket_path(2)]
    );
}

#[test]
fn a_continuous_run_stops_at_a_ticket_blocked_or_awaiting_you() {
    let env = chain();
    let space = env.spaces().default_space().clone();
    let run = space
        .ticket_run_plan(PLAN, &AgentsSettings::default(), None)
        .unwrap();
    let started = [ticket_path(4)];

    ticket(&env, 4, "status: awaiting-you\nblocked_by: [TICK-001]\n");
    assert_eq!(
        space.run_stopped(&run, &started).unwrap(),
        Some(RunStop {
            id: "TICK-004".to_string(),
            why: StopWhy::Column(Column::AwaitingYou),
        })
    );
    ticket(&env, 4, "status: blocked\nblocked_by: [TICK-001]\n");
    let stop = space.run_stopped(&run, &started).unwrap().unwrap();
    assert_eq!(stop.why, StopWhy::Column(Column::Blocked));
    assert_eq!(stop.to_string(), "Run stopped: TICK-004 is Blocked");

    // Built, in a project with Code review on: it says what it waits for.
    env.put(
        "_config.md",
        "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app | app | on |\n",
    );
    ticket(
        &env,
        4,
        "status: awaiting-you\nproject: app\nreview_base: 1111111\nreview_head: 2222222\nblocked_by: [TICK-001]\n",
    );
    let stop = space.run_stopped(&run, &started).unwrap().unwrap();
    assert_eq!(stop.why, StopWhy::CodeReview);
    assert_eq!(
        stop.to_string(),
        "Run stopped: TICK-004 is built and waits for your code review"
    );
    assert!(space.tickets_to_start(&run, &started).unwrap().is_empty());
    assert_eq!(
        space.checked_run(run.clone()).unwrap_err(),
        "TICK-004 waits for your code review"
    );

    // A parallel run never stops: a ticket Awaiting you only unblocks nothing.
    let mut parallel = run.clone();
    parallel.mode = TicketRunMode::Parallel;
    assert_eq!(space.run_stopped(&parallel, &started).unwrap(), None);
}

#[test]
fn a_continuous_run_holds_what_follows_its_ready_ticket_and_stops_where_the_next_waits() {
    // TICK-005 is Blocked outside the chain; TICK-003 waits on it too.
    let env = TempSpace::new();
    env.put(PLAN, "---\ntype: plan\n---\n# CSV import\n");
    ticket(&env, 1, "status: done\n");
    ticket(&env, 2, "status: todo\nblocked_by: [TICK-001]\n");
    ticket(&env, 3, "status: todo\nblocked_by: [TICK-002, TICK-005]\n");
    ticket(&env, 5, "status: blocked\n");
    let space = env.spaces().default_space().clone();
    let run = space
        .ticket_run_plan(PLAN, &AgentsSettings::default(), None)
        .unwrap();
    assert_eq!(run.mode, TicketRunMode::Continuous);
    assert_eq!(run.tickets, vec![ticket_path(2), ticket_path(3)]);
    assert_eq!(run.label(&space).unwrap(), "Run 2 in order");

    let started = [ticket_path(2)];
    ticket(&env, 2, "status: done\nblocked_by: [TICK-001]\n");
    assert!(space.tickets_to_start(&run, &started).unwrap().is_empty());
    let stop = space.run_stopped(&run, &started).unwrap().unwrap();
    assert_eq!(stop.to_string(), "Run stopped: TICK-003 waits on TICK-005");

    // TICK-005 Done but TICK-003 set Blocked by hand: it stops there.
    ticket(&env, 5, "status: done\n");
    ticket(
        &env,
        3,
        "status: blocked\nblocked_by: [TICK-002, TICK-005]\n",
    );
    let stop = space.run_stopped(&run, &started).unwrap().unwrap();
    assert_eq!(stop.to_string(), "Run stopped: TICK-003 is Blocked");
}

#[test]
fn a_ticket_in_doing_makes_one_ticket_not_a_continuous_run() {
    let env = chain();
    ticket(&env, 5, "status: doing\n");
    let space = env.spaces().default_space().clone();
    let run = space
        .ticket_run_plan(PLAN, &AgentsSettings::default(), None)
        .unwrap();
    assert_eq!(run.mode, TicketRunMode::One);
    assert_eq!(run.tickets, vec![ticket_path(4)]);
}

#[test]
fn an_agent_chosen_for_a_run_wins_over_the_build_steps_choice() {
    use slate_core::agents::StepChoice;

    let env = fan_in();
    let space = env.spaces().default_space().clone();
    let mut settings = AgentsSettings::default();
    settings.steps.insert(
        "build".to_string(),
        StepChoice {
            agent: AgentKind::T3,
            model: "claude-haiku-5-5".to_string(),
        },
    );

    let stepped = space.ticket_run_plan(PLAN, &settings, None).unwrap();
    assert_eq!(stepped.agent, AgentKind::T3, "the step's agent runs it");
    let chosen = space
        .ticket_run_plan(PLAN, &settings, Some(AgentKind::OpenCode))
        .unwrap();
    assert_eq!(chosen.agent, AgentKind::OpenCode, "a chosen agent wins");
}
