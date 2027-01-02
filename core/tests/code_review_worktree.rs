//! A code review's own worktree, `.worktrees/review-<sha>`: made when no
//! checkout is at its last commit (`Space::review_worktree`) and removed once
//! it is approved (`Space::remove_review_worktrees`). Real git in temp
//! repositories.

mod support;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use slate_core::code_review::{ReviewEdit, ReviewHead, ReviewRange, Seen};
use slate_core::lsp::{Position, Programs, ServerSettings, Servers};
use slate_core::pages::Author;
use slate_core::runner::SystemRunner;
use slate_core::spaces::Space;
use slate_core::worktrees::WorktreeSweep;
use support::TempSpace;

const TICKETS: &str = "projects/app/plans/2026-01-14-auth/tickets";
const TICKET: &str = "projects/app/plans/2026-01-14-auth/tickets/TICK-001-login.md";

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

struct Env {
    space: TempSpace,
    repo: PathBuf,
    base: String,
    head: String,
}

/// TICK-001 waits for its review, its repository gone back to the commit
/// before: no checkout is at the last one.
fn env() -> Env {
    let space = TempSpace::new();
    space.put(
        "_config.md",
        "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app | app | on |\n",
    );
    space.put(
        "projects/app/plans/2026-01-14-auth/plan.md",
        "---\ntype: plan\nstatus: doing\n---\n# Auth\n",
    );
    let repo = space.home().join("git/app");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "--initial-branch=main"]);
    // Git for Windows would check files out with `\r\n`.
    git(&repo, &["config", "core.autocrlf", "false"]);
    std::fs::write(repo.join(".gitignore"), "target/\n").unwrap();
    std::fs::write(repo.join("a.rs"), "one\n").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "--quiet", "-m", "Start"]);
    let base = git(&repo, &["rev-parse", "HEAD"]);
    let mut env = Env {
        space,
        repo,
        head: String::new(),
        base,
    };
    env.head = env.commit("two\n");
    env.ticket("TICK-001-login", "awaiting-you", &env.head);
    env
}

impl Env {
    /// Another commit of the build's, which no checkout stays at.
    fn commit(&self, text: &str) -> String {
        git(&self.repo, &["switch", "--quiet", "main"]);
        std::fs::write(self.repo.join("a.rs"), text).unwrap();
        git(&self.repo, &["commit", "--quiet", "-am", "TICK-001: work"]);
        let head = git(&self.repo, &["rev-parse", "HEAD"]);
        git(&self.repo, &["checkout", "--quiet", "--detach", &self.base]);
        head
    }

    fn ticket(&self, stem: &str, status: &str, head: &str) {
        let id = &stem[..8];
        let base = &self.base;
        self.space.put(&format!("{TICKETS}/{stem}.md"), &format!("---\ntype: ticket\nid: {id}\nstatus: {status}\nreview_base: {base}\nreview_head: {head}\n---\n# {id}: T\n"));
    }

    fn notes(&self) -> Space {
        self.space.spaces().default_space().clone()
    }

    fn open(&self) -> ReviewHead {
        self.notes()
            .code_review_head(TICKET, false, &self.space.home(), &SystemRunner::default())
            .unwrap()
    }

    fn make(&self) -> Result<Option<PathBuf>, String> {
        let of = self.open();
        self.notes()
            .review_worktree(TICKET, &of, &SystemRunner::default())
    }

    fn at(&self, head: &str) -> PathBuf {
        self.repo
            .join(".worktrees")
            .join(format!("review-{}", &head[..7]))
    }

    fn approve(&self) {
        let seen = Seen {
            range: ReviewRange {
                base: Some(self.base.clone()),
                head: self.notes().code_reviews().unwrap()[0].range.head.clone(),
            },
            comments: Vec::new(),
        };
        let today = "2026-01-20".parse().unwrap();
        self.notes()
            .approve_code_review(TICKET, &seen, Author::User, today)
            .unwrap();
    }

    fn remove(&self) -> WorktreeSweep {
        self.remove_with(|_| true)
    }

    fn remove_with(&self, stop: impl Fn(&Path) -> bool) -> WorktreeSweep {
        let runner = SystemRunner::default();
        self.notes()
            .remove_review_worktrees(TICKET, &self.space.home(), &runner, stop)
            .unwrap()
    }

