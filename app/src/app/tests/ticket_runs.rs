//! A parallel run: every ready ticket of the plan starts at once (up to
//! max), each in its own worktree (real git in a temp repo), titled
//! terminal and session, through the fake process runner; a ticket's Done
//! starts what it unblocks; the run ends once every ticket is Done.

use std::sync::Arc;

use super::agents::{agent_env, give_repo};
use super::*;
use crate::agent::AgentRuns;
use crate::agent::fake::FakeRunner;
use slate_core::ticket_runs::TicketRunMode;

fn git(dir: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
}

fn ticket(root: &std::path::Path, n: u32, front: &str) {
    std::fs::write(
        root.join(format!("notes/plans/v1/tickets/TICK-0{n}-t.md")),
        format!("---\ntype: ticket\nid: TICK-0{n}\n{front}---\n# TICK-0{n}: T\n"),
    )
    .unwrap();
}

const PLAN: &str = "plans/v1/plan.md";
const T20: &str = "plans/v1/tickets/TICK-020-t.md";
const T21: &str = "plans/v1/tickets/TICK-021-t.md";
const T22: &str = "plans/v1/tickets/TICK-022-t.md";

/// Plan v1 in project `p` (a repo on `main`): TICK-020 and TICK-021
/// ready, TICK-022 waiting on TICK-020.
fn setup(root: &std::path::Path) -> std::path::PathBuf {
    std::fs::create_dir_all(root.join("notes/plans/v1/tickets")).unwrap();
    std::fs::write(
        root.join("notes").join(PLAN),
        "---\ntype: plan\nproject: p\n---\n# V1\n",
    )
    .unwrap();
    ticket(root, 20, "status: todo\n");
    ticket(root, 21, "status: todo\n");
    ticket(root, 22, "status: todo\nblocked_by: [TICK-020]\n");
    let repo = give_repo(root);
    git(&repo, &["init", "--quiet", "--initial-branch=main"]);
    std::fs::write(repo.join("readme"), "r").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "--quiet", "-m", "Start"]);
    repo
}

fn agent_runs(fake: &Arc<FakeRunner>) -> AgentRuns {
    AgentRuns::new(fake.clone(), Arc::new(|_| {}), Arc::new(|| 1000))
        .on(slate_core::platform::Os::Mac)
}

#[test]
fn a_parallel_run_starts_each_ready_ticket_in_its_worktree_then_what_done_unblocks() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let repo = setup(root.path());
    let fake = Arc::new(FakeRunner::default());
    let runs = agent_runs(&fake);
    let ticket_runs = TicketRuns::default();
    let start = |req| runs.run(req);

    let run = notes(&config)
        .with(|s| {
            s.ticket_run_plan(PLAN, &AgentsSettings::default(), None)
                .map_err(message)
        })
        .unwrap();
    assert_eq!(run.mode, TicketRunMode::Parallel);
    let started: Vec<_> = ticket_runs
        .start(&notes(&config), run, &env, &start)
        .unwrap()
        .into_iter()
        .map(Result::unwrap)
        .collect();

    let by_ticket: Vec<(Option<&str>, Option<&str>)> = started
        .iter()
        .map(|r| (r.ticket.as_deref(), r.worktree.as_deref()))
        .collect();
    let wt = |id: &str| {
        repo.join(".worktrees")
            .join(format!("v1-{id}"))
            .display()
            .to_string()
    };
    let (w20, w21) = (wt("TICK-020"), wt("TICK-021"));
    assert_eq!(
        by_ticket,
        vec![
            (Some(T20), Some(w20.as_str())),
            (Some(T21), Some(w21.as_str()))
        ]
    );
    // Each terminal opens in its worktree, titled with its ticket's id.
    let opened = fake
        .outputs
        .lock()
        .unwrap()
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n")
        // AppleScript doubles a Windows path's backslashes.
        .replace("\\\\", "\\");
    assert!(
        opened.contains(&w20) && opened.contains("TICK-020"),
        "{opened}"
    );
    assert!(
        opened.contains(&w21) && opened.contains("TICK-021"),
        "{opened}"
    );
    // A new session each, kept by the ticket's uid.
    assert_ne!(started[0].session, started[1].session);
    assert!(started.iter().all(|r| r.session.is_some()));
    assert_eq!(ticket_runs.active("notes"), 1);

    // Nothing changed: nothing more starts.
    assert!(
        ticket_runs
            .advance(&notes(&config), &env, &start)
            .is_empty()
    );

    // TICK-020 Done: TICK-022 (unblocked) starts in its worktree.
    ticket(root.path(), 20, "status: done\n");
    let next = ticket_runs.advance(&notes(&config), &env, &|req| {
        // The watcher's thread asks this while a start waits for a remote.
        assert_eq!(ticket_runs.active("notes"), 1);
        runs.run(req)
    });
    assert_eq!(next.len(), 1);
    let next = next[0].started().unwrap().clone();
    assert_eq!(next.ticket.as_deref(), Some(T22));
    assert_eq!(next.worktree, Some(wt("TICK-022")));

    // Every ticket Done: the run is over.
    ticket(root.path(), 21, "status: done\n");
    ticket(root.path(), 22, "status: done\nblocked_by: [TICK-020]\n");
    assert!(
        ticket_runs
            .advance(&notes(&config), &env, &start)
            .is_empty()
    );
    assert_eq!(ticket_runs.active("notes"), 0);
}

