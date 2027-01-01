//! Approving a code review ("Approve" in
//! `docs/space-format/code-reviews.md`), on temp Spaces.

mod support;

use slate_core::claude::SwCommand;
use slate_core::code_review::{ReviewEdit, ReviewRange, Seen};
use slate_core::page_cards::{Column, PageCard};
use slate_core::pages::Author;
use slate_core::spaces::Space;
use support::{TempSpace, block, page_of};

const PLAN: &str = "projects/aeris/plans/2026-01-14-auth/plan.md";
const TICKET: &str = "projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md";
const SMALL: &str = "projects/aeris/plans/2026-01-15-typo/plan.md";
const BASE: &str = "3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c";
const HEAD: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";

/// The format doc's ticket, the last open one of its plan, and a small
/// plan, both built and waiting for their code review.
fn space() -> TempSpace {
    let env = TempSpace::new();
    env.put(
        "_config.md",
        "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/aeris | aeris | on |\n",
    );
    env.put(
        PLAN,
        "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Auth\n",
    );
    assert_eq!(page_of("code-review-approved"), TICKET);
    env.put(TICKET, &block("code-review-approved", "Before"));
    env.put(SMALL, &small("awaiting-you", ""));
    env
}

fn small(status: &str, done: &str) -> String {
    format!(
        "---\ntype: plan\nsize: small\nstage: grilled\nstatus: {status}\nreview_base: {BASE}\nreview_head: {HEAD}\n{done}---\n# Fix the typo\n"
    )
}

fn notes(env: &TempSpace) -> Space {
    env.spaces().default_space().clone()
}

fn seen(base: &str, head: &str, comments: &[&str]) -> Seen {
    Seen {
        range: ReviewRange {
            base: Some(base.to_string()),
            head: head.to_string(),
        },
        comments: comments.iter().map(|c| c.to_string()).collect(),
    }
}

fn approve(env: &TempSpace, path: &str, seen: &Seen) -> Result<PageCard, String> {
    notes(env)
        .approve_code_review(path, seen, Author::User, "2026-01-16".parse().unwrap())
        .map(|e| e.card)
        .map_err(|e| e.to_string())
}

/// Comments on the whole change; the id of the last one.
fn comment(env: &TempSpace, text: &str) -> String {
    let edit = ReviewEdit::Comment {
        location: None,
        quote: None,
        at: HEAD.to_string(),
        text: text.to_string(),
    };
    let edited = notes(env)
        .edit_code_review(TICKET, &edit, Author::User, "2026-01-16".parse().unwrap())
        .unwrap();
    edited.page.comments.last().unwrap().id.clone()
}

fn card(env: &TempSpace, path: &str) -> PageCard {
    let cards = notes(env).linked_page_cards().unwrap();
    cards.into_iter().find(|c| c.path == path).unwrap()
}

#[test]
fn approve_moves_the_ticket_or_small_plan_to_done_and_touches_nothing_else() {
    let env = space();

    let ticket = approve(&env, TICKET, &seen(BASE, HEAD, &[])).unwrap();
    assert_eq!(ticket.column, Column::Done);
    assert_eq!(
        env.contents(TICKET),
        block("code-review-approved", "After (approved")
    );
    assert_eq!(notes(&env).code_reviews().unwrap().len(), 1);

    approve(&env, SMALL, &seen(BASE, HEAD, &[])).unwrap();
    assert_eq!(
        env.contents(SMALL),
        small("done", "done: 2026-01-16\nsince: 2026-01-16\n")
    );
    assert!(notes(&env).code_reviews().unwrap().is_empty());
}

/// Approving the last ticket leaves the plan to its fulfilment check, which
/// Build on the plan runs: the Board offers it.
#[test]
fn a_plan_whose_last_ticket_is_approved_offers_build() {
    let env = space();
    approve(&env, TICKET, &seen(BASE, HEAD, &[])).unwrap();

    let plan = card(&env, PLAN);
    assert_eq!(plan.column, Column::Doing);
    assert_eq!(plan.run, Some(SwCommand::Build));
}

#[test]
fn a_blocking_comment_is_approved_over_only_when_it_was_shown() {
    let env = space();
    comment(&env, "NBD: shorter?");
    let why = comment(&env, "Why?");
    let unseen = "not approved: an open comment came in that you hadn't seen. Look at it, then approve again";

    let error = approve(&env, TICKET, &seen(BASE, HEAD, &[])).unwrap_err();
    assert_eq!(error, unseen);
    // The same words twice are two comments.
    comment(&env, "Why?");
    let error = approve(&env, TICKET, &seen(BASE, HEAD, &[&why])).unwrap_err();
    assert_eq!(error, unseen);
    assert_eq!(
        env.contents(TICKET),
        block("code-review-approved", "Before")
    );

    // A comment is the same one after others moved its line.
    let hash = why.split_once(':').unwrap().1;
    let moved = format!("99:{hash}");
    approve(&env, TICKET, &seen(BASE, HEAD, &[&moved, &why])).unwrap();
}

#[test]
fn only_the_commits_that_were_shown_are_approved() {
    let env = space();
    let new =
        "not approved: the build has made new commits since you opened this review. Here they are";

    let error = approve(&env, TICKET, &seen(BASE, BASE, &[])).unwrap_err();
    assert_eq!(error, new);
    let error = approve(&env, TICKET, &seen(HEAD, HEAD, &[])).unwrap_err();
    assert_eq!(error, new);

    let waits = |path: &str| format!("`{path}` isn't waiting for a code review");
    let error = approve(&env, PLAN, &seen(BASE, HEAD, &[])).unwrap_err();
    assert_eq!(error, waits(PLAN));
    env.put(SMALL, &small("doing", ""));
    let error = approve(&env, SMALL, &seen(BASE, HEAD, &[])).unwrap_err();
    assert_eq!(error, waits(SMALL));
    assert_eq!(env.contents(SMALL), small("doing", ""));
}
