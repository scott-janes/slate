//! The tour of a code review ("The tour" in
//! `docs/space-format/code-reviews.md`): reading it, which hunks its steps
//! cover in every round, and the builds that are asked for one, on temp
//! Spaces with real git in temp repositories.

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;

use slate_core::agents::{AgentKind, AgentsSettings, prompt_for};
use slate_core::code_review::{
    CodeReview, CodeReviewSettings, RefState, ReviewEdit, ShownStep, Tour, TourRef,
};
use slate_core::pages::Author;
use slate_core::runner::SystemRunner;
use support::{TempSpace, block, page_of};

const TICKET: &str = "projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md";
const PAGE: &str = "projects/aeris/plans/2026-01-14-auth/reviews/2026-01-16-tick-003-code.md";
const BASE: &str = "3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c";
const HEAD: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "git {args:?}: {err}");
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
        "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/aeris | aeris | on |\n| ~/git/app | app | |\n",
    );
    let repo = space.home().join("git/aeris");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "--initial-branch=main"]);
    let env = Env { space, repo };
    env.built(BASE, HEAD);
    env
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
        git(&self.repo, &["commit", "--quiet", "-m", "x"]);
        git(&self.repo, &["rev-parse", "HEAD"])
    }

    fn built(&self, base: &str, head: &str) {
        self.space.put(TICKET, &format!("---\ntype: ticket\nid: TICK-003\nstatus: awaiting-you\nreview_base: {base}\nreview_head: {head}\n---\n# TICK-003: Logout\n"));
    }

    /// The review's Page, with `tour` under its heading.
    fn toured(&self, front: &str, tour: &str) {
        self.space.put(PAGE, &page(front, tour));
    }

    fn open(&self, whole: bool) -> CodeReview {
        let space = self.space.spaces().default_space().clone();
        space
            .code_review(TICKET, whole, &self.space.home(), &SystemRunner::default())
            .unwrap()
    }

    fn steps(&self, whole: bool) -> Vec<String> {
        self.open(whole)
            .tour
            .unwrap()
            .steps
            .iter()
            .map(covers)
            .collect()
    }

    /// The tour on the Page.
    fn tour(&self) -> Option<Tour> {
        let space = self.space.spaces().default_space().clone();
        space.code_review_page(TICKET).unwrap().tour
    }
}

fn page(front: &str, tour: &str) -> String {
    format!(
        "---\ntype: code-review\npage: {TICKET}\n{front}---\n# Code review\n\n## Tour\n\n{tour}\n## Comments\n\n- [ ] One\n"
    )
}

/// `a.rs:3 here; b.rs gone -> a.rs#0 b.rs`: a step's refs, and its hunks.
fn covers(step: &ShownStep) -> String {
    let refs: Vec<String> = step
        .refs
        .iter()
        .map(|r| {
            let state = match r.state {
                RefState::Here => "here",
                RefState::Changed => "changed",
                RefState::Gone => "gone",
                RefState::Unread => "unread",
            };
            format!("{} {state}", r.text)
        })
        .collect();
    let hunks: Vec<String> = step
        .hunks
        .iter()
        .map(|h| match h.hunk {
            Some(n) => format!("{}#{n}", h.path),
            None => h.path.clone(),
        })
        .collect();
    format!("{} -> {}", refs.join("; "), hunks.join(" "))
}

fn lines(n: usize) -> Vec<String> {
    (1..=n).map(|n| format!("line {n}\n")).collect()
}

/// `lines(n)` with some, by number, another text.
fn with(n: usize, put: &[(usize, &str)]) -> String {
    let mut lines = lines(n);
    for (at, text) in put {
        lines[at - 1] = text.to_string();
    }
    lines.concat()
}

fn said(r: &TourRef) -> String {
    let Some(on) = &r.on else {
        return format!("unread {}", r.text);
    };
    let old = if on.old { "removed " } else { "" };
    match on.lines {
        None => on.path.clone(),
        Some((n, to)) if n == to => format!("{} {old}line {n}", on.path),
        Some((n, to)) => format!("{} {old}lines {n} to {to}", on.path),
    }
}

/// The tour as the format's example says it reads.
fn reads_as(tour: &Tour) -> String {
    let mut out = "steps:\n".to_string();
    for s in &tour.steps {
        let refs: Vec<String> = s.refs.iter().map(said).collect();
        let unsure = s.unsure.as_ref().map(|u| format!("{u:?}"));
        out += &format!(
            "  - title: {}\n    text: {:?}\n    unsure: {}\n    hunks: [{}]\n    at: {}\n",
            s.title,
            s.text,
            unsure.as_deref().unwrap_or("none"),
            refs.join(", "),
            s.at.as_ref().map_or("none", |at| at.as_str())
        );
    }
    out
}