    fn listed(&self) -> usize {
        git(&self.repo, &["worktree", "list"]).lines().count() - 1
    }
}

fn real(path: &Path) -> PathBuf {
    path.canonicalize().unwrap()
}

fn removed(paths: &[PathBuf]) -> WorktreeSweep {
    WorktreeSweep {
        removed: paths.to_vec(),
        ..WorktreeSweep::default()
    }
}

#[test]
fn with_no_checkout_at_its_commit_a_review_gets_a_detached_one_used_again() {
    let env = env();
    // The repository's own hooks don't run for it, wherever they are.
    let hooks = env.repo.join("hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    let hook = "#!/bin/sh\necho ran >> \"$(git rev-parse --git-common-dir)/hooked\"\n";
    for name in [
        "post-checkout",
        "post-index-change",
        "reference-transaction",
    ] {
        std::fs::write(hooks.join(name), hook).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let all = PermissionsExt::from_mode(0o755);
            std::fs::set_permissions(hooks.join(name), all).unwrap();
        }
    }
    git(&env.repo, &["config", "core.hooksPath", "hooks"]);
    assert_eq!(env.open().checkout, None);

    let made = env.make().unwrap().unwrap();

    let at = env.at(&env.head);
    assert_eq!(real(&made), real(&at));
    assert_eq!(std::fs::read_to_string(at.join("a.rs")).unwrap(), "two\n");
    assert_eq!(git(&at, &["rev-parse", "HEAD"]), env.head);
    assert_eq!(git(&at, &["branch", "--show-current"]), "");
    assert!(!env.repo.join(".git/hooked").exists());
    // The user's checkout is as it was, and doesn't show it.
    assert_eq!(git(&env.repo, &["rev-parse", "HEAD"]), env.base);
    assert_eq!(git(&env.repo, &["status", "--porcelain"]), "?? hooks/");

    std::fs::write(at.join("kept"), "").unwrap();
    assert_eq!(env.make(), Ok(Some(made)));
    assert!(at.join("kept").exists());
    assert_eq!(env.listed(), 1);
}

#[test]
fn windows_opening_one_review_at_once_share_its_worktree() {
    let env = env();
    let of = env.open();
    let space = env.notes();
    let made: Vec<_> = std::thread::scope(|scope| {
        let open = || space.review_worktree(TICKET, &of, &SystemRunner::default());
        let windows: Vec<_> = (0..4).map(|_| scope.spawn(open)).collect();
        windows.into_iter().map(|w| w.join().unwrap()).collect()
    });
    let at = real(&env.at(&env.head));
    for one in made {
        assert_eq!(real(&one.unwrap().unwrap()), at);
    }
    assert_eq!(env.listed(), 1);
}

#[test]
fn what_isnt_the_reviews_own_worktree_is_neither_used_nor_touched() {
    let env = env();
    let at = env.at(&env.head);
    let name = at.file_name().unwrap().to_string_lossy().into_owned();
    let add = |args: &[&str]| {
        let add = ["worktree", "add", "--quiet"];
        git(&env.repo, &[&add, args].concat());
    };
    let path = at.to_str().unwrap();
    let refused = |why: &str| {
        let unused = format!(".worktrees/{name} isn't used: {why}");
        assert_eq!(env.make(), Err(unused));
    };
    let clear = || git(&env.repo, &["worktree", "remove", path]);

    std::fs::create_dir_all(&at).unwrap();
    std::fs::write(at.join("mine"), "mine").unwrap();
    refused("it is no worktree of this repo");
    assert_eq!(std::fs::read_to_string(at.join("mine")).unwrap(), "mine");
    std::fs::remove_dir_all(&at).unwrap();

    add(&["--detach", path, &env.base]);
    refused("it is at another commit");
    assert_eq!(git(&at, &["rev-parse", "HEAD"]), env.base);
    clear();

    add(&["-b", "own", path, &env.head]);
    refused("it is on a branch");
    clear();

    add(&["--detach", "--lock", path, &env.head]);
    refused("it is locked, or was never finished");
    git(&env.repo, &["worktree", "unlock", path]);
    clear();

    #[cfg(unix)]
    {
        let elsewhere = env.space.home().join("elsewhere");
        add(&["--detach", elsewhere.to_str().unwrap(), &env.head]);
        std::os::unix::fs::symlink(&elsewhere, &at).unwrap();
        refused("it is no worktree of this repo");
        // Nor is it removed as one.
        env.approve();
        let swept = env.remove();
        assert!(swept.removed.is_empty(), "{swept:?}");
        assert!(elsewhere.join("a.rs").exists() && at.is_symlink());
        env.ticket("TICK-001-login", "awaiting-you", &env.head);

        let worktrees = env.repo.join(".worktrees");
        std::fs::remove_dir_all(&worktrees).unwrap();
        let out = env.space.home().join("out");
        std::fs::create_dir_all(&out).unwrap();
        std::os::unix::fs::symlink(&out, &worktrees).unwrap();
        let link = ".worktrees in the repo isn't a folder";
        assert_eq!(env.make(), Err(link.to_string()));
        assert_eq!(out.read_dir().unwrap().count(), 0);
    }
}

