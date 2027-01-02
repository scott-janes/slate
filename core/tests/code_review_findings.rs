//! Check's findings in a code review ("Check's findings" and "Check's
//! report" in `docs/space-format/code-reviews.md`): keeping and dismissing
//! them, what they never do, and the report they come from, on temp Spaces.

mod support;

use slate_core::code_review::{
    Asked, CheckReport, Comment, EditedReview, Location, ReviewEdit, ReviewPage, ReviewRange, Seen,
    Severity,
};
use slate_core::pages::Author;
use slate_core::spaces::Space;
use support::{TempSpace, block, page_of};

const TICKET: &str = "projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md";
const REVIEWS: &str = "projects/aeris/plans/2026-01-14-auth/reviews";
const PAGE: &str = "projects/aeris/plans/2026-01-14-auth/reviews/2026-01-16-tick-003-code.md";
const SMALL: &str = "projects/aeris/plans/2026-01-15-typo/plan.md";
const BASE: &str = "3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c";
const HEAD: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";
const HARD: Option<Severity> = Some(Severity::Hard);
const SOFT: Option<Severity> = Some(Severity::Soft);

/// A built ticket and a built small plan, both waiting for their code review;
/// the ticket's has `comments`.
fn space(comments: &str) -> TempSpace {
    let env = TempSpace::new();
    let range = format!("status: awaiting-you\nreview_base: {BASE}\nreview_head: {HEAD}\n");
    env.put(
        "_config.md",
        "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/aeris | aeris | on |\n",
    );
    env.put(
        "projects/aeris/plans/2026-01-14-auth/plan.md",
        "---\ntype: plan\nstatus: doing\n---\n# Auth\n",
    );
    env.put(
        TICKET,
        &format!("---\ntype: ticket\nid: TICK-003\n{range}---\n# TICK-003: Logout\n"),
    );
    env.put(
        SMALL,
        &format!("---\ntype: plan\nsize: small\n{range}---\n# Fix the typo\n"),
    );
    env.put(PAGE, &page(comments));
    env
}

fn page(comments: &str) -> String {
    format!("---\ntype: code-review\npage: {TICKET}\n---\n# Code review\n\n## Comments\n{comments}")
}

fn notes(env: &TempSpace) -> Space {
    env.spaces().default_space().clone()
}

fn edit(env: &TempSpace, edit: ReviewEdit) -> ReviewPage {
    let today = "2026-01-16".parse().unwrap();
    let EditedReview { page, .. } = notes(env)
        .edit_code_review(TICKET, &edit, Author::User, today)
        .unwrap();
    page
}

fn read(env: &TempSpace) -> Vec<Comment> {
    notes(env).code_review_page(TICKET).unwrap().comments
}

fn id(env: &TempSpace, at: usize) -> String {
    read(env)[at].id.clone()
}

fn keep(env: &TempSpace, at: usize) -> Comment {
    let id = id(env, at);
    edit(env, ReviewEdit::Keep { id }).comments.remove(at)
}

fn dismiss(env: &TempSpace, at: usize) -> Comment {
    let id = id(env, at);
    edit(env, ReviewEdit::Dismiss { id }).comments.remove(at)
}

#[test]
fn keep_and_dismiss_touch_only_their_own_lines() {
    let env = space("");
    assert_eq!(page_of("code-review-findings"), PAGE);
    env.put(PAGE, &block("code-review-findings", "Before"));
    let before = read(&env);
    assert_eq!((before[0].check, before[1].check), (HARD, SOFT));

    let kept = keep(&env, 0);
    let dismissed = dismiss(&env, 1);

    assert_eq!(env.contents(PAGE), block("code-review-findings", "After"));
    // It says the same, so what the app knew of its place still holds.
    assert_eq!((&kept.id, &kept.text), (&before[0].id, &before[0].text));
    assert_eq!(
        (kept.check, kept.blocking, kept.for_agent),
        (None, true, true)
    );
    assert!(dismissed.resolved);
    assert_eq!(dismissed.check, SOFT);

    // Decided: neither is done twice, and a comment of the user's is no finding.
    let id = kept.id;
    edit(&env, ReviewEdit::Keep { id: id.clone() });
    edit(&env, ReviewEdit::Dismiss { id });
    dismiss(&env, 1);
    keep(&env, 1);
    assert_eq!(env.contents(PAGE), block("code-review-findings", "After"));
}

#[test]
fn an_undecided_finding_never_blocks_approve_and_is_never_sent() {
    let env = space("\n- [ ] `a.rs:1` check: hard: One.\n- [ ] Check: SOFT: Two.\n");
    assert!(read(&env).iter().all(|c| !c.blocking && !c.for_agent));
    let range = ReviewRange {
        base: Some(BASE.to_string()),
        head: HEAD.to_string(),
    };
    let today = "2026-01-16".parse().unwrap();
    let asked = Asked {
        range: range.clone(),
        note: String::new(),
    };
    let sent = notes(&env).request_changes(TICKET, &asked, Author::User, today, None);
    assert_eq!(
        sent.unwrap_err().to_string(),
        "nothing to send: say what to change first, in a comment or in the note"
    );

    // Kept, it is one the user has to have seen.
    let kept = keep(&env, 0);
    let approve = |comments: Vec<String>| {
        let range = range.clone();
        notes(&env)
            .approve_code_review(TICKET, &Seen { range, comments }, Author::User, today)
            .map_err(|e| e.to_string())
    };
    assert!(approve(vec![]).unwrap_err().starts_with("not approved"));
    approve(vec![kept.id]).unwrap();
    assert!(env.contents(PAGE).contains("\n- [ ] Check: SOFT: Two.\n"));
}