#[test]
fn the_format_docs_tour_reads_as_it_says() {
    let env = env();
    assert_eq!(page_of("code-review-tour"), PAGE);
    env.space.put(PAGE, &block("code-review-tour", "Input"));

    let space = env.space.spaces().default_space().clone();
    let page = space.code_review_page(TICKET).unwrap();
    let read = format!(
        "{}comments: {}\n",
        reads_as(&page.tour.unwrap()),
        page.comments.len()
    );
    assert_eq!(read, block("code-review-tour", "Reads as"));
}

#[test]
fn what_isnt_as_the_format_says_is_prose_or_an_unread_ref() {
    let env = env();
    env.toured(
        "",
        "Before the first.\n\n### 1. One\n\n#### A heading\n\n### Not a step\n- [ ] not a comment\nat: the start\nhunks: none\nUNSURE: this,\nand that\n\nMore.\nHunks:\n- `a.rs:3`\n- `../b.rs:1`\n- `/etc/passwd`\n- `a.rs:9-2`\n- `a.rs:1-2-3`\n- `a.rs:99999999999999999999999`\n- `we: ird/c d.rs:4-5`\nAt: A1B2C3D\nat: 99aa88b\n\n### 2.\n### 3. Last\nhunks: `a.rs:0` and `b.rs:-3-4`, `c.rs:-5`.\n",
    );
    assert_eq!(
        reads_as(&env.tour().unwrap()),
        "steps:\n  - title: One\n    text: \"#### A heading\\n\\n### Not a step\\n- [ ] not a comment\\nat: the start\\nhunks: none\\n\\nMore.\\nat: 99aa88b\"\n    unsure: \"this,\\nand that\"\n    hunks: [a.rs line 3, unread ../b.rs:1, unread /etc/passwd, unread a.rs:9-2, unread a.rs:1-2-3, unread a.rs:99999999999999999999999, we: ird/c d.rs lines 4 to 5]\n    at: a1b2c3d\n  - title: \n    text: \"\"\n    unsure: none\n    hunks: []\n    at: none\n  - title: Last\n    text: \"\"\n    unsure: none\n    hunks: [a.rs, b.rs removed lines 3 to 4, c.rs removed line 5]\n    at: none\n"
    );

    for none in ["", "Only prose.\n", "### One\n\nNo number.\n"] {
        env.toured("", none);
        assert_eq!(env.tour(), None, "{none:?}");
    }
}

#[test]
fn edits_of_comments_leave_the_tour_as_it_is() {
    let env = env();
    let today = || "2026-01-16".parse().unwrap();
    let tour = "### 1. One\n\n- [ ] not a comment\n  - claude: nor a reply\n\n#### Why\n\n```md\n## Comments\n- [ ] not one\n### 2. Nor a step\nhunks: `no.rs:1`\n```\n\nUnsure: of it\nhunks: `a.rs:1-4`\nat: a1b2c3d\n\n";
    for eol in ["\n", "\r\n"] {
        let text = page("viewed: []\n", tour).replace('\n', eol);
        env.space.put(PAGE, &text);
        let space = env.space.spaces().default_space().clone();
        let edit = |edit: ReviewEdit| {
            let done = space.edit_code_review(TICKET, &edit, Author::User, today());
            done.unwrap().page
        };
        let at = HEAD.to_string();
        let id = edit(ReviewEdit::Comment {
            location: None,
            quote: None,
            at: at.clone(),
            text: "## Tour\n### 1. Mine\nhunks: `x.rs:1`".to_string(),
        })
        .comments[0]
            .id
            .clone();
        let text = "a".to_string();
        edit(ReviewEdit::Reply {
            id: id.clone(),
            text,
        });
        edit(ReviewEdit::Resolve { id, resolved: true });
        let read = edit(ReviewEdit::Viewed {
            path: "a.rs".to_string(),
            viewed: true,
            at,
        });

        let kept = env.space.contents(PAGE);
        let whole = format!("## Tour\n\n{tour}\n## Comments\n").replace('\n', eol);
        assert!(kept.contains(&whole), "{kept}");
        assert_eq!(read.comments.len(), 2);
        let steps = read.tour.unwrap().steps;
        assert_eq!(steps.len(), 1);
        assert_eq!(
            steps[0].refs.iter().map(said).collect::<Vec<_>>(),
            ["a.rs lines 1 to 4"]
        );
    }
}

