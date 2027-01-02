//! The in-progress guard: a ticket is in progress while it is Doing or its
//! agent is working or waiting (agent activity); meanwhile the plan's other
//! open tickets either wait for it (they depend on it) or are free of it but
//! can't start in the same checkout. Through slate-core's public API on temp
//! dirs.

mod support;

use jiff::civil::Date;
use slate_core::activity::{Activity, ActivityState};
use slate_core::agents::AgentKind;
use slate_core::board::{BoardCard, BoardFilter, PageBoard};
use slate_core::in_progress::Guard;
use slate_core::page_cards::PageCard;
use support::TempSpace;

const PLAN: &str = "plans/pay/plan.md";

fn ticket(env: &TempSpace, n: u32, status: &str, blocked_by: &str) {
    env.put(
        &format!("plans/pay/tickets/TICK-00{n}-t.md"),
        &format!(
            "---\ntype: ticket\nid: TICK-00{n}\nblocked_by: [{blocked_by}]\nstatus: {status}\n---\n# TICK-00{n}: T{n}\n"
        ),
    );
}

fn path(n: u32) -> String {
    format!("plans/pay/tickets/TICK-00{n}-t.md")
}

/// A plan: TICK-001 Doing; TICK-002 waits on it, TICK-003 on TICK-002;
/// TICK-004 waits on nothing; TICK-005 is done.
fn plan(env: &TempSpace, first: &str) {
    env.put(
        PLAN,
        "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Pay\n",
    );
    ticket(env, 1, first, "");
    ticket(env, 2, "todo", "TICK-001");
    ticket(env, 3, "todo", "TICK-002");
    ticket(env, 4, "todo", "");
    ticket(env, 5, "done\ndone: 2026-01-10", "");
}

fn working(env: &TempSpace, n: u32, state: ActivityState) -> Activity {
    Activity {
        session: format!("s{n}"),
        agent: AgentKind::Claude,
        space: env.spaces().default_space().name().to_string(),
        page: path(n),
        state,
        at: 100,
    }
}

fn waits(id: &str) -> Guard {
    Guard::WaitsFor { id: id.into() }
}

fn busy(id: &str) -> Guard {
    Guard::Busy {
        id: id.into(),
        on: None,
    }
}

#[test]
fn a_doing_ticket_holds_back_the_rest_of_its_plan() {
    let env = TempSpace::new();
    plan(&env, "doing");
    let space = env.spaces().default_space().clone();

    let guards = space.plan_guards(PLAN, &[]).unwrap();
    assert_eq!(
        guards.into_iter().collect::<Vec<_>>(),
        [
            (
                path(1),
                Guard::InProgress {
                    id: "TICK-001".into(),
                    activity: None,
                    on: None,
                }
            ),
            (path(2), waits("TICK-001")),
            (path(3), waits("TICK-001")),
            (path(4), busy("TICK-001")),
        ]
    );
}

#[test]
fn agent_activity_makes_a_ticket_in_progress_whatever_its_column() {
    let env = TempSpace::new();
    plan(&env, "todo");
    let space = env.spaces().default_space().clone();
    assert!(
        space.plan_guards(PLAN, &[]).unwrap().is_empty(),
        "nothing in progress"
    );

    let guards = space
        .plan_guards(PLAN, &[working(&env, 4, ActivityState::Waiting)])
        .unwrap();
    assert_eq!(
        guards.get(&path(4)),
        Some(&Guard::InProgress {
            id: "TICK-004".into(),
            activity: Some(ActivityState::Waiting),
            on: None,
        })
    );
    assert_eq!(guards.get(&path(1)), Some(&busy("TICK-004")));
    assert_eq!(guards.get(&path(3)), Some(&busy("TICK-004")));

    let elsewhere = Activity {
        space: "another".into(),
        ..working(&env, 4, ActivityState::Working)
    };
    assert!(space.plan_guards(PLAN, &[elsewhere]).unwrap().is_empty());
}

#[test]
fn guards_say_why_in_words() {
    assert_eq!(
        waits("TICK-001").reason(),
        Some("waits for TICK-001 (building)".into())
    );
    assert_eq!(
        busy("TICK-001").reason(),
        Some("TICK-001 is building in this checkout".into())
    );
    assert_eq!(
        Guard::InProgress {
            id: "TICK-001".into(),
            activity: None,
            on: None,
        }
        .reason(),
        None
    );
}

#[test]
fn a_page_s_guard_is_its_tickets_or_for_a_plan_the_checkout_being_busy() {
    let env = TempSpace::new();
    plan(&env, "doing");
    let space = env.spaces().default_space().clone();

    assert_eq!(space.guard_of(&path(2), &[]), Some(waits("TICK-001")));
    assert_eq!(space.guard_of(PLAN, &[]), Some(busy("TICK-001")));
    assert_eq!(space.guard_of(&path(5), &[]), None, "done: free");
    env.put("idea.md", "# Idea\n");
    assert_eq!(space.guard_of("idea.md", &[]), None);
}

