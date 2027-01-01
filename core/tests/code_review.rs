//! Which Pages wait for a code review, what their cards offer, and opening
//! one ("Code reviews" in `docs/space-format/code-reviews.md`), on temp Spaces with
//! a `_config.md` row and real git in temp repositories.

mod support;

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use slate_core::page_cards::{ActionKind, Column, PageCard, PageEdit};
use slate_core::pages::Author;
use slate_core::runner::SystemRunner;
use support::{TempSpace, example};

const PLAN: &str = "projects/app/plans/2026-01-14-auth/plan.md";
const TICKET: &str = "projects/app/plans/2026-01-14-auth/tickets/TICK-001-schema.md";
const SMALL: &str = "projects/app/plans/2026-01-15-typo/plan.md";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn map(code_review: &str) -> String {
    format!(
        "# Project map\n\n| Repo path | Slug | Base branch | Flow | Review gate | Code review |\n|---|---|---|---|---|---|\n| ~/git/app | app | main | trunk |  | {code_review} |\n"
    )
}

/// Project `app` with Code review `code_review` and, at the SHAs given, a
/// built ticket of plan Auth and a built small plan, both in Awaiting you.
fn space_with(code_review: &str, base: &str, head: &str) -> TempSpace {
    let env = TempSpace::new();
    let range = format!("review_base: {base}\nreview_head: {head}\n");
    env.put("_config.md", &map(code_review));
    env.put(PLAN, "---\ntype: plan\nstatus: doing\n---\n# Auth\n");
    env.put(
        TICKET,
        &format!("---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\n{range}---\n# TICK-001: Schema\n"),
    );
    env.put(
        "projects/app/plans/2026-01-14-auth/tickets/TICK-002-login.md",
        "---\ntype: ticket\nid: TICK-002\nstatus: awaiting-you\n---\n# TICK-002: Login\n",
    );
    env.put(
        "projects/app/plans/2026-01-14-auth/tickets/TICK-003-done.md",
        &format!("---\ntype: ticket\nid: TICK-003\nstatus: done\n{range}---\n# TICK-003: Done\n"),
    );
    env.put(
        SMALL,
        &format!("---\ntype: plan\nsize: small\nstage: grilled\nstatus: awaiting-you\n{range}---\n# Fix the typo\n"),
    );
    env
}

const BASE: &str = "1111111111111111111111111111111111111111";
const HEAD: &str = "2222222222222222222222222222222222222222";

fn card(env: &TempSpace, path: &str) -> PageCard {
    let cards = env.spaces().default_space().linked_page_cards().unwrap();
    cards.into_iter().find(|c| c.path == path).unwrap()
}

fn action(card: &PageCard) -> (ActionKind, &str) {
    let action = card.action.as_ref().unwrap();
    (action.kind, action.label.as_str())
}

#[test]
fn a_built_ticket_or_plan_awaiting_you_is_listed_under_its_plan() {
    let env = space_with("on", BASE, HEAD);

    let entries = env.spaces().default_space().code_reviews().unwrap();

    let read: Vec<_> = entries
        .iter()
        .map(|e| {
            (
                e.path.as_str(),
                e.title.as_str(),
                e.kind.as_str(),
                e.plan.as_deref(),
                e.plan_title.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                TICKET,
                "TICK-001: Schema",
                "ticket",
                Some(PLAN),
                Some("Auth")
            ),
            (
                SMALL,
                "Fix the typo",
                "plan",
                Some(SMALL),
                Some("Fix the typo")
            ),
        ]
    );
    assert_eq!(entries[0].range.base.as_deref(), Some(BASE));
    assert_eq!(entries[0].range.head, HEAD);
}

