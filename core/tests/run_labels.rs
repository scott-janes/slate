//! The run buttons' labels: the Page's next step from the same mapping as
//! Copy for Claude (`Space::for_claude`), so the WRITE header's button, the
//! Board card's run icon, the palette and the keys agree. Spaces in temp
//! dirs.

mod support;

use slate_core::agents::{AgentKind, RunMode};
use slate_core::page_cards::PageCard;
use support::TempSpace;

fn label(space: &TempSpace, path: &str, agent: AgentKind) -> Result<String, String> {
    space
        .spaces()
        .get(None)
        .unwrap()
        .next_step(path, agent)
        .map(|s| s.label)
        .map_err(|e| e.to_string())
}

fn pages() -> TempSpace {
    let space = TempSpace::new();
    space.put(
        "plans/v1/plan.md",
        "---\ntype: plan\nstate: draft\n---\n# V1\n",
    );
    space.put(
        "plans/v2/plan.md",
        "---\ntype: plan\nstate: grilled\n---\n# V2\n",
    );
    space.put(
        "plans/v3/plan.md",
        "---\ntype: plan\nstate: ready\n---\n# V3\n",
    );
    space.put(
        "plans/v2/spec/spec.md",
        "---\ntype: spec\nstate: ready\n---\n# Spec\n",
    );
    space.put(
        "plans/v3/tickets/TICK-021-board.md",
        "---\ntype: ticket\nid: TICK-021\nstate: todo\n---\n# Board\n",
    );
    space.put(
        "plans/v1/grill/round-01.md",
        "---\ntype: grill-round\nstatus: answered\n---\n# Grill\n\n* [x] **Q1**\n  * answer: a\n",
    );
    space.put("inbox/idea.md", "# Idea\n");
    space.put(
        "handoff.md",
        "---\ntype: handoff\nstatus: todo\n---\n# Handoff\n",
    );
    space.put("notes/plain.md", "# Plain\n");
    space
}

#[test]
fn the_button_label_is_the_next_step_with_the_agent_or_the_ticket() {
    let space = pages();

    let rows = [
        ("plans/v1/plan.md", "Grill with Claude"),
        // v2 already has its spec: its tickets are next.
        ("plans/v2/plan.md", "Make tickets with Claude"),
        ("plans/v3/plan.md", "Build with Claude"),
        ("plans/v2/spec/spec.md", "Make tickets with Claude"),
        ("plans/v3/tickets/TICK-021-board.md", "Build TICK-021"),
        ("plans/v1/grill/round-01.md", "Grill with Claude"),
        ("handoff.md", "Pick up with Claude"),
        ("inbox/idea.md", "Triage with Claude"),
    ];

    for (path, want) in rows {
        assert_eq!(
            label(&space, path, AgentKind::Claude).unwrap(),
            want,
            "{path}"
        );
    }
    assert_eq!(
        label(&space, "plans/v1/plan.md", AgentKind::OpenCode).unwrap(),
        "Grill with OpenCode"
    );
}

#[test]
fn the_next_step_carries_the_copy_for_claude_command_and_the_run_mode() {
    let space = pages();
    let spaces = space.spaces();
    let s = spaces.get(None).unwrap();

    let ticket = s
        .next_step("plans/v3/tickets/TICK-021-board.md", AgentKind::Claude)
        .unwrap();
    let plan = s.next_step("plans/v1/plan.md", AgentKind::Claude).unwrap();

    assert_eq!(ticket.command, "build");
    assert_eq!(ticket.step, "Build");
    assert_eq!(ticket.mode, RunMode::Terminal);
    assert_eq!(
        ticket.copy,
        s.for_claude("plans/v3/tickets/TICK-021-board.md")
            .unwrap()
            .to_string()
    );
    assert_eq!(
        (plan.step.as_str(), plan.mode),
        ("Grill", RunMode::Headless)
    );
}

/// Headless OpenCode can't be held to slate's tools (its `run` has no
/// permission flags), so its runs open in a terminal by default.
#[test]
fn opencodes_runs_open_in_a_terminal_by_default() {
    let space = pages();
    let spaces = space.spaces();
    let s = spaces.get(None).unwrap();

    let plan = s
        .next_step("plans/v1/plan.md", AgentKind::OpenCode)
        .unwrap();

    assert_eq!(
        (plan.step.as_str(), plan.mode),
        ("Grill", RunMode::Terminal)
    );
}