#[test]
fn a_fence_the_tour_never_closes_doesnt_hide_the_comments() {
    let env = env();
    for comment in ["- [ ] One\n", "- [ ] One\n  ```\n  x\n  ```\n- [ ] Two\n"] {
        let text = page("", "### 1. One\n\n```rs\nlet a;\n").replace("- [ ] One\n", comment);
        env.space.put(PAGE, &text);
        let space = env.space.spaces().default_space().clone();
        let read = space.code_review_page(TICKET).unwrap();
        assert_eq!(read.comments[0].text.lines().next(), Some("One"));
        assert_eq!(read.comments.len(), comment.matches("[ ]").count());
        assert_eq!(read.tour.unwrap().steps[0].text, "```rs\nlet a;");

        let two = ReviewEdit::Comment {
            location: None,
            quote: None,
            at: HEAD.to_string(),
            text: "Last".to_string(),
        };
        let today = "2026-01-16".parse().unwrap();
        space
            .edit_code_review(TICKET, &two, Author::User, today)
            .unwrap();
        let added = format!("{text}- [ ] Last\n  at: {HEAD}\n");
        assert_eq!(env.space.contents(PAGE), added);
    }
}

#[test]
fn a_step_covers_the_hunks_its_lines_reach() {
    let env = env();
    let base = env.commit(&[
        ("a.rs", Some(&with(40, &[]))),
        ("old.rs", Some("x\ny\n")),
        ("same.rs", Some("x\n")),
    ]);
    // 5 is another, 15 and 16 go (after the 14th), 30 has two more after it.
    let now = with(
        40,
        &[
            (5, "five\n"),
            (15, ""),
            (16, ""),
            (30, "line 30\nnew\nnew\n"),
        ],
    );
    std::fs::write(env.repo.join("logo.png"), b"\0\x01").unwrap();
    let head = env.commit(&[("a.rs", Some(&now)), ("old.rs", None)]);
    env.built(&base, &head);
    let steps = [
        "`a.rs:1-5` `a.rs:5`",
        "`a.rs:6-13`",
        "`a.rs:14`, `a.rs:15`, `a.rs:-15`, `a.rs:-1-16`, `a.rs:-20`",
        "`old.rs`, `old.rs:-1-2`, `old.rs:1-2`, `logo.png`, `logo.png:3`",
        "`same.rs`, `a.rs:900`, `none.rs:2`",
        "`a.rs`",
        "`old.rs` `a.rs:29-30` `a.rs:5`",
    ];
    let tour: String = steps
        .iter()
        .map(|refs| format!("### 1. S\nhunks: {refs}\nat: {head}\n"))
        .collect();
    env.toured("", &tour);
    assert_eq!(
        env.steps(false),
        [
            "a.rs:1-5 here; a.rs:5 here -> a.rs#0",
            "a.rs:6-13 here -> ",
            "a.rs:14 here; a.rs:15 here; a.rs:-15 here; a.rs:-1-16 here; a.rs:-20 gone -> a.rs#0 a.rs#1",
            "old.rs here; old.rs:-1-2 here; old.rs:1-2 here; logo.png here; logo.png:3 here -> old.rs#0 logo.png",
            "same.rs here; a.rs:900 here; none.rs:2 here -> ",
            "a.rs here -> a.rs#0 a.rs#1 a.rs#2",
            "old.rs here; a.rs:29-30 here; a.rs:5 here -> old.rs#0 a.rs#0 a.rs#2",
        ]
    );
}

#[test]
fn after_a_round_refs_are_followed_from_the_commit_of_their_step() {
    let env = env();
    let base = env.commit(&[
        ("a.rs", Some(&with(40, &[]))),
        ("b.rs", Some(&with(20, &[]))),
    ]);
    let first = [(5, "five\n"), (20, "twenty\n"), (30, "")];
    let one = env.commit(&[
        ("a.rs", Some(&with(40, &first))),
        ("b.rs", Some(&with(20, &[(2, "two\n")]))),
        ("c.rs", Some("c\n")),
        ("d.rs", Some("d\n")),
    ]);
    // Two lines more on top, 20 is another, c.rs is gone, b.rs is e.rs.
    let second = [
        (1, "top\ntop\nline 1\n"),
        (5, "five\n"),
        (20, "XX\n"),
        (30, ""),
    ];
    let two = env.commit(&[
        ("a.rs", Some(&with(40, &second))),
        ("b.rs", None),
        ("e.rs", Some(&with(20, &[(2, "two\n")]))),
        ("c.rs", None),
    ]);
    env.built(&base, &two);
    let tour = format!(
        "### 1. Kept\nhunks: `a.rs:4-6` `b.rs:2` `a.rs:-30`\nat: {one}\n\n### 2. Changed\nhunks: `a.rs:19-21`\nat: {one}\n\n### 3. Gone\nhunks: `c.rs:1` `c.rs`\nat: {one}\n\n### 4. Again\nhunks: `a.rs:1-2` `d.rs`\nat: {two}\n\n### 5. Of no commit\nhunks: `a.rs:7`\nat: 1111111111111111111111111111111111111111\n\n### 6. Undated\nhunks: `a.rs:7`\n"
    );
    env.toured(&format!("head: {one}\n"), &tour);

    assert_eq!(
        env.steps(true),
        [
            "a.rs:6-8 here; e.rs:2 here; a.rs:-30 here -> a.rs#1 a.rs#3 e.rs#0",
            "a.rs:21-23 changed -> a.rs#2",
            "c.rs:1 gone; c.rs gone -> ",
            "a.rs:1-2 here; d.rs here -> a.rs#0 d.rs#0",
            "a.rs:7 changed -> a.rs#1",
            "a.rs:7 here -> a.rs#1",
        ]
    );
    // Since the last round: what it is about, in those hunks only.
    assert_eq!(
        env.steps(false),
        [
            "a.rs:6-8 here; e.rs:2 here; a.rs:-30 here -> e.rs",
            "a.rs:21-23 changed -> a.rs#1",
            "c.rs:1 gone; c.rs gone -> c.rs#0",
            "a.rs:1-2 here; d.rs here -> a.rs#0",
            "a.rs:7 changed -> ",
            "a.rs:7 here -> ",
        ]
    );
}