#[test]
fn a_ticket_that_fails_to_start_leaves_the_run_holding_no_slot() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    setup(root.path());
    let ticket_runs = TicketRuns::default();
    let fail = |_| Err("no terminal".to_string());

    let run = notes(&config)
        .with(|s| {
            s.ticket_run_plan(PLAN, &AgentsSettings::default(), None)
                .map_err(message)
        })
        .unwrap();
    let results = ticket_runs
        .start(&notes(&config), run, &env, &fail)
        .unwrap();
    let failed = || Err("no terminal".to_string());
    assert_eq!(results, vec![failed(), failed()]);
    assert_eq!(
        ticket_runs.active("notes"),
        0,
        "nothing started: no run kept"
    );

    // One of two starts fails: the run keeps the other, and ends once it's Done.
    let fake = Arc::new(FakeRunner::default());
    let runs = agent_runs(&fake);
    let first_fails = |req: crate::agent::RunRequest| {
        if req.page == T20 {
            Err("no terminal".to_string())
        } else {
            runs.run(req)
        }
    };
    let run = notes(&config)
        .with(|s| {
            s.ticket_run_plan(PLAN, &AgentsSettings::default(), None)
                .map_err(message)
        })
        .unwrap();
    let results = ticket_runs
        .start(&notes(&config), run, &env, &first_fails)
        .unwrap();
    assert_eq!(results[0], Err("no terminal".to_string()));
    assert_eq!(results[1].as_ref().unwrap().page, T21);
    // TICK-021 Done frees its slot; TICK-020 left the run (no retry), and
    // TICK-022 waits on it: nothing starts, but the run stays.
    ticket(root.path(), 21, "status: done\n");
    assert!(
        ticket_runs
            .advance(&notes(&config), &env, &first_fails)
            .is_empty()
    );
    assert_eq!(ticket_runs.active("notes"), 1);
    // TICK-020 built by hand to Done: the run starts TICK-022.
    ticket(root.path(), 20, "status: done\n");
    let next = ticket_runs.advance(&notes(&config), &env, &first_fails);
    assert_eq!(next.len(), 1);
    assert_eq!(next[0].started().unwrap().page, T22);
}

/// Plan v2 in project `p`: a chain TICK-030 → TICK-031 → TICK-032 (one
/// ready at a time: a continuous run).
fn chain(root: &std::path::Path) {
    std::fs::create_dir_all(root.join("notes/plans/v2/tickets")).unwrap();
    std::fs::write(
        root.join("notes/plans/v2/plan.md"),
        "---\ntype: plan\nproject: p\n---\n# V2\n",
    )
    .unwrap();
    for (n, front) in [
        (30, "status: todo\n"),
        (31, "status: todo\nblocked_by: [TICK-030]\n"),
        (32, "status: todo\nblocked_by: [TICK-031]\n"),
    ] {
        link(root, n, front);
    }
}

fn link(root: &std::path::Path, n: u32, front: &str) {
    std::fs::write(
        root.join(format!("notes/plans/v2/tickets/TICK-0{n}-t.md")),
        format!("---\ntype: ticket\nid: TICK-0{n}\n{front}---\n# TICK-0{n}: T\n"),
    )
    .unwrap();
}

const V2: &str = "plans/v2/plan.md";
const C: fn(u32) -> String = |n| format!("plans/v2/tickets/TICK-0{n}-t.md");

#[test]
fn a_continuous_run_builds_in_order_in_the_main_checkout_and_stops_at_blocked() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let repo = give_repo(root.path());
    chain(root.path());
    let fake = Arc::new(FakeRunner::default());
    let runs = agent_runs(&fake);
    let ticket_runs = TicketRuns::default();
    let start = |req| runs.run(req);

    let run = notes(&config)
        .with(|s| {
            s.ticket_run_plan(V2, &AgentsSettings::default(), None)
                .map_err(message)
        })
        .unwrap();
    assert_eq!(run.mode, TicketRunMode::Continuous);
    let first: Vec<_> = ticket_runs
        .start(&notes(&config), run, &env, &start)
        .unwrap()
        .into_iter()
        .map(Result::unwrap)
        .collect();
    // TICK-030 alone, in the repo itself (no worktree), in a session of its own.
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].page, C(30));
    assert_eq!(first[0].ticket.as_deref(), Some(C(30).as_str()));
    assert_eq!(first[0].worktree, None);
    let opened = fake
        .outputs
        .lock()
        .unwrap()
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n")
        // AppleScript doubles a Windows path's backslashes.
        .replace("\\\\", "\\");
    assert!(
        opened.contains(&repo.display().to_string()) && opened.contains("TICK-030"),
        "{opened}"
    );
    assert!(!repo.join(".worktrees").exists());

    // Its Done starts TICK-031, in a new session.
    link(root.path(), 30, "status: done\n");
    let next = ticket_runs.advance(&notes(&config), &env, &start);
    let second = next[0].started().unwrap().clone();
    assert_eq!(second.page, C(31));
    assert_ne!(second.session, first[0].session);

    // TICK-031 Blocked: the run stops, naming it; TICK-032 never starts.
    link(root.path(), 31, "status: blocked\nblocked_by: [TICK-030]\n");
    let stopped = ticket_runs.advance(&notes(&config), &env, &start);
    assert_eq!(
        stopped,
        vec![Advanced::Stopped(
            "Run stopped: TICK-031 is Blocked".to_string()
        )]
    );
    assert_eq!(ticket_runs.active("notes"), 0);
}