#[test]
fn a_small_grilled_plans_card_says_build() {
    let space = pages();
    space.put(
        "plans/v5/plan.md",
        "---\ntype: plan\nstate: grilled\nsize: small\n---\n# V5\n",
    );

    assert_eq!(
        label(&space, "plans/v5/plan.md", AgentKind::Claude).unwrap(),
        "Build with Claude"
    );
    let spaces = space.spaces();
    let card = spaces
        .get(None)
        .unwrap()
        .linked_page_cards()
        .unwrap()
        .into_iter()
        .find(|c| c.path == "plans/v5/plan.md")
        .unwrap();
    assert_eq!(serde_json::to_value(&card).unwrap()["page"]["run"], "Build");
}

/// The Board's labelled button names the ticket: "Build TICK-021".
#[test]
fn a_ticket_cards_run_label_names_the_ticket() {
    let space = pages();
    let spaces = space.spaces();
    let card = spaces
        .get(None)
        .unwrap()
        .linked_page_cards()
        .unwrap()
        .into_iter()
        .find(|c| c.path == "plans/v3/tickets/TICK-021-board.md")
        .unwrap();

    let json = serde_json::to_value(&card).unwrap();

    assert_eq!(json["page"]["run"], "Build TICK-021");
}

#[test]
fn a_page_with_no_next_step_has_no_label() {
    let space = pages();
    space.put(
        "plans/v4/plan.md",
        "---\ntype: plan\nstate: done\n---\n# V4\n",
    );

    assert!(label(&space, "notes/plain.md", AgentKind::Claude).is_err());
    assert!(label(&space, "plans/v4/plan.md", AgentKind::Claude).is_err());
}

#[test]
fn board_cards_whose_next_step_is_an_agents_carry_its_run_label() {
    let space = pages();
    space.put(
        "plans/v3/tickets/TICK-022-done.md",
        "---\ntype: ticket\nid: TICK-022\nstate: done\ndone: 2026-12-24\n---\n# Done\n",
    );
    space.put(
        "plans/v3/tickets/TICK-023-review.md",
        "---\ntype: ticket\nid: TICK-023\nstatus: awaiting-you\n---\n# Review\n",
    );
    space.put(
        "projects/slate/plans/insights/plan.md",
        "---\ntype: plan\nstatus: todo\nstage: needs-triage\n---\n# Insights\n",
    );
    let spaces = space.spaces();
    let s = spaces.get(None).unwrap();

    let cards = s
        .linked_page_cards()
        .unwrap()
        .into_iter()
        .map(|c: PageCard| {
            (
                c.path.clone(),
                c.run.map(|r| r.label().to_string()),
                c.action.map(|a| a.label),
            )
        })
        .collect::<Vec<_>>();
    let of = |path: &str| {
        cards
            .iter()
            .find(|(p, _, _)| p == path)
            .map(|(_, r, a)| (r.as_deref().map(str::to_string), a.clone()))
            .unwrap()
    };

    assert_eq!(
        of("plans/v1/plan.md"),
        (None, Some("Review plan".to_string())),
        "a draft plan is Awaiting you: yours to review"
    );
    assert_eq!(
        of("plans/v2/plan.md").0,
        None,
        "a plan whose spec has its own open card leaves Make tickets to it"
    );
    assert_eq!(
        of("plans/v2/spec/spec.md").0.as_deref(),
        Some("Make tickets")
    );
    assert_eq!(
        of("plans/v3/tickets/TICK-021-board.md").0.as_deref(),
        Some("Build")
    );
    assert_eq!(of("plans/v3/tickets/TICK-022-done.md").0, None, "Done");
    assert_eq!(
        of("plans/v3/tickets/TICK-023-review.md"),
        (None, Some("Review TICK-023".to_string())),
        "an Awaiting you card keeps its human action"
    );
    assert_eq!(
        of("projects/slate/plans/insights/plan.md").0.as_deref(),
        Some("Triage"),
        "a plan waiting on triage outside the inbox"
    );
    assert_eq!(
        of("plans/v1/grill/round-01.md").0,
        None,
        "a grill round goes on with Send answers"
    );
}

#[test]
fn a_page_cards_run_label_serialises_with_its_page_fields() {
    let space = pages();
    let spaces = space.spaces();
    let s = spaces.get(None).unwrap();
    let card = s
        .linked_page_cards()
        .unwrap()
        .into_iter()
        .find(|c| c.path == "plans/v2/spec/spec.md")
        .unwrap();

    let json = serde_json::to_value(&card).unwrap();

    assert_eq!(json["page"]["run"], "Make tickets");
}

