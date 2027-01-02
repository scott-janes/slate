//! Later rounds of a code review ("Later rounds" in
//! `docs/space-format/code-reviews.md`): what is new since the last one,
//! where the comments of earlier ones are now, and which viewed files still
//! are, on temp Spaces with real git in temp repositories.

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;

use slate_core::code_review::{Anchor, AnchorState, Asked, CodeReview, ReviewEdit, Seen};
use slate_core::pages::Author;
use slate_core::runner::{CommandRunner, Ran, SystemRunner};
use support::TempSpace;

const TICKET: &str = "projects/app/plans/2026-01-14-auth/tickets/TICK-001-login.md";
const PAGE: &str = "projects/app/plans/2026-01-14-auth/reviews/2026-01-16-tick-001-code.md";
const GONE: &str = "1111111111111111111111111111111111111111";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A project's repository and the Space its review is in.
struct Env {
    space: TempSpace,
    repo: PathBuf,
}

fn env() -> Env {
    let space = TempSpace::new();
    space.put(
        "_config.md",
        "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app | app | on |\n",
    );
    let repo = space.home().join("git/app");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "--initial-branch=main"]);
    Env { space, repo }
}

impl Env {
    /// Commits the files of `put` (none: removed) on what is there; its SHA.
    fn commit(&self, put: &[(&str, Option<&str>)]) -> String {
        for (path, text) in put {
            let file = self.repo.join(path);
            match text {
                Some(text) => std::fs::write(file, text).unwrap(),
                None => std::fs::remove_file(file).unwrap(),
            }
        }
        git(&self.repo, &["add", "-A"]);
        git(
            &self.repo,
            &["commit", "--quiet", "--allow-empty", "-m", "x"],
        );
        git(&self.repo, &["rev-parse", "HEAD"])
    }

    /// The ticket, built from `base` to `head`.
    fn built(&self, base: &str, head: &str) {
        self.space.put(TICKET, &format!("---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\nreview_base: {base}\nreview_head: {head}\n---\n# TICK-001: Login\n"));
    }

    /// The review's Page: more frontmatter, and its comments.
    fn said(&self, front: &str, comments: &str) {
        self.space.put(
            PAGE,
            &format!(
                "---\ntype: code-review\npage: {TICKET}\n{front}---\n\n## Comments\n\n{comments}"
            ),
        );
    }

    fn open_with(&self, whole: bool, runner: &dyn CommandRunner) -> Result<CodeReview, String> {
        self.space
            .spaces()
            .default_space()
            .code_review(TICKET, whole, &self.space.home(), runner)
            .map_err(|e| e.to_string())
    }

    fn open(&self, whole: bool) -> CodeReview {
        self.open_with(whole, &SystemRunner::default()).unwrap()
    }
}

/// `src.rs:12 here`, as a comment's location is written.
fn shown(anchors: &[Anchor]) -> Vec<String> {
    anchors
        .iter()
        .map(|a| {
            let state = match a.state {
                AnchorState::Here => "here",
                AnchorState::Elsewhere => "elsewhere",
                AnchorState::Outdated => "outdated",
            };
            let old = if a.location.old { "-" } else { "" };
            let line = a.location.line.map(|n| format!(":{old}{n}"));
            format!("{}{} {state}", a.location.path, line.unwrap_or_default())
        })
        .collect()
}

fn paths(review: &CodeReview) -> Vec<&str> {
    review.diff.files.iter().map(|f| f.path.as_str()).collect()
}

fn viewed(review: &CodeReview) -> Vec<&str> {
    review.viewed.iter().map(|v| v.path.as_str()).collect()
}

