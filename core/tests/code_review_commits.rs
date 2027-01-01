//! A code review read by commit ("By commit" in
//! `docs/space-format/code-reviews.md`): its commits, the one each comment
//! belongs to, and what one changed, on temp Spaces with real git in temp
//! repositories.

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;

use slate_core::code_review::{CommitPlace, Held, Location, ReviewCommits};
use slate_core::runner::SystemRunner;
use support::TempSpace;

const TICKET: &str = "projects/app/plans/2026-01-14-auth/tickets/TICK-001-login.md";
const PAGE: &str = "projects/app/plans/2026-01-14-auth/reviews/2026-01-16-tick-001-code.md";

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
    /// Commits `files` on what is there; its SHA.
    fn commit(&self, subject: &str, files: &[(&str, &str)]) -> String {
        for (path, text) in files {
            std::fs::write(self.repo.join(path), text).unwrap();
        }
        git(&self.repo, &["add", "-A"]);
        git(&self.repo, &["commit", "--quiet", "-m", subject]);
        git(&self.repo, &["rev-parse", "HEAD"])
    }

    fn built(&self, base: &str, head: &str) {
        self.space.put(TICKET, &format!("---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\nreview_base: {base}\nreview_head: {head}\n---\n# TICK-001: Login\n"));
    }

    /// The review's Page: more frontmatter, and a comment for each place and commit.
    fn said(&self, front: &str, comments: &[(&str, &str)]) {
        let comments: String = comments
            .iter()
            .map(|(on, at)| format!("- [ ] `{on}` Why?\n  at: {at}\n"))
            .collect();
        self.space.put(
            PAGE,
            &format!(
                "---\ntype: code-review\npage: {TICKET}\n{front}---\n\n## Comments\n\n{comments}"
            ),
        );
    }

    fn commits(&self, whole: bool, held: Option<&Held>) -> ReviewCommits {
        let spaces = self.space.spaces();
        spaces
            .default_space()
            .code_review_commits(
                TICKET,
                whole,
                held,
                &self.space.home(),
                &SystemRunner::default(),
            )
            .unwrap()
    }

    /// The files of a commit, or why not.
    fn open(&self, whole: bool, sha: &str) -> Result<Vec<String>, String> {
        let spaces = self.space.spaces();
        let diff = spaces.default_space().code_review_commit(
            TICKET,
            whole,
            sha,
            &self.space.home(),
            &SystemRunner::default(),
        );
        diff.map(|d| d.files.into_iter().map(|f| f.path).collect())
            .map_err(|e| e.to_string())
    }
}

fn subjects(commits: &ReviewCommits) -> Vec<&str> {
    let listed = commits.list.commits.iter();
    listed.map(|c| c.subject.as_str()).collect()
}

/// `a.rs:12 in <subject>` for each comment that has a commit, by its place on the Page.
fn homes(commits: &ReviewCommits) -> Vec<String> {
    let homes = commits.homes.iter();
    let mut homes: Vec<_> = homes
        .filter_map(|(id, p)| Some((id, p.as_ref()?)))
        .collect();
    homes.sort_by_key(|(id, _)| id.split(':').next().unwrap().parse::<usize>().unwrap());
    homes.iter().map(|(_, p)| place(commits, p)).collect()
}

fn place(commits: &ReviewCommits, place: &CommitPlace) -> String {
    let mut listed = commits.list.commits.iter();
    let commit = listed.find(|c| c.sha == place.commit).unwrap();
    let on = &place.location;
    let old = if on.old { "-" } else { "" };
    let line = on.line.map(|n| format!(":{old}{n}")).unwrap_or_default();
    format!("{}{line} in {}", on.path, commit.subject)
}

#[test]
fn it_lists_the_commits_of_the_range_shown_and_opens_only_those() {
    let env = env();
    let before = env.commit("Before", &[("a.rs", "0\n")]);
    let base = env.commit("Start", &[("a.rs", "one\n")]);
    let first = env.commit("TICK-001: a", &[("a.rs", "two\n")]);
    let fixed = env.commit("TICK-001: b", &[("b.rs", "b\n")]);
    env.built(&base, &fixed);

    assert_eq!(
        subjects(&env.commits(false, None)),
        ["TICK-001: a", "TICK-001: b"]
    );
    assert_eq!(env.open(false, &first).unwrap(), ["a.rs"]);

    env.said(&format!("head: {first}\n"), &[]);
    assert_eq!(subjects(&env.commits(false, None)), ["TICK-001: b"]);
    assert_eq!(
        subjects(&env.commits(true, None)),
        ["TICK-001: a", "TICK-001: b"]
    );
    assert_eq!(env.open(false, &fixed).unwrap(), ["b.rs"]);
    assert_eq!(env.open(true, &first).unwrap(), ["a.rs"]);
    let refused = |sha: &str| {
        let short: String = sha.chars().take(12).collect();
        Err(format!("commit {short} isn't one of this code review's"))
    };
    assert_eq!(env.open(false, &first), refused(&first));
    assert_eq!(env.open(true, &before), refused(&before));
    assert_eq!(env.open(true, "HEAD"), refused("HEAD"));
    assert_eq!(env.open(true, "--output=x"), refused("--output=x"));
}