fn board(env: &TempSpace, activity: &[Activity]) -> PageBoard {
    let notes = env.spaces().get(None).unwrap().clone();
    notes
        .page_board_guarded(
            &BoardFilter::default(),
            "2026-01-16".parse::<Date>().unwrap(),
            &Default::default(),
            activity,
        )
        .unwrap()
}

fn card<'a>(b: &'a PageBoard, path: &str) -> &'a PageCard {
    b.todo
        .iter()
        .chain(&b.in_progress)
        .find_map(|c| match c {
            BoardCard::Page(p) if p.path == path => Some(p.as_ref()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no card {path}"))
}

#[test]
fn the_board_offers_no_build_while_a_ticket_is_in_progress_and_says_why() {
    let env = TempSpace::new();
    plan(&env, "todo");
    let free = board(&env, &[]);
    assert!(
        card(&free, PLAN).run.is_some(),
        "the plan builds its next ticket"
    );

    let b = board(&env, &[working(&env, 4, ActivityState::Working)]);
    let plan = card(&b, PLAN);
    assert_eq!(plan.run, None);
    assert_eq!(plan.guard.as_deref(), Some(&busy("TICK-004")));
    let mut rolled: Vec<(String, Option<Guard>)> = plan
        .tickets
        .as_ref()
        .unwrap()
        .tickets
        .iter()
        .map(|t| (t.id.clone(), t.guard.clone()))
        .collect();
    rolled.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        rolled,
        [
            ("TICK-001".to_string(), Some(busy("TICK-004"))),
            ("TICK-002".to_string(), Some(busy("TICK-004"))),
            ("TICK-003".to_string(), Some(busy("TICK-004"))),
            (
                "TICK-004".to_string(),
                Some(Guard::InProgress {
                    id: "TICK-004".into(),
                    activity: Some(ActivityState::Working),
                    on: None,
                })
            ),
            ("TICK-005".to_string(), None),
        ]
    );
}

#[test]
fn a_doing_ticket_shown_on_its_own_has_no_build_but_its_guard() {
    let env = TempSpace::new();
    plan(&env, "doing");
    let b = board(&env, &[]);
    // A Doing ticket is shown as its own card (the Board rule).
    let doing = card(&b, &path(1));
    assert_eq!(doing.run, None);
    assert_eq!(
        doing.guard.as_deref(),
        Some(&Guard::InProgress {
            id: "TICK-001".into(),
            activity: None,
            on: None,
        })
    );
}

#[test]
fn a_guard_serializes_with_its_reason() {
    assert_eq!(
        serde_json::to_value(waits("TICK-001")).unwrap(),
        serde_json::json!({ "kind": "waits-for", "id": "TICK-001", "reason": "waits for TICK-001 (building)" })
    );
    assert_eq!(
        serde_json::to_value(Guard::InProgress {
            id: "TICK-004".into(),
            activity: Some(ActivityState::Working),
            on: None,
        })
        .unwrap(),
        serde_json::json!({ "kind": "in-progress", "activity": "working", "id": "TICK-004", "reason": null })
    );
}

#[test]
fn an_agent_on_the_plan_builds_its_next_ticket() {
    // A build started from the plan card works on plan.md: until its skill
    // moves a ticket to Doing, the plan's next ticket is the one in progress.
    let env = TempSpace::new();
    plan(&env, "todo");
    let space = env.spaces().default_space().clone();
    let on_plan = Activity {
        page: PLAN.into(),
        ..working(&env, 1, ActivityState::Working)
    };

    let guards = space
        .plan_guards(PLAN, std::slice::from_ref(&on_plan))
        .unwrap();
    assert_eq!(
        guards.get(&path(1)),
        Some(&Guard::InProgress {
            id: "TICK-001".into(),
            activity: Some(ActivityState::Working),
            on: None,
        })
    );
    assert_eq!(guards.get(&path(2)), Some(&waits("TICK-001")));
    assert_eq!(guards.get(&path(4)), Some(&busy("TICK-001")));
    assert_eq!(space.guard_of(PLAN, &[on_plan]), Some(busy("TICK-001")));
}

#[test]
fn today_offers_no_build_on_a_ticket_in_progress_but_says_what_it_is_doing() {
    let env = TempSpace::new();
    plan(&env, "doing");
    let day = "2026-01-16".parse::<Date>().unwrap();
    let doing = |activity: &[Activity]| -> PageCard {
        let today = env.spaces().today_guarded(day, activity).unwrap();
        today[0]
            .pages_in_progress
            .iter()
            .find(|c| c.path == path(1))
            .cloned()
            .expect("TICK-001 is in Doing")
    };

    let working_on = doing(&[working(&env, 1, ActivityState::Working)]);
    assert_eq!(working_on.run, None);
    assert_eq!(
        working_on.guard.as_deref(),
        Some(&Guard::InProgress {
            id: "TICK-001".into(),
            activity: Some(ActivityState::Working),
            on: None,
        })
    );
    // Doing with no agent heard: still in progress (Build anyway's case).
    let stuck = doing(&[]);
    assert_eq!(stuck.run, None);
    assert_eq!(
        stuck.guard.as_deref(),
        Some(&Guard::InProgress {
            id: "TICK-001".into(),
            activity: None,
            on: None,
        })
    );
}