#[test]
fn after_a_round_it_opens_on_what_is_new_since_and_whole_on_all_of_it() {
    let env = env();
    let base = env.commit(&[("a.rs", Some("one\n")), ("b.rs", Some("one\n"))]);
    let first = env.commit(&[("a.rs", Some("two\n"))]);
    let fixed = env.commit(&[("b.rs", Some("three\n"))]);
    let range = |r: &CodeReview| (r.diff.base.clone(), r.diff.head.clone());

    // No round has passed: there is only the whole change.
    env.built(&base, &first);
    let review = env.open(false);
    assert_eq!(range(&review), (base.clone(), first.clone()));
    assert_eq!((review.round.since, review.round.only_new), (None, false));

    // One has, and nothing was built since.
    env.said(&format!("head: {first}\n"), "");
    let review = env.open(false);
    assert_eq!(range(&review), (base.clone(), first.clone()));
    assert_eq!((review.round.since, review.round.lost), (None, None));

    env.built(&base, &fixed);
    let new = env.open(false);
    assert_eq!(range(&new), (first.clone(), fixed.clone()));
    assert_eq!(paths(&new), ["b.rs"]);
    assert!(new.round.only_new);
    let whole = env.open(true);
    assert_eq!(range(&whole), (base.clone(), fixed.clone()));
    assert_eq!(paths(&whole), ["a.rs", "b.rs"]);
    assert_eq!(
        (whole.round.since.as_deref(), whole.round.only_new),
        (Some(first.as_str()), false)
    );
    // What is approved or sent back is the whole change either way.
    assert_eq!(new.entry.range, whole.entry.range);
    assert_eq!(new.entry.range.base.as_deref(), Some(base.as_str()));
}

#[test]
fn a_last_review_rebased_away_is_compared_all_the_same_and_one_that_is_gone_says_so() {
    let env = env();
    let base = env.commit(&[("a.rs", Some("one\n"))]);
    let first = env.commit(&[("a.rs", Some("two\n"))]);
    git(&env.repo, &["reset", "--quiet", "--hard", &base]);
    let landed = env.commit(&[("other.rs", Some("theirs\n"))]);
    let fixed = env.commit(&[("a.rs", Some("three\n"))]);
    env.built(&landed, &fixed);

    env.said(&format!("head: {first}\n"), "");
    let review = env.open(false);
    assert_eq!(review.round.since.as_deref(), Some(first.as_str()));
    assert_eq!(paths(&review), ["a.rs", "other.rs"]);

    for head in [GONE, "--output=x"] {
        env.said(&format!("head: {head}\n"), "");
        let review = env.open(false);
        assert_eq!(review.diff.base, landed);
        assert_eq!(review.round.lost.as_deref(), Some(head));
        assert_eq!((review.round.since, review.round.only_new), (None, false));
    }
}

#[test]
fn a_line_that_moved_keeps_its_comment_and_a_changed_or_removed_one_is_outdated() {
    let env = env();
    let base = env.commit(&[("a.rs", Some("start\n"))]);
    let first = env.commit(&[
        ("a.rs", Some("start\nkeep\nedit\ndrop\nend\n")),
        ("same.rs", Some("x\ny\n")),
        ("old.rs", Some("1\n2\n3\n4\n5\n6\n")),
        ("gone.rs", Some("bye\n")),
    ]);
    git(&env.repo, &["mv", "old.rs", "new.rs"]);
    let fixed = env.commit(&[
        ("a.rs", Some("new\nnew too\nstart\nkeep\nedited\nend\n")),
        ("new.rs", Some("0\n1\n2\n3\n4\n5\n6\n")),
        ("gone.rs", None),
    ]);
    let comments: String = [
        "a.rs:2",
        "a.rs:3",
        "a.rs:4",
        "a.rs:5",
        "a.rs",
        "same.rs:2",
        "old.rs:6",
        "old.rs",
        "gone.rs:1",
    ]
    .iter()
    .map(|on| format!("- [ ] `{on}` Why?\n  > as it read\n  at: {first}\n"))
    .chain([format!("- [ ] `a.rs:2` Now?\n  at: {fixed}\n")])
    .chain(["- [ ] All of it\n".to_string()])
    .collect();
    env.built(&base, &fixed);
    env.said(&format!("head: {first}\n"), &comments);
    let expected = [
        "a.rs:4 here",
        "a.rs:3 outdated",
        "a.rs:4 outdated",
        "a.rs:6 here",
        "a.rs here",
        "same.rs:2 here",
        "new.rs:7 here",
        "new.rs here",
        "gone.rs:1 outdated",
        "a.rs:2 here",
    ];

    let new = env.open(false);
    assert_eq!(shown(&new.anchors), expected);
    assert_eq!(new.anchors[0].id, new.page.comments[0].id);
    assert_eq!(shown(&env.open(true).anchors), expected);
    // The Page still says where each was made.
    assert_eq!(
        new.page.comments[0].location.as_ref().unwrap().line,
        Some(2)
    );
    assert!(env.space.contents(PAGE).ends_with(&comments));
}