#[test]
fn one_deleted_by_hand_is_made_again() {
    let env = env();
    env.make().unwrap();
    std::fs::remove_dir_all(env.at(&env.head)).unwrap();
    env.make().unwrap().unwrap();
    assert!(env.at(&env.head).join("a.rs").is_file());
    std::fs::remove_dir_all(env.repo.join(".worktrees")).unwrap();
    env.make().unwrap().unwrap();
    assert_eq!(env.listed(), 1);
}

#[cfg(unix)]
#[test]
fn one_deleted_by_hand_is_made_again_in_a_repo_reached_through_a_link() {
    let env = env();
    let real = env.space.home().join("real");
    std::fs::rename(&env.repo, &real).unwrap();
    std::os::unix::fs::symlink(&real, &env.repo).unwrap();
    env.make().unwrap();
    std::fs::remove_dir_all(env.repo.join(".worktrees")).unwrap();
    env.make().unwrap().unwrap();
    assert!(env.at(&env.head).join("a.rs").is_file());
    assert_eq!(env.listed(), 1);
}

#[test]
fn when_git_cant_make_it_the_reason_is_gits() {
    let env = env();
    // The user's own filters are used, and one fails.
    git(&env.repo, &["config", "filter.big.smudge", "false"]);
    git(&env.repo, &["config", "filter.big.required", "true"]);
    std::fs::write(env.repo.join(".git/info/attributes"), "a.rs filter=big\n").unwrap();

    let why = env.make().unwrap_err();

    assert!(why.contains("smudge filter"), "{why}");
    assert!(!why.contains("hooksPath"), "{why}");
}

#[test]
fn approving_removes_the_worktrees_of_every_round_and_what_git_ignores_in_them() {
    let env = env();
    let today = "2026-01-20".parse().unwrap();
    let said = |edit: ReviewEdit| {
        env.notes()
            .edit_code_review(TICKET, &edit, Author::User, today)
            .unwrap()
    };
    // Each round's commit is known by what the review's Page says of it.
    let first = env.head.clone();
    env.make().unwrap();
    said(ReviewEdit::Comment {
        location: None,
        quote: None,
        at: first.clone(),
        text: "NBD: Why?".into(),
    });
    let second = env.commit("three\n");
    env.ticket("TICK-001-login", "awaiting-you", &second);
    env.make().unwrap();
    said(ReviewEdit::Viewed {
        path: "a.rs".into(),
        viewed: true,
        at: second.clone(),
    });
    let third = env.commit("four\n");
    env.ticket("TICK-001-login", "awaiting-you", &third);
    env.make().unwrap();
    // Another's, which isn't of this review.
    let other = env.commit("five\n");
    let others = env.at(&other);
    let at = others.to_str().unwrap();
    git(
        &env.repo,
        &["worktree", "add", "--quiet", "--detach", at, &other],
    );
    let last = env.at(&third);
    std::fs::create_dir_all(last.join("target/debug")).unwrap();
    std::fs::write(last.join("target/debug/cache"), "left by a server").unwrap();

    // While it waits they stay.
    assert_eq!(env.remove(), WorktreeSweep::default());
    env.approve();
    let stopped = RefCell::new(Vec::new());
    let mut swept = env.remove_with(|at| {
        assert!(at.is_dir());
        stopped.borrow_mut().push(at.to_path_buf());
        true
    });

    swept.removed.sort();
    let mut all = [first, second, third].map(|sha| env.at(&sha));
    all.sort();
    assert_eq!(swept, removed(&all));
    assert!(all.iter().all(|at| !at.exists()));
    let mut stopped = stopped.into_inner();
    stopped.sort();
    assert_eq!(stopped, all);
    assert!(others.is_dir());
    assert_eq!(env.listed(), 1);
    assert_eq!(env.remove(), WorktreeSweep::default());
}

