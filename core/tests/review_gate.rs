//! The review gate (TICK-008): a spec or ticket with a change REVIEW still
//! lists as pending can't be built or ticketed until it is reviewed. Its
//! Board card has a blocked-run reason instead of a run step, and the
//! decision table refuses it, unless its project's `_config.md` row says
//! `Review gate: off`. Real git in temp repos.

mod support;

use std::path::Path;
use std::process::Command;

use slate_core::claude::ForClaudeError;
use slate_core::history::By;
use slate_core::page_cards::PageCard;
use slate_core::review::Review;
use support::TempSpace;

/// Runs git in `dir` as the tester, its commits dated a month ago.
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .env("GIT_AUTHOR_DATE", "@1000000000 +0000")
        .env("GIT_COMMITTER_DATE", "@1000000000 +0000")
        .args(["-c", "user.name=Tester", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn now() -> i64 {
    slate_core::history::now().as_secs() as i64 + 5
}

const TICKET: &str = "projects/app/plans/p/tickets/TICK-001-board.md";

/// A Space with project `app` (its `_config.md` row's Review gate set to
/// `gate`), a specced plan and its ticket, committed by the tester; then
/// Claude's change to the ticket.
fn claude_wrote_the_ticket(gate: &str) -> TempSpace {
    let env = TempSpace::new();
    git(&env.dir(), &["init", "--quiet"]);
    env.put(
        "_config.md",
        &format!(
            "# Project map\n\n| Repo path | Slug | Base branch | Flow | Review gate |\n|---|---|---|---|---|\n| ~/git/app | app | main | trunk | {gate} |\n"
        ),
    );
    env.put(
        "projects/app/plans/p/plan.md",
        "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# P\n",
    );
    env.put(
        TICKET,
        "---\ntype: ticket\nid: TICK-001\nstatus: todo\n---\n# TICK-001: Board\n",
    );
    git(&env.dir(), &["add", "-A"]);
    git(&env.dir(), &["commit", "--quiet", "-m", "Start"]);
    env.put(
        TICKET,
        "---\ntype: ticket\nid: TICK-001\nstatus: todo\n---\n# TICK-001: Board\n\nWhat Claude wrote.\n",
    );
    env.spaces()
        .default_space()
        .commit_pages(&[TICKET.to_string()], By::Claude)
        .unwrap();
    env
}

/// The ticket's card: its run step and its blocked-run reason.
fn ticket_card(env: &TempSpace) -> (Option<String>, Option<String>) {
    let spaces = env.spaces();
    let space = spaces.default_space();
    let gated = space.review_gate(&env.config(), now(), &[]);
    let card: PageCard = space
        .linked_page_cards_gated(&gated)
        .unwrap()
        .into_iter()
        .find(|c| c.path == TICKET)
        .unwrap();
    (
        card.run.map(|r| r.label().to_string()),
        card.blocked_run().map(str::to_string),
    )
}

#[test]
fn a_ticket_claude_changed_and_nobody_reviewed_cannot_be_built_yet() {
    let env = claude_wrote_the_ticket("");

    assert_eq!(
        ticket_card(&env),
        (
            None,
            Some("Review first: open it in REVIEW and accept it".to_string())
        )
    );
}

#[test]
fn once_reviewed_it_can_be_built() {
    let env = claude_wrote_the_ticket("on");
    let spaces = env.spaces();
    Review::of(&env.config(), spaces.default_space())
        .unwrap()
        .accept_file(TICKET, now(), &[])
        .unwrap();

    assert_eq!(ticket_card(&env), (Some("Build".to_string()), None));
}

#[test]
fn a_project_with_the_gate_off_is_never_gated() {
    let env = claude_wrote_the_ticket("off");

    assert_eq!(ticket_card(&env), (Some("Build".to_string()), None));
}

#[test]
fn the_decision_table_refuses_a_gated_page_too() {
    let env = claude_wrote_the_ticket("");
    let spaces = env.spaces();
    let space = spaces.default_space();
    let gated = space.review_gate(&env.config(), now(), &[]);

    let err = space.for_claude_gated(TICKET, &gated).unwrap_err();
    assert!(matches!(err, ForClaudeError::ReviewFirst { .. }), "{err:?}");
    assert!(err.to_string().contains("REVIEW"), "{err}");
    // A Page that isn't gated goes by the table as before.
    assert!(
        space
            .for_claude_gated("projects/app/plans/p/plan.md", &gated)
            .is_ok()
    );
}