/// A plan card's Build names the ticket it will run: its first ready one
/// (in To do, waiting on nothing open).
#[test]
fn a_plan_cards_build_names_its_next_ticket() {
    let space = TempSpace::new();
    space.put(
        "plans/v9/plan.md",
        "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# V9\n",
    );
    space.put(
        "plans/v9/tickets/TICK-001-a.md",
        "---\ntype: ticket\nstatus: done\n---\n# TICK-001: A\n",
    );
    space.put(
        "plans/v9/tickets/TICK-002-b.md",
        "---\ntype: ticket\nstatus: todo\nblocked_by: [TICK-001]\n---\n# TICK-002: B\n",
    );
    space.put(
        "plans/v9/tickets/TICK-003-c.md",
        "---\ntype: ticket\nstatus: todo\nblocked_by: [TICK-002]\n---\n# TICK-003: C\n",
    );
    let spaces = space.spaces();
    let card = spaces
        .get(None)
        .unwrap()
        .linked_page_cards()
        .unwrap()
        .into_iter()
        .find(|c| c.path == "plans/v9/plan.md")
        .unwrap();

    assert_eq!(
        serde_json::to_value(&card).unwrap()["page"]["run"],
        "Build TICK-002"
    );
}

/// The ticket named is the lowest-numbered ready one, whatever its
/// priority: the build takes ready tickets in order.
#[test]
fn a_plan_cards_build_names_the_lowest_numbered_ready_ticket() {
    let space = TempSpace::new();
    space.put(
        "plans/v8/plan.md",
        "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# V8\n",
    );
    space.put(
        "plans/v8/tickets/TICK-002-b.md",
        "---\ntype: ticket\nstatus: todo\n---\n# TICK-002: B\n",
    );
    space.put(
        "plans/v8/tickets/TICK-005-e.md",
        "---\ntype: ticket\nstatus: todo\npriority: 1\n---\n# TICK-005: E\n",
    );
    let spaces = space.spaces();
    let card = spaces
        .get(None)
        .unwrap()
        .linked_page_cards()
        .unwrap()
        .into_iter()
        .find(|c| c.path == "plans/v8/plan.md")
        .unwrap();

    assert_eq!(
        serde_json::to_value(&card).unwrap()["page"]["run"],
        "Build TICK-002"
    );
}

/// Make tickets is offered once: on the spec's card while the spec is open
/// (Awaiting you or To do), on the plan's card only when no open spec card
/// carries it.
#[test]
fn make_tickets_is_on_the_spec_card_not_also_its_plans() {
    let space = TempSpace::new();
    space.put(
        "plans/a/plan.md",
        "---\ntype: plan\nstatus: todo\nstage: specced\n---\n# A\n",
    );
    space.put(
        "plans/a/spec/SPEC-001.md",
        "---\ntype: spec\nstatus: todo\nstage: ready\n---\n# SPEC-001\n",
    );
    space.put(
        "plans/b/plan.md",
        "---\ntype: plan\nstatus: todo\nstage: grilled\n---\n# B\n",
    );
    space.put(
        "plans/b/spec/SPEC-001.md",
        "---\ntype: spec\nstatus: awaiting-you\nstage: draft\n---\n# SPEC-001\n",
    );
    space.put(
        "plans/c/plan.md",
        "---\ntype: plan\nstatus: todo\nstage: specced\n---\n# C\n",
    );
    space.put(
        "plans/c/spec/SPEC-001.md",
        "---\ntype: spec\nstatus: done\nstage: ready\ndone: 2025-01-01\n---\n# SPEC-001\n",
    );
    let spaces = space.spaces();
    let s = spaces.get(None).unwrap();
    let cards = s.linked_page_cards().unwrap();
    let run = |path: &str| {
        cards
            .iter()
            .find(|c| c.path == path)
            .unwrap()
            .run
            .map(|r| r.label().to_string())
    };

    assert_eq!(run("plans/a/plan.md"), None);
    assert_eq!(
        run("plans/a/spec/SPEC-001.md").as_deref(),
        Some("Make tickets")
    );
    assert_eq!(run("plans/b/plan.md"), None, "its spec waits for approval");
    assert_eq!(run("plans/b/spec/SPEC-001.md"), None);
    assert_eq!(
        run("plans/c/plan.md").as_deref(),
        Some("Make tickets"),
        "no open spec card carries it"
    );
}