#[test]
fn a_removed_lines_comment_shows_in_the_range_that_removes_it() {
    let env = env();
    let base = env.commit(&[("a.rs", Some("one\ntwo\nthree\nfour\n"))]);
    // The build removed `two` and `three`, and added `extra`.
    let first = env.commit(&[("a.rs", Some("top\none\nextra\nfour\n"))]);
    // The agent put `three` back, and removed `extra` and `four`.
    let fixed = env.commit(&[("a.rs", Some("top\none\nthree\n"))]);
    env.built(&base, &fixed);
    env.said(
        &format!("head: {first}\n"),
        &format!(
            "- [ ] `a.rs:-2` Two?\n  at: {base}\n- [ ] `a.rs:-3` Three?\n  at: {base}\n- [ ] `a.rs:-3` Extra?\n  at: {first}\n- [ ] `a.rs:-4` Four?\n  at: {first}\n"
        ),
    );

    assert_eq!(
        shown(&env.open(true).anchors),
        [
            "a.rs:-2 here",
            "a.rs:-3 outdated",
            "a.rs:-3 elsewhere",
            "a.rs:-4 here"
        ]
    );
    assert_eq!(
        shown(&env.open(false).anchors),
        [
            "a.rs:-2 elsewhere",
            "a.rs:-3 outdated",
            "a.rs:-3 here",
            "a.rs:-4 here"
        ]
    );
}

#[test]
fn a_removed_line_is_followed_to_the_commit_the_change_was_rebased_onto() {
    let env = env();
    let base = env.commit(&[("old.rs", Some("a\nb\nc\nd\ne\nf\n"))]);
    let landed = env.commit(&[("old.rs", Some("theirs\na\nb\nc\nd\ne\nf\n"))]);
    git(&env.repo, &["mv", "old.rs", "new.rs"]);
    let head = env.commit(&[("new.rs", Some("theirs\na\nc\nd\ne\nf\n"))]);
    env.built(&landed, &head);
    // A renamed file's comment says its new name, at either end.
    env.said(
        "",
        &format!("- [ ] `new.rs:-2` Why?\n  > b\n  at: {base}\n"),
    );
    assert_eq!(shown(&env.open(false).anchors), ["new.rs:-3 here"]);
}

#[test]
fn a_comment_whose_commit_is_gone_stays_where_its_line_reads_the_same() {
    let env = env();
    let base = env.commit(&[("a.rs", Some("one\nwas\n"))]);
    let head = env.commit(&[("a.rs", Some("one\n\ttwo\n")), ("b.rs", Some("b\n"))]);
    let at = |on: &str, quote: &str, at: &str| {
        let quote = match quote {
            "" => String::new(),
            quote => format!("  > {quote}\n"),
        };
        let at = match at {
            "" => String::new(),
            at => format!("  at: {at}\n"),
        };
        format!("- [ ] `{on}` Why?\n{quote}{at}")
    };
    env.built(&base, &head);
    env.said(
        "",
        &[
            at("a.rs:2", "\ttwo", GONE),
            at("a.rs:1", "two", GONE),
            at("a.rs:9", "two", GONE),
            at("a.rs:-2", "was", GONE),
            at("a.rs:-2", "were", GONE),
            at("a.rs:1", "", GONE),
            at("other.rs:1", "x", GONE),
            // Written by hand.
            at("a.rs:1", "", ""),
            at("b.rs:1", "b", ""),
        ]
        .concat(),
    );
    assert_eq!(
        shown(&env.open(false).anchors),
        [
            "a.rs:2 here",
            "a.rs:1 outdated",
            "a.rs:9 outdated",
            "a.rs:-2 here",
            "a.rs:-2 outdated",
            "a.rs:1 outdated",
            "other.rs:1 outdated",
            "a.rs:1 here",
            "b.rs:1 here",
        ]
    );
}