#[test]
fn removed_lines_of_a_later_round_are_counted_at_review_base() {
    let env = env();
    let base = env.commit(&[("a.rs", Some(&with(20, &[])))]);
    let one = env.commit(&[("a.rs", Some(&with(20, &[(1, ""), (2, "")])))]);
    let two = env.commit(&[("a.rs", Some(&with(20, &[(1, ""), (2, ""), (10, "")])))]);
    env.built(&base, &two);
    env.toured(
        &format!("head: {one}\n"),
        &format!(
            "### 1. A\nhunks: `a.rs:-10`\nat: {two}\n### 2. B\nhunks: `a.rs:-1-2`\nat: {one}\n"
        ),
    );
    assert_eq!(
        env.steps(true),
        ["a.rs:-10 here -> a.rs#1", "a.rs:-1-2 here -> a.rs#0"]
    );
    assert_eq!(
        env.steps(false),
        ["a.rs:-10 here -> a.rs#0", "a.rs:-1-2 here -> "]
    );
}

#[test]
fn a_build_is_asked_for_a_tour_only_where_its_code_is_reviewed() {
    let env = env();
    let space = env.space.spaces().default_space().clone();
    let put = |project: &str, name: &str, text: &str| {
        let path = format!("projects/{project}/plans/p/{name}");
        env.space.put(&path, text);
        path
    };
    let on = CodeReviewSettings::default();
    let off = CodeReviewSettings {
        tour: false,
        ..on.clone()
    };
    let arguments = |path: &str, settings: &CodeReviewSettings| {
        let next = space.with_tour(
            space.for_claude(path).unwrap(),
            settings,
            &AgentsSettings::default(),
        );
        let file = env.space.dir().join(path).display().to_string();
        next.to_string().replace(&file, "FILE")
    };
    let ticket = "---\ntype: ticket\nid: TICK-001\nstatus: todo\n---\n# T\n";
    let small = "---\ntype: plan\nsize: small\nstage: grilled\n---\n# P\n";

    for (path, asked) in [
        (put("aeris", "tickets/TICK-001.md", ticket), true),
        (put("app", "tickets/TICK-001.md", ticket), false),
        (put("none", "tickets/TICK-001.md", ticket), false),
    ] {
        let expected = if asked {
            "/sw:build \"FILE\" tour"
        } else {
            "/sw:build \"FILE\""
        };
        assert_eq!(arguments(&path, &on), expected, "{path}");
        assert_eq!(arguments(&path, &off), "/sw:build \"FILE\"", "{path}");
    }
    let plan = "projects/aeris/plans/small/plan.md";
    env.space.put(plan, small);
    assert_eq!(arguments(plan, &on), "/sw:build \"FILE\" tour");
    env.space.put(plan, &small.replace("grilled", "draft"));
    assert_eq!(arguments(plan, &on), "/sw:grill \"FILE\"");

    let agents = AgentsSettings::default();
    let next = space.with_tour(space.for_claude(TICKET).unwrap(), &on, &agents);
    let skills = Path::new("/skills");
    let prompt = prompt_for(AgentKind::OpenCode, &next, &agents, skills, Some(skills)).unwrap();
    let skill = skills.join("build").join("SKILL.md");
    let file = env.space.dir().join(TICKET);
    assert_eq!(
        prompt,
        format!(
            "Read the skill at {} and follow it, with the arguments \"{}\" tour.",
            skill.display(),
            file.display()
        )
    );
}
