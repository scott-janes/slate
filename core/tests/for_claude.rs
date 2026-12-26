//! "Copy for Claude": the `/sw:` command for a Page, from its type (and a
//! plan's state), with the Page's absolute path. One test per row of the
//! mapping, on Spaces in temp dirs.

mod support;

use support::TempSpace;

/// The command Copy for Claude gives the Page at `path` in the default Space.
fn command(space: &TempSpace, path: &str) -> Result<String, String> {
    space
        .spaces()
        .get(None)
        .unwrap()
        .for_claude(path)
        .map(|c| c.to_string())
        .map_err(|e| e.to_string())
}

fn absolute(space: &TempSpace, path: &str) -> String {
    space.dir().join(path).display().to_string()
}

#[test]
fn a_draft_plan_is_grilled() {
    let space = TempSpace::new();
    space.put(
        "plans/v1/plan.md",
        "---\ntype: plan\nstate: draft\n---\n# V1\n",
    );

    assert_eq!(
        command(&space, "plans/v1/plan.md").unwrap(),
        format!("/sw:grill \"{}\"", absolute(&space, "plans/v1/plan.md"))
    );
}

#[test]
fn a_grilled_plan_is_specced() {
    let space = TempSpace::new();
    space.put(
        "plans/v1/plan.md",
        "---\ntype: plan\nstate: grilled\n---\n# V1\n\n## Decisions\n",
    );

    assert_eq!(
        command(&space, "plans/v1/plan.md").unwrap(),
        format!("/sw:spec \"{}\"", absolute(&space, "plans/v1/plan.md"))
    );
}

#[test]
fn a_grilled_plan_with_a_ticket_section_and_no_spec_is_built() {
    let space = TempSpace::new();
    let plan = "---\ntype: plan\nstate: grilled\n---\n# V1\n\n## Ticket\n\nENG-142\n";
    space.put("plans/v1/plan.md", plan);
    space.put("plans/v2/plan.md", plan);
    space.put("plans/v2/spec/SPEC-001-a.md", "---\ntype: spec\n---\n# A\n");

    assert_eq!(
        command(&space, "plans/v1/plan.md").unwrap(),
        format!("/sw:build \"{}\"", absolute(&space, "plans/v1/plan.md"))
    );
    assert_eq!(
        command(&space, "plans/v2/plan.md").unwrap(),
        format!("/sw:tickets \"{}\"", absolute(&space, "plans/v2/plan.md")),
        "a spec already written: its tickets are next"
    );
}

/// A grilled plan goes by what its folder already holds: tickets mean
/// Build (the run picks the next ticket), a spec with no tickets means Make
/// tickets, whatever `size:` or `## Ticket` say. The stage lagging behind
/// the folder never sends it back to Write spec.
#[test]
fn a_grilled_plan_with_tickets_is_built() {
    let space = TempSpace::new();
    let plan = "---\ntype: plan\nstatus: todo\nstage: grilled\n---\n# V1\n\n## Ticket\n\nENG-142\n";
    space.put("plans/v1/plan.md", plan);
    space.put("plans/v1/tickets/TICK-001-a.md", "# A\n");
    space.put("plans/v2/plan.md", plan);
    space.put("plans/v2/work/t.md", "---\ntype: ticket\n---\n# T\n");
    space.put(
        "plans/v3/plan.md",
        "---\ntype: plan\nstage: grilled\nsize: large\n---\n# V3\n",
    );
    space.put("plans/v3/spec/SPEC-001-a.md", "---\ntype: spec\n---\n# A\n");
    space.put(
        "plans/v3/tickets/TICK-001-a.md",
        "---\ntype: ticket\n---\n# A\n",
    );

    for plan in ["plans/v1/plan.md", "plans/v2/plan.md", "plans/v3/plan.md"] {
        assert_eq!(
            command(&space, plan).unwrap(),
            format!("/sw:build \"{}\"", absolute(&space, plan)),
            "{plan}"
        );
    }
}

#[test]
fn a_grilled_plan_with_a_spec_and_no_tickets_makes_tickets() {
    let space = TempSpace::new();
    for (plan, size) in [("v1", ""), ("v2", "size: large\n")] {
        space.put(
            &format!("plans/{plan}/plan.md"),
            &format!("---\ntype: plan\nstage: grilled\n{size}---\n# P\n\n## Decisions\n"),
        );
        space.put(
            &format!("plans/{plan}/spec/SPEC-001-a.md"),
            "---\ntype: spec\nstatus: todo\nstage: ready\n---\n# A\n",
        );
    }

    for plan in ["plans/v1/plan.md", "plans/v2/plan.md"] {
        assert_eq!(
            command(&space, plan).unwrap(),
            format!("/sw:tickets \"{}\"", absolute(&space, plan)),
            "{plan}"
        );
    }
}

