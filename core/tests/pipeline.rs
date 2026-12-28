//! A plan's pipeline, its stack and its Jira badge ("Pipeline, stack and
//! repo status" in `docs/space-format/pipeline.md`), on temp-dir Spaces.

mod support;

use slate_core::page_cards::Column;
use slate_core::pipeline::{StackTicket, StageId, StageState};
use slate_core::waves::WaveIssue;
use support::{TempSpace, example};

/// An item as (label, state, open).
type Item = (String, Option<String>, Option<usize>);
/// A stack ticket as (id, depth, branch, blocked_by, missing).
type Row<'a> = (&'a str, usize, Option<&'a str>, Vec<&'a str>, Vec<&'a str>);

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

#[test]
fn plan_pipeline() {
    let env = TempSpace::new();
    put_pages(&env, "plan-pipeline");
    let space = env.spaces().default_space().clone();

    let p = space.pipeline("plans/auth/plan.md").unwrap();
    assert_eq!(p.title, "Auth");
    assert_eq!(p.state.as_deref(), Some("grilled"));
    let read: Vec<(StageId, StageState, Vec<Item>)> = p
        .stages
        .iter()
        .map(|s| {
            (
                s.id,
                s.state,
                s.items
                    .iter()
                    .map(|i| (i.label.clone(), i.state.clone(), i.open))
                    .collect(),
            )
        })
        .collect();
    let item =
        |l: &str, s: Option<&str>, o: Option<usize>| (l.to_string(), s.map(str::to_string), o);
    assert_eq!(
        read,
        vec![
            (
                StageId::Idea,
                StageState::Done,
                vec![item("Auth", Some("grilled"), None)]
            ),
            (
                StageId::Grill,
                StageState::Done,
                vec![item("round-01", Some("answered"), Some(0))]
            ),
            (StageId::Spec, StageState::Skipped, vec![]),
            (
                StageId::Tickets,
                StageState::Active,
                vec![item("TICK-003", Some("todo"), None)]
            ),
            (
                StageId::Build,
                StageState::Active,
                vec![item("TICK-002", Some("doing"), None)]
            ),
            (
                StageId::Check,
                StageState::Active,
                vec![item("2026-01-15-milestone-1", None, Some(1))]
            ),
            (
                StageId::Done,
                StageState::Active,
                vec![item("TICK-001", Some("done"), None)]
            ),
        ]
    );
    // Each item says where its Page is, and the title it has.
    assert_eq!(
        p.stages[4].items[0].path,
        "plans/auth/tickets/TICK-002-login.md"
    );
    assert_eq!(p.stages[4].items[0].title, "TICK-002: Login");
}

#[test]
fn any_page_of_the_plan_opens_its_pipeline_and_a_page_outside_one_is_refused() {
    let env = TempSpace::new();
    put_pages(&env, "plan-pipeline");
    env.put("notes/x.md", "# X\n");
    let space = env.spaces().default_space().clone();

    let p = space
        .pipeline("plans/auth/tickets/TICK-002-login.md")
        .unwrap();
    assert_eq!(p.plan, "plans/auth/plan.md");
    assert!(space.pipeline("notes/x.md").is_err());
}

#[test]
fn a_fresh_plan_is_an_active_idea_and_everything_after_waits() {
    let env = TempSpace::new();
    env.put(
        "plans/x/plan.md",
        "---\ntype: plan\nstate: draft\n---\n# X\n",
    );
    let space = env.spaces().default_space().clone();

    let states: Vec<StageState> = space
        .pipeline("plans/x/plan.md")
        .unwrap()
        .stages
        .iter()
        .map(|s| s.state)
        .collect();
    assert_eq!(
        states,
        [
            StageState::Active,
            StageState::Waiting,
            StageState::Waiting,
            StageState::Waiting,
            StageState::Waiting,
            StageState::Waiting,
            StageState::Waiting,
        ]
    );
}

#[test]
fn an_open_round_a_draft_spec_and_a_finished_plan() {
    let env = TempSpace::new();
    env.put(
        "plans/x/plan.md",
        "---\ntype: plan\nstate: done\n---\n# X\n",
    );
    env.put(
        "plans/x/grill/round-01.md",
        "---\ntype: grill-round\n---\n# G\n\n* [ ] **Q1 — A?**\n  * answer:\n",
    );
    env.put(
        "plans/x/spec/SPEC-001.md",
        "---\ntype: spec\nstate: draft\n---\n# S\n",
    );
    env.put(
        "plans/x/tickets/TICK-001-a.md",
        "---\ntype: ticket\nstate: done\n---\n# TICK-001: A\n",
    );
    let space = env.spaces().default_space().clone();

    let p = space.pipeline("plans/x/plan.md").unwrap();
    let states: Vec<(StageId, StageState)> = p.stages.iter().map(|s| (s.id, s.state)).collect();
    assert_eq!(
        states,
        [
            (StageId::Idea, StageState::Done),
            (StageId::Grill, StageState::Active),
            (StageId::Spec, StageState::Active),
            (StageId::Tickets, StageState::Done),
            (StageId::Build, StageState::Done),
            (StageId::Check, StageState::Skipped),
            (StageId::Done, StageState::Done),
        ]
    );
    assert_eq!(p.stages[1].items[0].open, Some(1));
}