#[test]
fn a_comment_belongs_to_the_commit_that_changes_its_line() {
    let env = env();
    let base = env.commit("Start", &[("a.rs", "1\n2\n3\n4\n5\n6\n7\n8\n9\n")]);
    // Line 2 goes, 5 is changed.
    let first = env.commit("One", &[("a.rs", "1\n3\n4\nfive\n6\n7\n8\n9\n")]);
    // Two lines on top, 9 is changed.
    let second = env.commit("Two", &[("a.rs", "x\ny\n1\n3\n4\nfive\n6\n7\n8\nnine\n")]);
    // "five" again, in the last one.
    let head = env.commit("Three", &[("a.rs", "x\ny\n1\n3\n4\nFIVE\n6\n7\n8\nnine\n")]);
    env.built(&base, &head);
    env.said(
        "",
        &[
            ("a.rs:2", &head),   // y
            ("a.rs:10", &head),  // nine
            ("a.rs:6", &head),   // FIVE
            ("a.rs:6", &second), // five, which the last commit changed
            ("a.rs:-2", &base),  // 2
            ("a.rs:-4", &first), // five, as the last commit removed it
            ("a.rs:7", &head),   // 6: no commit's, and made on the last
            ("a.rs:5", &first),  // 6, made on the first
            ("a.rs", &second),   // the file, on the second
        ],
    );

    let commits = env.commits(false, None);
    assert_eq!(
        homes(&commits),
        [
            "a.rs:2 in Two",
            "a.rs:10 in Two",
            "a.rs:6 in Three",
            "a.rs:4 in One",
            "a.rs:-2 in One",
            "a.rs:-6 in Three",
            "a.rs:7 in Three",
            "a.rs:5 in One",
            "a.rs in Two",
        ]
    );
}

#[test]
fn a_comment_on_no_commits_lines_belongs_to_none() {
    let env = env();
    let base = env.commit("Start", &[("a.rs", "1\n2\n"), ("b.rs", "1\n")]);
    let first = env.commit("One", &[("a.rs", "one\n2\n")]);
    let head = env.commit("Two", &[("b.rs", "one\n")]);
    env.built(&base, &head);
    // Unchanged, and the last commit hasn't got the file; the file itself; a line of no change.
    env.said(
        "",
        &[("a.rs:2", &head), ("a.rs", &head), ("a.rs:-2", &base)],
    );
    let commits = env.commits(false, None);
    assert_eq!(commits.homes.len(), 3);
    assert!(homes(&commits).is_empty());

    // What is new since has only the last commit: the first one's line is in none of it.
    env.said(
        &format!("head: {first}\n"),
        &[("a.rs:1", &first), ("b.rs:1", &head)],
    );
    assert_eq!(homes(&env.commits(false, None)), ["b.rs:1 in Two"]);
    assert_eq!(
        homes(&env.commits(true, None)),
        ["a.rs:1 in One", "b.rs:1 in Two"]
    );
}

#[test]
fn a_comment_finds_its_commit_from_before_its_file_was_renamed() {
    let env = env();
    let text = "1\n2\n3\n4\n5\n6\n7\n8\n";
    let base = env.commit("Start", &[("old.rs", text)]);
    env.commit("One", &[("old.rs", "1\n3\n4\n5\nsix\n7\n8\n")]);
    git(&env.repo, &["mv", "old.rs", "new.rs"]);
    let head = env.commit("Two", &[]);
    env.built(&base, &head);
    env.said("", &[("new.rs:5", &head), ("new.rs:-2", &base)]);

    assert_eq!(
        homes(&env.commits(false, None)),
        ["old.rs:5 in One", "old.rs:-2 in One"]
    );
}

#[test]
fn a_line_asked_for_is_found_among_them_and_is_no_comment() {
    let env = env();
    let base = env.commit("Start", &[("a.rs", "1\n")]);
    env.commit("One", &[("a.rs", "1\n2\n")]);
    let head = env.commit("Two", &[("a.rs", "0\n1\n2\n")]);
    env.built(&base, &head);
    let held = |line| Held {
        location: Location {
            path: "a.rs".to_string(),
            line: Some(line),
            old: false,
        },
        at: head.clone(),
    };

    let commits = env.commits(false, Some(&held(3)));
    assert_eq!(
        commits.held.as_ref().map(|p| place(&commits, p)).as_deref(),
        Some("a.rs:2 in One")
    );
    assert!(commits.homes.is_empty());
    assert!(env.commits(false, None).held.is_none());
}