/// `size:` is set by the grill: a small plan (one PR) builds straight from
/// its Decisions, a large one is specced, whatever else the plan holds.
#[test]
fn a_grilled_plans_size_picks_build_or_spec() {
    let space = TempSpace::new();
    space.put(
        "plans/small/plan.md",
        "---\ntype: plan\nstate: grilled\nsize: small\n---\n# S\n\n## Decisions\n",
    );
    space.put(
        "plans/large/plan.md",
        "---\ntype: plan\nstate: grilled\nsize: large\n---\n# L\n\n## Ticket\n\nENG-142\n",
    );

    assert_eq!(
        command(&space, "plans/small/plan.md").unwrap(),
        format!("/sw:build \"{}\"", absolute(&space, "plans/small/plan.md"))
    );
    assert_eq!(
        command(&space, "plans/large/plan.md").unwrap(),
        format!("/sw:spec \"{}\"", absolute(&space, "plans/large/plan.md")),
        "large is specced even with a ## Ticket section"
    );
}

#[test]
fn a_ready_plan_is_built() {
    let space = TempSpace::new();
    space.put(
        "plans/v1/plan.md",
        "---\ntype: plan\nstate: ready\n---\n# V1\n",
    );
    space.put(
        "plans/v1/tickets/TICK-001-a.md",
        "---\ntype: ticket\n---\n# A\n",
    );

    assert_eq!(
        command(&space, "plans/v1/plan.md").unwrap(),
        format!("/sw:build \"{}\"", absolute(&space, "plans/v1/plan.md"))
    );
}

/// A specced plan with no tickets yet makes them first; it builds once
/// the plan folder has tickets.
#[test]
fn a_specced_plan_without_tickets_makes_tickets() {
    let space = TempSpace::new();
    space.put(
        "plans/v1/plan.md",
        "---\ntype: plan\nstatus: todo\nstage: specced\n---\n# V1\n",
    );
    space.put(
        "plans/v1/spec/SPEC-001-a.md",
        "---\ntype: spec\nstatus: todo\nstage: ready\n---\n# A\n",
    );

    assert_eq!(
        command(&space, "plans/v1/plan.md").unwrap(),
        format!("/sw:tickets \"{}\"", absolute(&space, "plans/v1/plan.md"))
    );
}

#[test]
fn a_moved_or_done_plan_has_nothing_left_to_do() {
    let space = TempSpace::new();
    space.put(
        "plans/v1/plan.md",
        "---\ntype: plan\nstate: done\n---\n# V1\n",
    );
    space.put(
        "plans/v2/plan.md",
        "---\ntype: plan\nstate: moved\n---\n# V2\n",
    );

    assert_eq!(
        command(&space, "plans/v1/plan.md").unwrap_err(),
        "`plans/v1/plan.md` is a done plan: nothing is left for Claude to do with it"
    );
    assert_eq!(
        command(&space, "plans/v2/plan.md").unwrap_err(),
        "`plans/v2/plan.md` is a moved plan: nothing is left for Claude to do with it"
    );
}

#[test]
fn a_plans_state_may_be_written_as_status() {
    let space = TempSpace::new();
    space.put(
        "plans/v1/plan.md",
        "---\ntype: plan\nstatus: draft\n---\n# V1\n",
    );

    assert!(
        command(&space, "plans/v1/plan.md")
            .unwrap()
            .starts_with("/sw:grill ")
    );
}

#[test]
fn a_grill_round_is_grilled() {
    let space = TempSpace::new();
    space.put(
        "plans/v1/grill/round-01.md",
        "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill\n",
    );

    assert_eq!(
        command(&space, "plans/v1/grill/round-01.md").unwrap(),
        format!(
            "/sw:grill \"{}\"",
            absolute(&space, "plans/v1/grill/round-01.md")
        )
    );
}

#[test]
fn a_spec_is_ticketed() {
    let space = TempSpace::new();
    space.put("plans/v1/spec/SPEC-001-a.md", "---\ntype: spec\n---\n# A\n");

    assert_eq!(
        command(&space, "plans/v1/spec/SPEC-001-a.md").unwrap(),
        format!(
            "/sw:tickets \"{}\"",
            absolute(&space, "plans/v1/spec/SPEC-001-a.md")
        )
    );
}