#[test]
fn a_viewed_file_that_changed_since_reads_as_not_viewed_until_it_is_ticked_again() {
    let env = env();
    let base = env.commit(&[("a.rs", Some("1\n")), ("b.rs", Some("1\n"))]);
    let first = env.commit(&[("a.rs", Some("2\n")), ("b.rs", Some("2\n"))]);
    let fixed = env.commit(&[("a.rs", Some("3\n"))]);
    let today = "2026-01-16".parse().unwrap();
    let tick = |path: &str, at: &str| {
        let edit = ReviewEdit::Viewed {
            path: path.to_string(),
            viewed: true,
            at: at.to_string(),
        };
        let spaces = env.space.spaces();
        let space = spaces.default_space();
        space
            .edit_code_review(TICKET, &edit, Author::User, today)
            .unwrap();
    };
    env.built(&base, &first);
    env.said("viewed: []\n", "- [ ] Why?\n");
    tick("a.rs", &first);
    tick("b.rs", &first);
    assert_eq!(viewed(&env.open(false)), ["a.rs", "b.rs"]);

    // The user's round ends, and keeps the ticks; the agent changes one.
    let range = env.open(false).entry.range;
    let asked = Asked {
        range,
        note: String::new(),
    };
    env.space
        .spaces()
        .default_space()
        .request_changes(TICKET, &asked, Author::User, today, None)
        .unwrap();
    env.built(&base, &fixed);
    assert_eq!(viewed(&env.open(false)), ["b.rs"]);
    assert_eq!(viewed(&env.open(true)), ["b.rs"]);

    tick("a.rs", &fixed);
    assert_eq!(viewed(&env.open(false)), ["b.rs", "a.rs"]);
    // Changed again before the user was done: no round has to end for it.
    let more = env.commit(&[("b.rs", Some("4\n"))]);
    env.built(&base, &more);
    assert_eq!(viewed(&env.open(false)), ["a.rs"]);

    // A tick with no commit is of the last round's; a commit that is gone
    // says nothing.
    env.said(
        &format!("head: {first}\nviewed: [a.rs, b.rs]\n"),
        "- [ ] Why?\n",
    );
    env.built(&base, &fixed);
    assert_eq!(viewed(&env.open(false)), ["b.rs"]);
    env.said(
        &format!("viewed: [a.rs, b.rs@{}]\n", &GONE[..12]),
        "- [ ] Why?\n",
    );
    assert_eq!(viewed(&env.open(false)), ["a.rs"]);
}

#[test]
fn approving_from_what_is_new_approves_the_whole_change() {
    let env = env();
    let base = env.commit(&[("a.rs", Some("one\n"))]);
    let first = env.commit(&[("a.rs", Some("two\n"))]);
    let fixed = env.commit(&[("a.rs", Some("three\n"))]);
    env.built(&base, &fixed);
    env.said(&format!("head: {first}\n"), "");
    let seen = Seen {
        range: env.open(false).entry.range,
        comments: Vec::new(),
    };
    env.space
        .spaces()
        .default_space()
        .approve_code_review(TICKET, &seen, Author::User, "2026-01-17".parse().unwrap())
        .unwrap();
    assert!(env.space.contents(TICKET).contains("\nstatus: done\n"));
}

/// Runs the system's programs, counting them.
struct Counting(SystemRunner, std::sync::atomic::AtomicUsize);

impl CommandRunner for Counting {
    fn run(&self, program: &str, args: &[&str], dir: &Path) -> Result<Ran, String> {
        self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.0.run(program, args, dir)
    }
}

#[test]
fn many_comments_on_a_file_read_git_as_often_as_one() {
    let env = env();
    let base = env.commit(&[("a.rs", Some("start\n"))]);
    let first = env.commit(&[("a.rs", Some("start\nkeep\nkeep\nkeep\n"))]);
    let fixed = env.commit(&[("a.rs", Some("new\nstart\nkeep\nkeep\nkeep\n"))]);
    env.built(&base, &fixed);
    let runs = |comments: String| {
        env.said(&format!("head: {first}\n"), &comments);
        let runner = Counting(SystemRunner::default(), Default::default());
        let review = env.open_with(false, &runner).unwrap();
        assert!(review.anchors.iter().all(|a| a.state == AnchorState::Here));
        runner.1.into_inner()
    };
    let one = |n: usize| format!("- [ ] `a.rs:{}` {n}?\n  at: {first}\n", n % 4 + 1);
    assert_eq!(runs((0..200).map(one).collect()), runs(one(1)));

    // A Page naming any number of commits has git read only so many.
    let most = runs(
        (0..400)
            .map(|n| format!("- [ ] `a.rs:2` {n}?\n  > start\n  at: {n:040x}\n"))
            .collect(),
    );
    assert!(most < 200, "{most}");
}