#[test]
fn nothing_is_listed_with_code_review_off_empty_or_no_column() {
    for off in ["off", "", "yes"] {
        let env = space_with(off, BASE, HEAD);
        assert!(
            env.spaces()
                .default_space()
                .code_reviews()
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            action(&card(&env, TICKET)),
            (ActionKind::Review, "Review TICK-001")
        );
        assert_eq!(
            action(&card(&env, SMALL)),
            (ActionKind::Open, "Review plan")
        );
    }
    let env = space_with("on", BASE, HEAD);
    env.put(
        "_config.md",
        "| Repo path | Slug |\n|---|---|\n| ~/git/app | app |\n",
    );
    assert!(
        env.spaces()
            .default_space()
            .code_reviews()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_cards_action_is_the_code_review() {
    let env = space_with("On", BASE, HEAD);

    assert_eq!(
        action(&card(&env, TICKET)),
        (ActionKind::CodeReview, "Review TICK-001's code")
    );
    assert_eq!(
        action(&card(&env, SMALL)),
        (ActionKind::CodeReview, "Review the code")
    );
    let json = serde_json::to_value(card(&env, TICKET)).unwrap();
    assert_eq!(json["page"]["action"]["kind"], "code-review");
    // One with no `review_head:` is reviewed as a Page.
    let login = "projects/app/plans/2026-01-14-auth/tickets/TICK-002-login.md";
    assert_eq!(
        action(&card(&env, login)),
        (ActionKind::Review, "Review TICK-002")
    );

    // Moving it says the same as the Board.
    let edit = |column| PageEdit {
        column: Some(column),
        ..PageEdit::default()
    };
    let spaces = env.spaces();
    let space = spaces.default_space();
    let today = "2026-01-16".parse().unwrap();
    let doing = space
        .set_page(TICKET, &edit(Column::Doing), Author::User, today)
        .unwrap();
    assert!(doing.card.action.is_none());
    assert_eq!(space.code_reviews().unwrap().len(), 1);
    let back = space
        .set_page(TICKET, &edit(Column::AwaitingYou), Author::User, today)
        .unwrap();
    assert_eq!(action(&back.card).0, ActionKind::CodeReview);
}

#[test]
fn the_format_docs_example_waits_for_its_code_review() {
    let env = TempSpace::new();
    for b in example("code-review-waiting") {
        if let Some(path) = b
            .label
            .strip_prefix("Page `")
            .and_then(|r| r.strip_suffix('`'))
        {
            env.put(path, &b.text);
        }
    }

    let entries = env.spaces().default_space().code_reviews().unwrap();

    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].range.base.as_deref(),
        Some("3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c")
    );
    assert_eq!(
        entries[0].range.head,
        "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678"
    );
    assert_eq!(
        action(&card(&env, &entries[0].path)),
        (ActionKind::CodeReview, "Review TICK-003's code")
    );
}

#[test]
fn opening_one_reads_what_changed_in_the_projects_repo() {
    let env = space_with("on", BASE, HEAD);
    let repo = env.home().join("git/app");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "--initial-branch=main"]);
    std::fs::write(repo.join("a.rs"), "one\n").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "--quiet", "-m", "Start"]);
    let base = git(&repo, &["rev-parse", "HEAD"]);
    std::fs::write(repo.join("a.rs"), "two\n").unwrap();
    git(&repo, &["commit", "--quiet", "-am", "TICK-001: two"]);
    let head = git(&repo, &["rev-parse", "HEAD"]);
    let open = |range: &str| {
        env.put(
            TICKET,
            &format!("---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\n{range}---\n# TICK-001: Schema\n"),
        );
        env.spaces()
            .default_space()
            .code_review(TICKET, false, &env.home(), &SystemRunner::default())
            .map_err(|e| e.to_string())
    };

    let review = open(&format!("review_base: {base}\nreview_head: {head}\n")).unwrap();
    assert_eq!(review.entry.title, "TICK-001: Schema");
    assert_eq!(review.diff.head, head);
    assert_eq!(review.diff.files.len(), 1);
    assert_eq!(review.diff.files[0].path, "a.rs");

    assert_eq!(
        open(&format!("review_head: {head}\n")).unwrap_err(),
        format!("`{TICKET}` has no `review_base:`, so there is nothing to compare")
    );
    assert_eq!(
        open(&format!("review_base: --output=x\nreview_head: {head}\n")).unwrap_err(),
        format!(
            "`review_base: --output=x` on `{TICKET}` isn't a commit's SHA (7 to 64 hex digits)"
        )
    );
    assert!(
        open(&format!("review_base: {BASE}\nreview_head: {head}\n"))
            .unwrap_err()
            .starts_with("commit 1111111 isn't in ")
    );
    assert_eq!(
        open("").unwrap_err(),
        format!("`{TICKET}` isn't waiting for a code review")
    );
    std::fs::remove_dir_all(&repo).unwrap();
    assert_eq!(
        open(&format!("review_base: {base}\nreview_head: {head}\n")).unwrap_err(),
        "the repo of project `app` isn't on this computer: set it in Settings → Agents"
    );
}

/// The review gate holds a plan while a ticket's Page has a change nobody
/// reviewed; a built ticket waiting for its code review holds it with that.
#[test]
fn the_page_of_a_ticket_waiting_for_its_code_review_holds_no_other_step() {
    let gated = |code_review: &str| -> BTreeSet<String> {
        let env = space_with(code_review, BASE, HEAD);
        git(&env.dir(), &["init", "--quiet"]);
        git(&env.dir(), &["add", "-A"]);
        git(
            &env.dir(),
            &["commit", "--quiet", "-m", "slate (claude): 5 pages"],
        );
        let now = slate_core::history::now().as_secs() as i64 + 5;
        env.spaces()
            .default_space()
            .review_gate(&env.config(), now, &[])
    };

    assert!(gated("off").contains(TICKET));
    assert!(!gated("on").contains(TICKET));
}