#[test]
fn plan_stack() {
    let env = TempSpace::new();
    put_pages(&env, "plan-stack");
    let space = env.spaces().default_space().clone();

    let stack = space.stack("plans/auth/plan.md").unwrap();
    let read: Vec<Row> = stack
        .iter()
        .map(|t| {
            (
                t.id.as_str(),
                t.depth,
                t.branch.as_deref(),
                t.blocked_by.iter().map(String::as_str).collect(),
                t.missing.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        read,
        vec![
            ("TICK-003", 0, Some("auth/schema"), vec![], vec!["TICK-009"]),
            ("TICK-001", 1, Some("auth/ui"), vec!["TICK-003"], vec![]),
            ("TICK-002", 0, Some("auth/docs"), vec![], vec![]),
        ]
    );
    assert_eq!(stack[1].path, "plans/auth/tickets/TICK-001-ui.md");
    assert_eq!(stack[1].title, "TICK-001: UI");
}

/// A ticket's wave as the format doc writes it: its number, `-` when done,
/// or why it has none.
fn wave_of(t: &StackTicket) -> String {
    match (&t.wave, &t.wave_issue) {
        (Some(n), _) => n.to_string(),
        (None, Some(WaveIssue::Missing(ids))) => format!("missing: {}", ids.join(", ")),
        (None, Some(WaveIssue::Cycle(ids))) => format!("cycle: {}", ids.join(", ")),
        (None, Some(WaveIssue::Waits(ids))) => format!("waits: {}", ids.join(", ")),
        (None, None) => "-".to_string(),
    }
}

#[test]
fn plan_waves() {
    let env = TempSpace::new();
    put_pages(&env, "plan-waves");
    let space = env.spaces().default_space().clone();

    let mut read: Vec<(String, String)> = space
        .stack("plans/pay/plan.md")
        .unwrap()
        .iter()
        .map(|t| (t.id.clone(), wave_of(t)))
        .collect();
    read.sort();
    let read: Vec<(&str, &str)> = read.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    assert_eq!(
        read,
        vec![
            ("TICK-001", "-"),
            ("TICK-002", "1"),
            ("TICK-003", "1"),
            ("TICK-004", "2"),
            ("TICK-005", "missing: TICK-009"),
            ("TICK-006", "cycle: TICK-006, TICK-007"),
            ("TICK-007", "cycle: TICK-006, TICK-007"),
            ("TICK-008", "waits: TICK-005"),
        ]
    );
}

#[test]
fn a_ticket_in_review_still_holds_back_the_ones_after_it() {
    // Only Done frees a blocker: Awaiting you and Doing still count as open.
    let env = TempSpace::new();
    env.put("plans/x/plan.md", "# X\n");
    env.put(
        "plans/x/tickets/TICK-001-a.md",
        "---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\n---\n# A\n",
    );
    env.put(
        "plans/x/tickets/TICK-002-b.md",
        "---\ntype: ticket\nid: TICK-002\nblocked_by: [TICK-001]\n---\n# B\n",
    );
    let space = env.spaces().default_space().clone();

    let stack = space.stack("plans/x/plan.md").unwrap();
    let waves: Vec<(&str, Option<u32>)> = stack.iter().map(|t| (t.id.as_str(), t.wave)).collect();
    assert_eq!(waves, [("TICK-001", Some(1)), ("TICK-002", Some(2))]);
}

#[test]
fn a_loop_of_blockers_still_lists_every_ticket_once() {
    let env = TempSpace::new();
    env.put("plans/x/plan.md", "# X\n");
    env.put(
        "plans/x/tickets/TICK-001-a.md",
        "---\ntype: ticket\nblocked_by: [TICK-002]\n---\n# A\n",
    );
    env.put(
        "plans/x/tickets/TICK-002-b.md",
        "---\ntype: ticket\nblocked_by: [TICK-001]\nstate: doing\n---\n# B\n",
    );
    let space = env.spaces().default_space().clone();

    let stack = space.stack("plans/x/plan.md").unwrap();
    let ids: Vec<&str> = stack.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["TICK-002", "TICK-001"]);
    assert_eq!(stack[0].state.as_deref(), Some("doing"));
    // The column the stack colours a ticket's dot by.
    assert_eq!(
        (stack[0].column, stack[1].column),
        (Column::Doing, Column::Todo)
    );
}

#[test]
fn plan_jira() {
    let env = TempSpace::new();
    put_pages(&env, "plan-jira");
    let space = env.spaces().default_space().clone();

    let jira = space.pipeline("plans/auth/plan.md").unwrap().jira.unwrap();
    assert_eq!(jira.key, "ENG-142");
    assert_eq!(jira.kind.as_deref(), Some("Story"));
    assert_eq!(
        jira.url.as_deref(),
        Some("https://acme.atlassian.net/browse/ENG-142")
    );

    // The plan's Page card carries it too, for the Board's badge.
    let card = space
        .page_cards()
        .unwrap()
        .into_iter()
        .find(|c| c.path == "plans/auth/plan.md")
        .unwrap();
    assert_eq!(card.jira.as_deref(), Some(&jira));
}

#[test]
fn a_jira_link_falls_back_to_the_first_web_link_and_a_plan_without_ticket_has_none() {
    use slate_core::format::Document;
    use slate_core::pipeline::jira_of;

    let doc = Document::parse(
        "---\nticket: ENG-7\n---\n# A\n\n## Ticket\n\nSee <https://jira.example.com/browse/ENG-7> · Bug\n\n## Decisions\n\n[x](https://elsewhere.example.com)\n",
    );
    let jira = jira_of(&doc).unwrap();
    assert_eq!(jira.kind, None);
    assert_eq!(
        jira.url.as_deref(),
        Some("https://jira.example.com/browse/ENG-7")
    );

    let none = Document::parse("---\ntype: plan\n---\n# A\n\n## Ticket\n\n[ENG-1](https://x)\n");
    assert_eq!(jira_of(&none), None);

    let no_section = Document::parse("---\nticket: ENG-9\n---\n# A\n");
    assert_eq!(jira_of(&no_section).unwrap().url, None);
}

/// One rule decides a plan's tickets ("The Board rule"): in the plan
/// folder's `tickets/` (with or without a `type:` or `status:`), or tied in
/// by `plan:`. The plan card's rollup and the pipeline count the same ones.
#[test]
fn the_plan_card_and_the_pipeline_count_the_same_tickets() {
    let env = TempSpace::new();
    put_pages(&env, "board-rule-tickets");
    let notes = env.spaces().get(None).unwrap().clone();

    let plan_card = notes
        .linked_page_cards()
        .unwrap()
        .into_iter()
        .find(|c| c.path == "plans/p/plan.md")
        .unwrap();
    let rollup = plan_card.tickets.unwrap();
    let pipeline = notes.pipeline("plans/p/plan.md").unwrap();

    assert_eq!((rollup.total, rollup.total - rollup.open), (3, 1));
    let counted = pipeline.tickets.unwrap();
    assert_eq!((counted.total, counted.done), (3, 1));
    let in_stage = |id: StageId| -> Vec<String> {
        pipeline
            .stages
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .items
            .iter()
            .map(|i| i.label.clone())
            .collect()
    };
    assert_eq!(in_stage(StageId::Tickets), ["TICK-002"]);
    assert_eq!(in_stage(StageId::Build), ["TICK-003"]);
    assert_eq!(in_stage(StageId::Done), ["TICK-001"]);
    let stack: Vec<String> = notes
        .stack("plans/p/plan.md")
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect();
    // The stack holds the same tickets (blockers first, else path order).
    assert_eq!(stack, ["TICK-003", "TICK-001", "TICK-002"]);
}

#[test]
fn a_plan_without_tickets_counts_none() {
    let env = TempSpace::new();
    env.put("plans/q/plan.md", "---\ntype: plan\n---\n# Q\n");
    let notes = env.spaces().get(None).unwrap().clone();

    assert_eq!(notes.pipeline("plans/q/plan.md").unwrap().tickets, None);
}

#[test]
fn loops_of_any_size_have_no_wave_and_a_diamond_reaches_wave_three() {
    let env = TempSpace::new();
    env.put("plans/x/plan.md", "# X\n");
    let tickets = [
        // A diamond: 1 → 2, 1 → 3, 2 + 3 → 4.
        ("TICK-001", "[]"),
        ("TICK-002", "[TICK-001]"),
        ("TICK-003", "[TICK-001]"),
        ("TICK-004", "[TICK-002, TICK-003]"),
        // A ticket waiting on itself.
        ("TICK-005", "[TICK-005]"),
        // A loop of three, one of them also naming a missing id.
        ("TICK-006", "[TICK-008, TICK-099]"),
        ("TICK-007", "[TICK-006]"),
        ("TICK-008", "[TICK-007]"),
    ];
    for (id, blocked_by) in tickets {
        env.put(
            &format!("plans/x/tickets/{id}-t.md"),
            &format!("---\ntype: ticket\nid: {id}\nblocked_by: {blocked_by}\n---\n# {id}\n"),
        );
    }
    let space = env.spaces().default_space().clone();

    let mut read: Vec<(String, String)> = space
        .stack("plans/x/plan.md")
        .unwrap()
        .iter()
        .map(|t| (t.id.clone(), wave_of(t)))
        .collect();
    read.sort();
    let read: Vec<(&str, &str)> = read.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    assert_eq!(
        read,
        vec![
            ("TICK-001", "1"),
            ("TICK-002", "2"),
            ("TICK-003", "2"),
            ("TICK-004", "3"),
            ("TICK-005", "cycle: TICK-005"),
            ("TICK-006", "cycle: TICK-006, TICK-007, TICK-008"),
            ("TICK-007", "cycle: TICK-006, TICK-007, TICK-008"),
            ("TICK-008", "cycle: TICK-006, TICK-007, TICK-008"),
        ]
    );
}