#[test]
fn a_reply_keeps_a_finding() {
    let env = space("\n- [ ] `a.rs:1` check: soft: One.\n  at: a1b2c3d4\n- [ ] Mine\n");
    let (id, text) = (id(&env, 0), "Yes, please.".to_string());

    let page = edit(&env, ReviewEdit::Reply { id, text });

    assert_eq!(
        env.contents(PAGE),
        self::page("\n- [ ] `a.rs:1` One.\n  at: a1b2c3d4\n  - you: Yes, please.\n- [ ] Mine\n")
    );
    assert!(page.comments[0].for_agent);
}

#[test]
fn a_dismissed_finding_opened_again_can_be_decided_again() {
    let env = space("\n- [ ] check: soft: One.\n");
    let id = dismiss(&env, 0).id;
    let dismissed = env.contents(PAGE);
    let resolved = false;
    let page = edit(&env, ReviewEdit::Resolve { id, resolved });
    assert_eq!(page.comments[0].check, SOFT);
    assert!(!page.comments[0].for_agent);

    dismiss(&env, 0);
    assert_eq!(env.contents(PAGE), dismissed);
}

/// What a finding says is the same once it is kept, and never turns into a
/// location, a suggestion or another finding.
#[test]
fn a_kept_finding_says_what_it_said() {
    let says = [
        "`foo` is unused.",
        "`b.rs:2` has it too.",
        "NBD: a name",
        "check: soft: twice",
        "\\check: hard: odd",
        "\\`odd`",
        "- [ ] a box",
        "",
    ];
    for says in says {
        for place in ["", "`a.rs:1` "] {
            let env = space(&format!(
                "\n- [ ] {place}check: hard: {says}\n  More.\n  at: a1b2c3d4\n"
            ));
            let before = read(&env).remove(0);
            assert_eq!(before.check, HARD);
            assert_eq!(before.text, format!("{says}\nMore.").trim());

            let kept = keep(&env, 0);
            assert_eq!(
                (&kept.id, &kept.text, &kept.location),
                (&before.id, &before.text, &before.location)
            );
            assert_eq!((kept.check, kept.nit, kept.blocking), (None, false, true));
        }
    }
}

/// What the user types is theirs, whatever it starts with.
#[test]
fn a_comment_typed_like_a_finding_stays_the_users() {
    let env = space("");
    let typed = [
        "check: hard: x",
        "CHECK:soft: x\nand more",
        "\\check: hard: x",
        "\\\\check: hard: x",
        "\\NBD: x",
        "check: this",
    ];
    let located = Location {
        path: "a.rs".to_string(),
        line: Some(1),
        old: false,
    };
    for text in typed {
        for location in [None, Some(located.clone())] {
            let comment = ReviewEdit::Comment {
                location: location.clone(),
                quote: None,
                at: HEAD.to_string(),
                text: text.to_string(),
            };
            let said = edit(&env, comment).comments.pop().unwrap();
            assert_eq!((said.text.as_str(), &said.location), (text, &location));
            assert_eq!((said.check, said.nit, said.blocking), (None, false, true));
        }
    }
    // Only check's own two words are a finding's.
    let env = space("\n- [ ] check: huge: x\n- [ ] recheck: hard: x\n- [ ] hard: x\n");
    assert!(read(&env).iter().all(|c| c.check.is_none()));
}

#[test]
fn a_tickets_report_is_its_newest_and_says_what_it_counted() {
    let env = space("");
    let report = |path: &str| notes(&env).check_report(path);
    let counted = |r: CheckReport| (r.path, r.findings.map(|f| (f.hard, f.soft)));
    let put = |name: &str, keys: &str| {
        let path = format!("{REVIEWS}/{name}");
        env.put(&path, &format!("---\ntype: review\n{keys}---\n# Review\n"));
        path
    };
    assert_eq!(report(TICKET), None);

    let example = page_of("code-review-report");
    env.put(&example, &block("code-review-report", "Input"));
    assert_eq!(counted(report(TICKET).unwrap()), (example, Some((0, 2))));

    // Of another ticket, of the plan, no report.
    put("2026-01-20-a.md", "ticket: TICK-0031\nhard: 9\nsoft: 9\n");
    put("2026-01-20-b.md", "hard: 9\nsoft: 9\n");
    env.put(
        &format!("{REVIEWS}/2026-01-20-c.md"),
        "---\ntype: retro\nticket: TICK-003\n---\n",
    );
    let newer = put(
        "2026-01-17-again.md",
        "ticket: \"[[projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout]]\"\nhard: 1\nsoft: 0\n",
    );
    assert_eq!(counted(report(TICKET).unwrap()), (newer, Some((1, 0))));

    // Counts it can't read are none, not guessed from its text.
    let unread = put("2026-01-18-old.md", "ticket: tick-003\nhard: none\n");
    assert_eq!(counted(report(TICKET).unwrap()), (unread, None));
}

#[test]
fn a_small_plans_report_is_never_its_fulfilment_review() {
    let env = space("");
    let reviews = "projects/aeris/plans/2026-01-15-typo/reviews";
    let report = format!("{reviews}/2026-01-16-typo.md");
    let keys = "---\ntype: review\nplan: 2026-01-15-typo\nhard: 0\nsoft: 1\n---\n";
    env.put(&report, keys);
    env.put(&format!("{reviews}/2026-01-16-plan-fulfilment.md"), keys);

    assert_eq!(notes(&env).check_report(SMALL).unwrap().path, report);
}
