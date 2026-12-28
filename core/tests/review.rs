//! REVIEW: Pages changed outside slate, diffed against what you last
//! reviewed; accept and revert by hunk or file. Real git in temp repos.

mod support;

use std::path::Path;
use std::process::Command;

use slate_core::history::By;
use slate_core::review::{Review, ReviewState, Uncommitted};
use slate_core::spaces::Space;
use support::TempSpace;

/// Runs git in `dir` as the tester, its commits dated a month ago (before
/// REVIEW's window).
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .env("GIT_AUTHOR_DATE", "@1000000000 +0000")
        .env("GIT_COMMITTER_DATE", "@1000000000 +0000")
        .args([
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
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

const PLAN: &str =
    "## Tasks\n- [ ] Build [status: todo]\n- [ ] Wire\n- [x] Pins\n\nInbox --> Board\n";
const CLAUDES: &str = "## Tasks\n- [ ] Build [status: in-progress]\n- [ ] Wire\n- [ ] Filters\n- [x] Pins\n\nInbox --> Plan --> Board\n";

struct Env {
    env: TempSpace,
    space: Space,
}

impl Env {
    fn review(&self) -> Review<'_> {
        Review::of(&self.env.config(), &self.space).unwrap()
    }
}

/// A repo with plan.md and notes.md committed by the tester, then Claude's
/// change to plan.md committed through slate mcp.
fn claude_changed_the_plan() -> Env {
    let env = TempSpace::new();
    git(&env.dir(), &["init", "--quiet"]);
    env.put("plan.md", PLAN);
    env.put("notes.md", "mine\n");
    git(&env.dir(), &["add", "-A"]);
    git(&env.dir(), &["commit", "--quiet", "-m", "Start"]);
    let space = env.spaces().default_space().clone();
    env.put("plan.md", CLAUDES);
    space
        .commit_pages(&["plan.md".to_string()], By::Claude)
        .unwrap();
    // Your own change through slate is never in REVIEW.
    env.put("notes.md", "mine, edited\n");
    space
        .commit_pages(&["notes.md".to_string()], By::You)
        .unwrap();
    Env { env, space }
}

fn now() -> i64 {
    slate_core::history::now().as_secs() as i64 + 5
}

#[test]
fn the_list_has_pages_changed_outside_slate_with_counts_who_and_state() {
    let e = claude_changed_the_plan();

    let list = e.review().list(now(), &[]);

    assert_eq!(list.len(), 1);
    let plan = &list[0];
    assert_eq!(plan.path, "plan.md");
    assert_eq!((plan.by, plan.who.as_str()), (By::Claude, "Claude"));
    assert_eq!((plan.added, plan.removed), (3, 2));
    assert_eq!(plan.state, ReviewState::Pending);
    assert!(plan.time > 0);
}

#[test]
fn a_changes_diff_is_against_the_text_before_the_outside_commit_hunk_by_hunk() {
    let e = claude_changed_the_plan();

    let d = e.review().diff("plan.md", now(), &[]).unwrap();

    assert_eq!(d.base, PLAN);
    assert_eq!(d.current, CLAUDES);
    assert_eq!(d.base_label.len(), 7, "the commit before Claude's");
    let hunks: Vec<(Vec<&str>, Vec<&str>)> = d
        .hunks
        .iter()
        .map(|h| {
            (
                h.old.iter().map(|l| l.trim_end()).collect(),
                h.new.iter().map(|l| l.trim_end()).collect(),
            )
        })
        .collect();
    assert_eq!(
        hunks,
        vec![
            (
                vec!["- [ ] Build [status: todo]"],
                vec!["- [ ] Build [status: in-progress]"]
            ),
            (vec![], vec!["- [ ] Filters"]),
            (vec!["Inbox --> Board"], vec!["Inbox --> Plan --> Board"]),
        ]
    );
}

#[test]
fn accepting_every_hunk_marks_the_page_accepted_and_keeps_its_counts() {
    let e = claude_changed_the_plan();
    let review = e.review();

    let left = review.accept_hunk("plan.md", 1, now(), &[]).unwrap();
    assert_eq!(left.hunks.len(), 2);
    assert_eq!(left.base_label, "last reviewed");
    assert_eq!(review.list(now(), &[])[0].state, ReviewState::Pending);
    review.accept_hunk("plan.md", 0, now(), &[]).unwrap();
    let done = review.accept_hunk("plan.md", 0, now(), &[]).unwrap();

    assert!(done.hunks.is_empty());
    let list = review.list(now(), &[]);
    assert_eq!(
        (list[0].state, list[0].added, list[0].removed),
        (ReviewState::Accepted, 3, 2)
    );
    assert_eq!(
        e.env.contents("plan.md"),
        CLAUDES,
        "accepting writes nothing"
    );
    assert!(review.accept_hunk("plan.md", 0, now(), &[]).is_err());
}

#[test]
fn reverting_a_hunk_writes_the_page_back_as_your_change() {
    let e = claude_changed_the_plan();
    let review = e.review();

    let (written, left) = review
        .revert_hunk("plan.md", CLAUDES, 2, now(), &[])
        .unwrap();

    assert_eq!(
        e.env.contents("plan.md"),
        "## Tasks\n- [ ] Build [status: in-progress]\n- [ ] Wire\n- [ ] Filters\n- [x] Pins\n\nInbox --> Board\n"
    );
    assert_eq!(written.path(), "plan.md");
    assert_eq!(left.hunks.len(), 2);

    let (_, _) = review
        .revert_hunk("plan.md", &e.env.contents("plan.md"), 0, now(), &[])
        .unwrap();
    let (_, done) = review
        .revert_hunk("plan.md", &e.env.contents("plan.md"), 0, now(), &[])
        .unwrap();
    assert!(done.hunks.is_empty());
    assert_eq!(e.env.contents("plan.md"), PLAN);
    assert_eq!(review.list(now(), &[])[0].state, ReviewState::Reverted);
}

#[test]
fn some_accepted_and_some_reverted_is_accepted() {
    let e = claude_changed_the_plan();
    let review = e.review();
    review
        .revert_hunk("plan.md", &e.env.contents("plan.md"), 0, now(), &[])
        .unwrap();
    review.accept_file("plan.md", now(), &[]).unwrap();

    assert_eq!(review.list(now(), &[])[0].state, ReviewState::Accepted);
}

#[test]
fn reverting_the_file_puts_it_back_as_you_reviewed_it() {
    let e = claude_changed_the_plan();
    let review = e.review();

    review.revert_file("plan.md", CLAUDES, now(), &[]).unwrap();

    assert_eq!(e.env.contents("plan.md"), PLAN);
    assert_eq!(review.list(now(), &[])[0].state, ReviewState::Reverted);
}

#[test]
fn a_new_outside_change_after_a_review_is_pending_against_what_you_reviewed() {
    let e = claude_changed_the_plan();
    let review = e.review();
    let reviewed_at = now();
    review.accept_file("plan.md", reviewed_at, &[]).unwrap();

    // Claude writes again; slate mcp hasn't committed it yet.
    e.env.put("plan.md", &format!("{CLAUDES}- [ ] More\n"));
    let uncommitted = [Uncommitted {
        path: "plan.md".to_string(),
        by: By::Claude,
        time: reviewed_at + 60,
    }];
    let list = review.list(reviewed_at + 61, &uncommitted);

    assert_eq!(list[0].state, ReviewState::Pending);
    assert_eq!((list[0].added, list[0].removed), (1, 0));
    let d = review
        .diff("plan.md", reviewed_at + 61, &uncommitted)
        .unwrap();
    assert_eq!(d.base, CLAUDES);
}

#[test]
fn an_uncommitted_outside_change_is_diffed_against_the_last_commit() {
    let e = claude_changed_the_plan();
    e.env.put("notes.md", "mine, edited\nby vim\n");
    let uncommitted = [Uncommitted {
        path: "notes.md".to_string(),
        by: By::Outside,
        time: now(),
    }];

    let list = e.review().list(now(), &uncommitted);

    assert_eq!(
        list.iter()
            .map(|e| (e.path.as_str(), e.who.as_str()))
            .collect::<Vec<_>>(),
        vec![("notes.md", "outside slate"), ("plan.md", "Claude")]
    );
    let d = e.review().diff("notes.md", now(), &uncommitted).unwrap();
    assert!(d.base_label.starts_with("HEAD "));
    assert_eq!(d.base, "mine, edited\n");
}

#[test]
fn a_page_with_no_outside_change_diffs_against_its_last_commit() {
    let e = claude_changed_the_plan();
    e.env.put("notes.md", "typing\n");

    let d = e.review().diff("notes.md", now(), &[]).unwrap();

    assert_eq!(d.base, "mine, edited\n");
    assert_eq!(d.hunks.len(), 1);
    assert!(
        e.review()
            .list(now(), &[])
            .iter()
            .all(|p| p.path != "notes.md")
    );
}

#[test]
fn what_you_reviewed_is_kept_in_the_data_folder_not_the_space() {
    let e = claude_changed_the_plan();
    e.review().accept_file("plan.md", now(), &[]).unwrap();

    let data = e.env.home().join("Library/Application Support/slate/notes");
    assert!(data.join("review.json").is_file());
    assert!(!e.env.dir().join("review.json").exists());
}

#[test]
fn a_revert_after_a_newer_edit_is_refused_and_writes_nothing() {
    let e = claude_changed_the_plan();
    let review = e.review();
    let newer = format!("{CLAUDES}one more line\n");
    // Edited again after REVIEW showed CLAUDES.
    e.env.put("plan.md", &newer);

    let hunk = review.revert_hunk("plan.md", CLAUDES, 0, now(), &[]);
    let file = review.revert_file("plan.md", CLAUDES, now(), &[]);

    assert!(
        matches!(
            hunk,
            Err(slate_core::history::HistoryError::Page(
                slate_core::pages::PageError::ChangedOnDisk { .. }
            ))
        ),
        "{hunk:?}"
    );
    assert!(
        matches!(
            file,
            Err(slate_core::history::HistoryError::Page(
                slate_core::pages::PageError::ChangedOnDisk { .. }
            ))
        ),
        "{file:?}"
    );
    assert_eq!(e.env.contents("plan.md"), newer);
    assert_eq!(review.list(now(), &[])[0].state, ReviewState::Pending);
}

#[test]
fn review_refuses_a_path_outside_the_space() {
    let e = claude_changed_the_plan();
    let outside = e.env.dir().parent().unwrap().join("secret.md");
    std::fs::write(&outside, "secret\n").unwrap();

    for path in ["../secret.md", ".git/config"] {
        assert!(e.review().diff(path, now(), &[]).is_err(), "{path}");
    }
    let _ = std::fs::remove_file(outside);
}

// --- Status bookkeeping is not a change to review (TICK-006) ---------------

const TICKET: &str =
    "---\ntype: ticket\nid: TICK-001\nstatus: todo\n---\n# TICK-001: Board\n\nBuild the Board.\n";

/// A repo with a ticket committed by the tester, then `edited` committed by
/// Claude through slate mcp.
fn claude_edited_the_ticket(edited: &str) -> Env {
    let env = TempSpace::new();
    git(&env.dir(), &["init", "--quiet"]);
    env.put("ticket.md", TICKET);
    git(&env.dir(), &["add", "-A"]);
    git(&env.dir(), &["commit", "--quiet", "-m", "Start"]);
    let space = env.spaces().default_space().clone();
    env.put("ticket.md", edited);
    space
        .commit_pages(&["ticket.md".to_string()], By::Claude)
        .unwrap();
    Env { env, space }
}

#[test]
fn a_change_only_to_status_stage_done_priority_since_or_blocked_reason_is_not_reviewed() {
    let e = claude_edited_the_ticket(
        "---\ntype: ticket\nid: TICK-001\nstatus: done\nstage: built\npriority: 1\nsince: 2026-12-28\ndone: 2026-12-28\n---\n# TICK-001: Board\n\nBuild the Board.\n",
    );

    assert_eq!(e.review().list(now(), &[]), vec![]);
}

#[test]
fn with_a_real_edit_too_only_the_real_edit_is_shown() {
    let e = claude_edited_the_ticket(
        "---\ntype: ticket\nid: TICK-001\nstatus: done\ndone: 2026-12-28\n---\n# TICK-001: Board\n\nBuild the Board, with filters.\n",
    );

    let list = e.review().list(now(), &[]);
    assert_eq!(list.len(), 1);
    assert_eq!(
        (list[0].added, list[0].removed, list[0].state),
        (1, 1, ReviewState::Pending)
    );
    let d = e.review().diff("ticket.md", now(), &[]).unwrap();
    assert_eq!(d.hunks.len(), 1);
    let lines: Vec<&str> = d.hunks[0]
        .old
        .iter()
        .chain(&d.hunks[0].new)
        .map(|l| l.trim_end())
        .collect();
    assert_eq!(
        lines,
        ["Build the Board.", "Build the Board, with filters."]
    );

    let left = e.review().accept_hunk("ticket.md", 0, now(), &[]).unwrap();
    assert_eq!(left.entry.state, ReviewState::Accepted);
}

#[test]
fn a_change_to_any_other_frontmatter_key_is_still_reviewed() {
    let e = claude_edited_the_ticket(
        "---\ntype: ticket\nid: TICK-001\nstatus: todo\nblocked_by: [TICK-000]\n---\n# TICK-001: Board\n\nBuild the Board.\n",
    );

    let list = e.review().list(now(), &[]);
    assert_eq!(list.len(), 1);
    assert_eq!((list[0].added, list[0].removed), (1, 0));
}

// --- Grouped by plan; finished plans drop out (TICK-007) -------------------

/// A repo with two plans, `old` done `old_days` days ago and `new` open,
/// then Claude's change to a ticket in each and to a Page in no plan.
fn changes_in_two_plans(old_days: i64) -> Env {
    let env = TempSpace::new();
    git(&env.dir(), &["init", "--quiet"]);
    let done = jiff::ZonedDateTime::now()
        .date()
        .saturating_sub(jiff::Span::new().days(old_days));
    env.put(
        "plans/old/plan.md",
        &format!("---\ntype: plan\nstatus: done\ndone: {done}\n---\n# Old plan\n"),
    );
    env.put("plans/old/tickets/TICK-001.md", "# TICK-001\n\nOne.\n");
    env.put(
        "plans/new/plan.md",
        "---\ntype: plan\nstatus: doing\n---\nNo heading.\n",
    );
    env.put("plans/new/tickets/TICK-001.md", "# TICK-001\n\nOne.\n");
    env.put("notes/idea.md", "# Idea\n\nOne.\n");
    git(&env.dir(), &["add", "-A"]);
    git(&env.dir(), &["commit", "--quiet", "-m", "Start"]);
    let space = env.spaces().default_space().clone();
    let changed = [
        "plans/old/tickets/TICK-001.md",
        "plans/new/tickets/TICK-001.md",
        "notes/idea.md",
    ];
    for path in changed {
        env.put(path, "# Changed\n\nTwo.\n");
    }
    space
        .commit_pages(&changed.map(str::to_string), By::Claude)
        .unwrap();
    Env { env, space }
}

#[test]
fn each_entry_carries_its_plan_and_its_title_or_none() {
    let e = changes_in_two_plans(3);

    let mut plans: Vec<(String, Option<String>, Option<String>)> = e
        .review()
        .list(now(), &[])
        .into_iter()
        .map(|x| (x.path, x.plan, x.plan_title))
        .collect();
    plans.sort();

    assert_eq!(
        plans,
        [
            ("notes/idea.md".to_string(), None, None),
            (
                "plans/new/tickets/TICK-001.md".to_string(),
                Some("plans/new/plan.md".to_string()),
                Some("new".to_string())
            ),
            (
                "plans/old/tickets/TICK-001.md".to_string(),
                Some("plans/old/plan.md".to_string()),
                Some("Old plan".to_string())
            ),
        ]
    );
}

#[test]
fn a_plan_done_more_than_seven_days_ago_drops_out_of_review() {
    let paths = |days| -> Vec<String> {
        let e = changes_in_two_plans(days);
        let mut p: Vec<String> = e
            .review()
            .list(now(), &[])
            .into_iter()
            .map(|x| x.path)
            .collect();
        p.sort();
        p
    };

    assert_eq!(
        paths(8),
        ["notes/idea.md", "plans/new/tickets/TICK-001.md"],
        "done 8 days ago: gone"
    );
    assert_eq!(paths(6).len(), 3, "done 6 days ago: still listed");
}