#[test]
fn a_continuous_run_on_the_plans_session_reuses_it_for_each_ticket() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    give_repo(root.path());
    chain(root.path());
    let fake = Arc::new(FakeRunner::default());
    let runs = agent_runs(&fake);
    let ticket_runs = TicketRuns::default();
    let start = |req| runs.run(req);

    let mut run = notes(&config)
        .with(|s| {
            s.ticket_run_plan(V2, &AgentsSettings::default(), None)
                .map_err(message)
        })
        .unwrap();
    run.session = slate_core::ticket_runs::SessionChoice::Plan;
    let first = ticket_runs
        .start(&notes(&config), run, &env, &start)
        .unwrap();
    let first = first[0].as_ref().unwrap().clone();
    assert_eq!(
        first.ticket, None,
        "the plan's session, not the ticket's own"
    );

    link(root.path(), 30, "status: done\n");
    let next = ticket_runs.advance(&notes(&config), &env, &start);
    let second = next[0].started().unwrap();
    assert_eq!(second.page, C(31));
    assert_eq!(
        second.session, first.session,
        "the plan's one session, resumed"
    );
    assert_eq!(second.worktree, None);
    let opened = fake
        .outputs
        .lock()
        .unwrap()
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n")
        // AppleScript doubles a Windows path's backslashes.
        .replace("\\\\", "\\");
    assert!(
        opened.contains("TICK-031"),
        "its terminal titled with its id: {opened}"
    );
    assert!(
        matches!(&next[0], Advanced::Started(_, text) if text == "Started TICK-031, next in order"),
        "{next:?}"
    );
}

/// Turns on Code review for project `p`, which the tickets are in.
fn reviewed(root: &std::path::Path) {
    let map = root.join("notes/_config.md");
    let text = std::fs::read_to_string(&map).unwrap();
    let text = text
        .replace("| Slug |", "| Slug | Code review |")
        .replace("|---|\n", "|---|---|\n")
        .replace("| p |", "| p | on |");
    std::fs::write(map, text).unwrap();
    for plan in ["v1", "v2"] {
        for ticket in
            std::fs::read_dir(root.join("notes/plans").join(plan).join("tickets")).unwrap()
        {
            let ticket = ticket.unwrap().path();
            let text = std::fs::read_to_string(&ticket).unwrap();
            let text = text.replace("type: ticket\n", "type: ticket\nproject: p\n");
            std::fs::write(ticket, text).unwrap();
        }
    }
}

/// The prompts of the builds that `plan`'s run starts, its tickets' paths
/// left out.
fn prompts(config: &SpacesConfig, plan: &str, env: &AgentEnv) -> Vec<String> {
    let run = notes(config)
        .with(|s| {
            s.ticket_run_plan(plan, &AgentsSettings::default(), None)
                .map_err(message)
        })
        .unwrap();
    let prompts = std::cell::RefCell::new(Vec::new());
    TicketRuns::default()
        .start(&notes(config), run, env, &|req| {
            let words = req.prompt.split('"').collect::<Vec<_>>();
            prompts.borrow_mut().push([words[0], words[2]].join("FILE"));
            Err("not started".to_string())
        })
        .unwrap();
    prompts.into_inner()
}

#[test]
fn every_way_to_build_asks_for_a_tour_where_the_code_is_reviewed() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    setup(root.path());
    chain(root.path());
    assert_eq!(prompts(&config, PLAN, &env), ["/sw:build FILE"; 2]);
    assert_eq!(prompts(&config, V2, &env), ["/sw:build FILE"]);

    reviewed(root.path());
    // Parallel, in order, one Build, and what is copied.
    assert_eq!(prompts(&config, PLAN, &env), ["/sw:build FILE tour"; 2]);
    assert_eq!(prompts(&config, V2, &env), ["/sw:build FILE tour"]);
    let one = notes(&config)
        .prepare_run(T20, None, None, RunFor::NextStep, &env)
        .unwrap();
    assert!(one.prompt.ends_with("\" tour"), "{}", one.prompt);
    for step in [None, Some("build")] {
        let copied = notes(&config).copy_for_agent(T20, step, &env).unwrap();
        assert!(
            copied.starts_with("/sw:build \"slate://notes/page/") && copied.ends_with("\" tour"),
            "{copied}"
        );
    }
}