/// A spec whose plan already has tickets has been ticketed: Make tickets
/// again would duplicate them, so it has no step of its own (its plan's
/// card offers Build).
#[test]
fn a_spec_whose_plan_has_tickets_has_no_step() {
    let space = TempSpace::new();
    space.put(
        "plans/v1/plan.md",
        "---\ntype: plan\nstage: specced\n---\n# V1\n",
    );
    space.put(
        "plans/v1/spec/SPEC-001-a.md",
        "---\ntype: spec\nstatus: todo\nstage: ready\n---\n# A\n",
    );
    space.put(
        "plans/v1/tickets/TICK-001-a.md",
        "---\ntype: ticket\nstatus: todo\n---\n# A\n",
    );

    assert_eq!(
        command(&space, "plans/v1/spec/SPEC-001-a.md").unwrap_err(),
        "`plans/v1/spec/SPEC-001-a.md` already has tickets: Build its plan, `plans/v1/plan.md`"
    );
}

#[test]
fn a_ticket_is_built() {
    let space = TempSpace::new();
    space.put(
        "plans/v1/tickets/TICK-001-a.md",
        "---\ntype: ticket\nstate: todo\n---\n# A\n",
    );

    assert_eq!(
        command(&space, "plans/v1/tickets/TICK-001-a.md").unwrap(),
        format!(
            "/sw:build \"{}\"",
            absolute(&space, "plans/v1/tickets/TICK-001-a.md")
        )
    );
}

#[test]
fn a_handoff_is_picked_up() {
    let space = TempSpace::new();
    space.put(
        "handoffs/2026-12-24-1500.md",
        "---\ntype: handoff\n---\n# H\n",
    );

    assert_eq!(
        command(&space, "handoffs/2026-12-24-1500.md").unwrap(),
        format!(
            "/sw:pickup \"{}\"",
            absolute(&space, "handoffs/2026-12-24-1500.md")
        )
    );
}

#[test]
fn an_inbox_page_is_triaged() {
    let space = TempSpace::new();
    space.put("inbox/idea.md", "# Idea\n");
    space.put(
        "Inbox/bug.md",
        "---\ntype: note\nstate: needs-triage\n---\n# Bug\n",
    );
    space.put(
        "inbox/auth.md",
        "---\ntype: plan\nstate: needs-triage\n---\n# Auth\n",
    );

    for path in ["inbox/idea.md", "Inbox/bug.md", "inbox/auth.md"] {
        assert_eq!(
            command(&space, path).unwrap(),
            format!("/sw:triage \"{}\"", absolute(&space, path)),
            "{path}"
        );
    }
}

#[test]
fn a_plan_still_waiting_on_triage_is_triaged_wherever_it_lives() {
    let space = TempSpace::new();
    space.put(
        "projects/slate/plans/insights/plan.md",
        "---\ntype: plan\nstatus: todo\nstage: needs-triage\n---\n# Insights\n",
    );
    space.put(
        "projects/slate/plans/older/plan.md",
        "---\ntype: plan\nstate: inbox\n---\n# Older\n",
    );

    for path in [
        "projects/slate/plans/insights/plan.md",
        "projects/slate/plans/older/plan.md",
    ] {
        assert_eq!(
            command(&space, path).unwrap(),
            format!("/sw:triage \"{}\"", absolute(&space, path)),
            "{path}"
        );
    }
}

#[test]
fn a_proposed_plan_is_grilled() {
    let space = TempSpace::new();
    space.put(
        "projects/slate/plans/p/plan.md",
        "---\ntype: plan\nstatus: todo\nstage: proposed\n---\n# P\n",
    );

    assert!(
        command(&space, "projects/slate/plans/p/plan.md")
            .unwrap()
            .starts_with("/sw:grill ")
    );
}

#[test]
fn a_draft_plan_in_the_inbox_is_grilled_as_todays_g_does() {
    let space = TempSpace::new();
    space.put(
        "inbox/auth.md",
        "---\ntype: plan\nstate: draft\n---\n# Auth\n",
    );

    assert!(
        command(&space, "inbox/auth.md")
            .unwrap()
            .starts_with("/sw:grill ")
    );
}

#[test]
fn a_page_with_no_command_says_what_copy_for_claude_knows() {
    let space = TempSpace::new();
    space.put("notes/idea.md", "# Idea\n");
    space.put("retros/r.md", "---\ntype: retro\n---\n# R\n");

    assert_eq!(
        command(&space, "notes/idea.md").unwrap_err(),
        "Copy for Claude has no `/sw:` command for `notes/idea.md` (no `type:`); it knows draft, grilled and \
         ready plans, grill rounds, specs, tickets, handoffs and Inbox Pages"
    );
    assert_eq!(
        command(&space, "retros/r.md").unwrap_err(),
        "Copy for Claude has no `/sw:` command for `retros/r.md` (`type: retro`); it knows draft, \
         grilled and ready plans, grill rounds, specs, tickets, handoffs and Inbox Pages"
    );
    assert_eq!(
        command(&space, "nope.md").unwrap_err(),
        "no Page `nope.md` in Space `notes`"
    );
}