#[test]
fn one_with_uncommitted_changes_is_kept() {
    let env = env();
    env.make().unwrap();
    let at = env.at(&env.head);
    env.approve();
    let kept = WorktreeSweep {
        dirty: vec![at.clone()],
        ..WorktreeSweep::default()
    };

    std::fs::write(at.join("a.rs"), "mine\n").unwrap();
    assert_eq!(env.remove(), kept);
    git(&at, &["checkout", "--quiet", "a.rs"]);
    // Also a new file, for a user whose git doesn't say so.
    git(&env.repo, &["config", "status.showUntrackedFiles", "no"]);
    std::fs::write(at.join("notes"), "mine\n").unwrap();
    assert_eq!(env.remove(), kept);
    assert!(at.join("notes").exists());

    // Committed there, it is the user's too, and said.
    git(&at, &["add", "-A"]);
    git(&at, &["commit", "--quiet", "-m", "Mine"]);
    let swept = env.remove();
    let name = at.file_name().unwrap().to_string_lossy();
    assert_eq!(
        swept.errors,
        [format!("{name} not removed: it is at another commit")]
    );
    assert!(at.join("notes").exists());
}

#[test]
fn one_another_review_waits_at_or_a_server_wont_leave_is_kept() {
    let env = env();
    env.make().unwrap();
    let at = env.at(&env.head);
    env.ticket("TICK-002-logout", "awaiting-you", &env.head);
    env.approve();
    let never = |_: &Path| panic!("its servers go on");
    assert_eq!(env.remove_with(never), WorktreeSweep::default());
    assert!(at.is_dir());

    env.ticket("TICK-002-logout", "done", &env.head);
    let name = at.file_name().unwrap().to_string_lossy();
    assert_eq!(
        env.remove_with(|_| false).errors,
        [format!(
            "{name} not removed: a language server still runs in it"
        )]
    );
    assert!(at.is_dir());
    assert_eq!(env.remove(), removed(&[at]));
}

#[test]
fn a_review_approved_while_it_opened_gets_no_worktree() {
    let env = env();
    let of = env.open();
    env.approve();
    let runner = SystemRunner::default();
    assert_eq!(env.notes().review_worktree(TICKET, &of, &runner), Ok(None));
    assert!(!env.repo.join(".worktrees").exists());
}

#[test]
fn a_language_server_runs_in_it_and_is_gone_before_it_is_removed() {
    let env = env();
    let says = env.space.home().join("says.json");
    std::fs::write(&says, r#"{ "hover": { "0:0": { "contents": "yes" } } }"#).unwrap();
    let fake = env!("CARGO_BIN_EXE_fake-lsp");
    let server = ServerSettings {
        command: format!("\"{fake}\" \"{}\"", says.display()),
        off: false,
    };
    let settings = BTreeMap::from([("rust-analyzer".to_string(), server)]);
    let programs = Programs {
        home: env.space.home(),
        path: String::new(),
        extra: Vec::new(),
    };
    let servers = Arc::new(Servers::default());
    let mut of = env.open();
    of.checkout = env.make().unwrap();
    let turn = servers.turn("main");
    let opened = servers.open("main", turn, &of, &settings, &programs);
    assert_eq!(opened.paths, ["a.rs"]);
    let at = Position { line: 1, column: 0 };
    assert_eq!(servers.hover("main", "a.rs", at).unwrap().len(), 1);
    let runs = || {
        let lock = std::fs::File::open(env.space.home().join("says.json.lock"));
        lock.unwrap().try_lock().is_err()
    };
    assert!(runs());
    env.approve();

    let swept = env.remove_with(|at| {
        let left = servers.leave(at);
        assert!(left && !runs());
        left
    });

    assert_eq!(swept, removed(&[env.at(&env.head)]));
    assert_eq!(servers.hover("main", "a.rs", at).unwrap(), []);
}
