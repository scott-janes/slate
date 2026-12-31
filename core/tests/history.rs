//! History: auto-commit, Page history, restore, blame, remote and push,
//! against real git in temp repositories.

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use slate_core::history::{AutoCommit, By, HistoryError, PullOutcome};
use slate_core::spaces::Space;
use support::TempSpace;

/// Runs git in `dir` as the tests' own user, never signing.
fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A Space in a fresh repository with `pages` committed by the tester.
fn repo(pages: &[(&str, &str)]) -> (TempSpace, Space) {
    let env = TempSpace::new();
    git(&env.dir(), &["init", "--quiet", "--initial-branch=main"]);
    for (path, text) in pages {
        env.put(path, text);
    }
    if !pages.is_empty() {
        git(&env.dir(), &["add", "-A"]);
        git(&env.dir(), &["commit", "--quiet", "-m", "Start"]);
    }
    let space = env.spaces().default_space().clone();
    (env, space)
}

/// `subject|body lines` of the last `n` commits, newest first.
fn log(dir: &Path, n: usize) -> Vec<String> {
    git(dir, &["log", &format!("-{n}"), "--format=%s|%b%x1e"])
        .split('\x1e')
        .map(|c| c.trim().replace('\n', ","))
        .filter(|c| !c.is_empty())
        .collect()
}

const S: fn(u64) -> Duration = Duration::from_secs;

#[test]
fn pages_are_committed_once_no_change_has_come_for_the_quiet_period() {
    let (env, space) = repo(&[("a.md", "a\n")]);
    let mut auto = AutoCommit::new(S(60));
    env.put("a.md", "a2\n");
    env.put("notes/b.md", "b\n");
    auto.note(&space, "a.md", By::You, S(1000));
    auto.note(&space, "notes/b.md", By::You, S(1030));

    assert!(auto.due(S(1060)).is_empty(), "b changed 30 s ago");
    assert_eq!(log(&env.dir(), 1), vec!["Start|"]);

    let flushed = auto.due(S(1090));
    assert_eq!(flushed.len(), 1);
    assert_eq!(
        flushed[0]
            .result
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .subject,
        "slate: 2 pages"
    );
    assert_eq!(log(&env.dir(), 1), vec!["slate: 2 pages|a.md,notes/b.md"]);
    assert!(auto.is_empty());
    assert!(auto.due(S(5000)).is_empty());
}

#[test]
fn claudes_writes_are_committed_as_claudes_and_outside_changes_wait_twice_as_long() {
    let (env, space) = repo(&[("a.md", "a\n"), ("b.md", "b\n"), ("c.md", "c\n")]);
    let mut auto = AutoCommit::new(S(60));
    env.put("a.md", "mine\n");
    env.put("b.md", "claude\n");
    env.put("c.md", "vim\n");
    auto.note(&space, "a.md", By::You, S(0));
    auto.note(&space, "b.md", By::Claude, S(0));
    auto.note(&space, "c.md", By::Outside, S(0));
    assert_eq!(
        auto.outside(&space)
            .into_iter()
            .map(|(p, _)| p)
            .collect::<Vec<_>>(),
        vec!["b.md", "c.md"]
    );

    assert_eq!(auto.due(S(60)).len(), 2);
    assert_eq!(
        log(&env.dir(), 2),
        vec!["slate (claude): 1 page|b.md", "slate: 1 page|a.md"]
    );
    assert_eq!(auto.due(S(120)).len(), 1);
    assert_eq!(log(&env.dir(), 1), vec!["slate (outside): 1 page|c.md"]);
}

#[test]
fn your_change_to_a_page_claude_changed_makes_it_yours() {
    let (env, space) = repo(&[("a.md", "a\n")]);
    let mut auto = AutoCommit::new(S(60));
    env.put("a.md", "both\n");
    auto.note(&space, "a.md", By::Claude, S(0));
    auto.note(&space, "a.md", By::You, S(1));
    auto.note(&space, "a.md", By::Outside, S(2));

    auto.due(S(200));
    assert_eq!(log(&env.dir(), 1), vec!["slate: 1 page|a.md"]);
}

#[test]
fn flushing_commits_everything_waiting_and_a_page_that_didnt_change_is_no_commit() {
    let (env, space) = repo(&[("a.md", "a\n"), ("same.md", "same\n")]);
    let mut auto = AutoCommit::new(S(60));
    env.put("a.md", "a2\n");
    auto.note(&space, "a.md", By::Claude, S(0));
    auto.note(&space, "same.md", By::You, S(0));

    let flushed = auto.flush();
    assert_eq!(flushed.len(), 2);
    assert_eq!(
        log(&env.dir(), 2),
        vec!["slate (claude): 1 page|a.md", "Start|"]
    );
    assert!(auto.is_empty());
}

#[test]
fn only_the_pages_given_are_committed_whatever_else_is_staged_and_deletions_count() {
    let (env, space) = repo(&[("a.md", "a\n"), ("gone.md", "x\n")]);
    env.put("staged.md", "mine, staged\n");
    git(&env.dir(), &["add", "staged.md"]);
    env.put("a.md", "a2\n");
    std::fs::remove_file(env.dir().join("gone.md")).unwrap();

    let commit = space
        .commit_pages(&["a.md".to_string(), "gone.md".to_string()], By::You)
        .unwrap()
        .unwrap();

    assert_eq!(commit.subject, "slate: 2 pages");
    assert_eq!(commit.by, By::You);
    assert_eq!(log(&env.dir(), 1), vec!["slate: 2 pages|a.md,gone.md"]);
    let status = git(&env.dir(), &["status", "--porcelain"]);
    assert_eq!(status, "A  staged.md\n");
}

#[test]
fn a_space_in_a_folder_of_a_bigger_repository_commits_its_own_paths() {
    let env = TempSpace::new();
    let top = env.dir().parent().unwrap().to_path_buf();
    git(&top, &["init", "--quiet"]);
    env.put("plans/p.md", "p\n");
    let space = env.spaces().default_space().clone();

    space
        .commit_pages(&["plans/p.md".to_string()], By::Claude)
        .unwrap()
        .unwrap();

    assert_eq!(
        git(&top, &["log", "-1", "--name-only", "--format=%s"]).trim(),
        "slate (claude): 1 page\n\nnotes/plans/p.md"
    );
    assert_eq!(space.page_history("plans/p.md", 10).unwrap().len(), 1);
    assert_eq!(
        space.page_at("plans/p.md", "HEAD").unwrap().as_deref(),
        Some("p\n")
    );
}

#[test]
fn a_space_that_isnt_a_repository_says_so_and_create_makes_it_one() {
    let env = TempSpace::new();
    env.put("a.md", "a\n");
    let space = env.spaces().default_space().clone();
    assert!(!space.is_repo());
    assert!(space.commit_pages(&["a.md".to_string()], By::You).is_err());

    space.create().unwrap();

    assert!(space.is_repo());
    assert_eq!(env.contents("a.md"), "a\n");
    let commit = space
        .commit_pages(&["a.md".to_string()], By::You)
        .unwrap()
        .unwrap();
    assert_eq!(commit.subject, "slate: 1 page");
}

#[test]
fn a_pages_history_lists_its_commits_newest_first_with_who_made_each() {
    let (env, space) = repo(&[("plan.md", "one\n"), ("other.md", "o\n")]);
    env.put("plan.md", "two\n");
    space
        .commit_pages(&["plan.md".to_string()], By::Claude)
        .unwrap();
    env.put("other.md", "o2\n");
    space
        .commit_pages(&["other.md".to_string()], By::You)
        .unwrap();
    env.put("plan.md", "three\n");
    space
        .commit_pages(&["plan.md".to_string()], By::You)
        .unwrap();

    let history = space.page_history("plan.md", 10).unwrap();

    let shown: Vec<(By, &str, &str)> = history
        .iter()
        .map(|c| (c.by, c.subject.as_str(), c.author.as_str()))
        .collect();
    assert_eq!(
        shown,
        vec![
            (By::You, "slate: 1 page", shown[0].2),
            (By::Claude, "slate (claude): 1 page", shown[1].2),
            (By::Outside, "Start", "Tester"),
        ]
    );
    assert_eq!(history[0].short.len(), 7);
    assert_eq!(
        space
            .page_at("plan.md", &history[1].hash)
            .unwrap()
            .as_deref(),
        Some("two\n")
    );
    assert_eq!(space.page_at("nope.md", "HEAD").unwrap(), None);

    let change = space.commit_diff("plan.md", &history[1].hash).unwrap();
    assert_eq!(
        (change.before.as_str(), change.after.as_str()),
        ("one\n", "two\n")
    );
    assert_eq!(change.hunks.len(), 1);
    let first = space.commit_diff("plan.md", &history[2].hash).unwrap();
    assert_eq!(first.before, "");

    let log = space.space_history(10).unwrap();
    let shown: Vec<(&str, Vec<&str>)> = log
        .iter()
        .map(|e| {
            (
                e.commit.subject.as_str(),
                e.pages.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        vec![
            ("slate: 1 page", vec!["plan.md"]),
            ("slate: 1 page", vec!["other.md"]),
            ("slate (claude): 1 page", vec!["plan.md"]),
            ("Start", vec!["other.md", "plan.md"]),
        ]
    );
}

#[test]
fn restore_writes_the_old_text_as_a_new_commit() {
    let (env, space) = repo(&[("plan.md", "one\n")]);
    let start = space.page_history("plan.md", 1).unwrap()[0].clone();
    env.put("plan.md", "two\n");
    space
        .commit_pages(&["plan.md".to_string()], By::Claude)
        .unwrap();

    let (written, commit) = space.restore_page("plan.md", &start.hash).unwrap();

    assert_eq!(env.contents("plan.md"), "one\n");
    assert_eq!(written.text(), "one\n");
    assert_eq!(
        commit.subject,
        format!("slate: restore plan.md to {}", start.short)
    );
    assert_eq!(space.page_history("plan.md", 10).unwrap().len(), 3);
    assert!(space.restore_page("plan.md", "0123456").is_err());
}

#[test]
fn blame_names_claude_and_outside_authors_on_their_lines_but_not_you_or_uncommitted_lines() {
    let (env, space) = repo(&[("plan.md", "a\nb\nc\n")]);
    env.put("plan.md", "a\nB by claude\nc\n");
    space
        .commit_pages(&["plan.md".to_string()], By::Claude)
        .unwrap();
    env.put("plan.md", "A by you\nB by claude\nc\n");
    space
        .commit_pages(&["plan.md".to_string()], By::You)
        .unwrap();
    env.put("plan.md", "A by you\nB by claude\nc\nnot yet\n");

    let blame = space.page_blame("plan.md").unwrap();

    let shown: Vec<(usize, By, &str)> = blame
        .iter()
        .map(|l| (l.line, l.by, l.who.as_str()))
        .collect();
    assert_eq!(
        shown,
        vec![(2, By::Claude, "Claude"), (3, By::Outside, "Tester")]
    );
    assert!(blame[0].time > 0);
    assert!(space.page_blame("new.md").unwrap().is_empty());
}

#[test]
fn push_is_offered_only_with_a_remote_and_pushes_the_branch() {
    let (env, space) = repo(&[("a.md", "a\n")]);
    assert!(!space.has_remote());

    let remote = env.root().join("remote.git");
    git(
        env.root(),
        &["init", "--quiet", "--bare", remote.to_str().unwrap()],
    );
    git(
        &env.dir(),
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    assert!(space.has_remote());

    space.push().unwrap();
    env.put("a.md", "a2\n");
    space.commit_pages(&["a.md".to_string()], By::You).unwrap();
    space.push().unwrap();

    assert_eq!(
        git(&remote, &["log", "-1", "--format=%s", "main"]).trim(),
        "slate: 1 page"
    );
}

#[test]
fn a_hash_that_isnt_hex_is_refused_before_git_sees_it() {
    let (env, space) = repo(&[("plan.md", "one\n")]);
    let out = env.dir().join("out.txt");
    let injected = format!("--output={}", out.display());

    for hash in [injected.as_str(), "--all", "HEAD", "main", "abc^", ""] {
        assert!(space.commit_diff("plan.md", hash).is_err(), "{hash}");
        assert!(space.restore_page("plan.md", hash).is_err(), "{hash}");
    }
    assert!(!out.exists(), "git took the hash as an option");
    assert_eq!(env.contents("plan.md"), "one\n");
}

#[test]
fn reading_a_page_at_a_commit_refuses_a_path_outside_the_space() {
    let (_env, space) = repo(&[("plan.md", "one\n")]);

    for path in ["../secret.md", "/etc/passwd", ".git/config", "a/../../x.md"] {
        assert!(space.page_at(path, "HEAD").is_err(), "{path}");
    }
}

/// Windows can't create a file named `*.md` (the name is illegal there).
#[cfg(not(windows))]
#[test]
fn a_page_whose_name_looks_like_a_glob_commits_only_itself() {
    let (env, space) = repo(&[("a.md", "a\n"), ("*.md", "star\n")]);
    env.put("a.md", "a2\n");
    env.put("*.md", "star2\n");

    space.commit_pages(&["*.md".to_string()], By::You).unwrap();

    assert_eq!(log(&env.dir(), 1), vec!["slate: 1 page|*.md"]);
    let status = git(&env.dir(), &["status", "--porcelain"]);
    assert_eq!(status.trim(), "M a.md");
}

#[test]
fn a_commit_waits_for_another_gits_index_lock_to_go() {
    let (env, space) = repo(&[("a.md", "a\n")]);
    env.put("a.md", "a2\n");
    let lock = env.dir().join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    let held = lock.clone();
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        std::fs::remove_file(held).unwrap();
    });

    let made = space.commit_pages(&["a.md".to_string()], By::You);

    release.join().unwrap();
    assert!(made.unwrap().is_some());
    assert_eq!(log(&env.dir(), 1), vec!["slate: 1 page|a.md"]);
}

#[test]
fn pages_at_reads_many_pages_at_their_revisions_in_one_go() {
    let (env, space) = repo(&[("plan.md", "one\n"), ("notes/a.md", "a\n")]);
    env.put("plan.md", "two\n");
    space
        .commit_pages(&["plan.md".to_string()], By::Claude)
        .unwrap();

    let wanted = [
        ("plan.md", "HEAD"),
        ("plan.md", "HEAD^"),
        ("nope.md", "HEAD"),
        ("notes/a.md", "HEAD"),
    ]
    .map(|(p, r)| (p.to_string(), r.to_string()));

    assert_eq!(
        space.pages_at(&wanted).unwrap(),
        [
            Some("two\n".to_string()),
            Some("one\n".to_string()),
            None,
            Some("a\n".to_string()),
        ]
    );
    assert_eq!(space.pages_at(&[]).unwrap(), Vec::<Option<String>>::new());
}

#[test]
fn pages_at_reads_a_space_inside_a_bigger_repository() {
    // The repository is the Space's parent folder: paths are the Space's.
    let env = TempSpace::new();
    let parent = env.dir().parent().unwrap().to_path_buf();
    git(&parent, &["init", "--quiet", "--initial-branch=main"]);
    env.put("plan.md", "one\n");
    git(&parent, &["add", "-A"]);
    git(&parent, &["commit", "--quiet", "-m", "Start"]);
    let space = env.spaces().default_space().clone();

    assert_eq!(
        space
            .pages_at(&[("plan.md".to_string(), "HEAD".to_string())])
            .unwrap(),
        [Some("one\n".to_string())]
    );
}

/// A bare `remote.git` in `env`'s root holding what `space` pushed to it.
fn bare_remote(env: &TempSpace, space: &Space) -> PathBuf {
    let remote = env.root().join("remote.git");
    git(
        env.root(),
        &[
            "init",
            "--quiet",
            "--bare",
            "--initial-branch=main",
            remote.to_str().unwrap(),
        ],
    );
    git(
        &env.dir(),
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    space.push().unwrap();
    remote
}

/// A second clone of `remote` as its own Space: the other machine.
fn clone_of(remote: &Path) -> (TempSpace, Space) {
    let env = TempSpace::new();
    git(
        env.root(),
        &[
            "clone",
            "--quiet",
            remote.to_str().unwrap(),
            env.dir().to_str().unwrap(),
        ],
    );
    let space = env.spaces().default_space().clone();
    (env, space)
}

/// Commits the Space's changed `path` and pushes it, as the other machine
/// would.
fn push_change(env: &TempSpace, space: &Space, path: &str, text: &str) {
    env.put(path, text);
    space
        .commit_pages(&[path.to_string()], By::You)
        .unwrap()
        .unwrap();
    space.push().unwrap();
}

#[test]
fn fetch_and_ahead_behind_follow_the_remote() {
    let (env, space) = repo(&[("a.md", "a\n")]);
    let remote = bare_remote(&env, &space);
    let (env2, space2) = clone_of(&remote);

    assert!(space2.has_remote());
    assert!(space2.has_upstream());
    assert_eq!(space2.ahead_behind().unwrap(), (0, 0));

    push_change(&env, &space, "a.md", "a2\n");
    // Nothing fetched yet: the clone still sees the remote as it was.
    assert_eq!(space2.ahead_behind().unwrap(), (0, 0));

    space2.fetch().unwrap();
    assert_eq!(space2.ahead_behind().unwrap(), (0, 1), "behind by one");

    // A commit of its own: ahead as well as behind.
    env2.put("b.md", "b\n");
    space2
        .commit_pages(&["b.md".to_string()], By::You)
        .unwrap()
        .unwrap();
    assert_eq!(space2.ahead_behind().unwrap(), (1, 1));
}

#[test]
fn pull_fast_forwards_only_when_the_remote_moved_and_keeps_local_commits() {
    let (env, space) = repo(&[("a.md", "a\n")]);
    let remote = bare_remote(&env, &space);
    let (env2, space2) = clone_of(&remote);

    // Nothing on the remote yet: nothing to pull, nothing changed.
    let outcome = space2.pull().unwrap();
    assert_eq!(
        outcome,
        PullOutcome {
            pulled: false,
            ahead: 0,
            behind: 0
        }
    );

    // The other machine pushes: pull brings the commit down.
    push_change(&env, &space, "a.md", "a2\n");
    let outcome = space2.pull().unwrap();
    assert_eq!(
        outcome,
        PullOutcome {
            pulled: true,
            ahead: 0,
            behind: 1
        }
    );
    assert_eq!(env2.contents("a.md"), "a2\n");
    assert_eq!(space2.ahead_behind().unwrap(), (0, 0));

    // A commit of its own is kept and reported, never pulled over.
    env2.put("b.md", "b\n");
    space2
        .commit_pages(&["b.md".to_string()], By::You)
        .unwrap()
        .unwrap();
    let outcome = space2.pull().unwrap();
    assert_eq!(
        outcome,
        PullOutcome {
            pulled: false,
            ahead: 1,
            behind: 0
        }
    );
    assert_eq!(env2.contents("b.md"), "b\n");
}

#[test]
fn a_pull_both_sides_changed_on_refuses_saying_so_and_merges_nothing() {
    let (env, space) = repo(&[("a.md", "a\n")]);
    let remote = bare_remote(&env, &space);
    let (env2, space2) = clone_of(&remote);

    push_change(&env, &space, "a.md", "theirs\n");
    env2.put("a.md", "mine\n");
    space2
        .commit_pages(&["a.md".to_string()], By::You)
        .unwrap()
        .unwrap();

    let err = space2.pull().unwrap_err();
    assert!(matches!(
        err,
        HistoryError::Diverged {
            ahead: 1,
            behind: 1
        }
    ));
    assert!(
        err.to_string().contains("local and remote both changed"),
        "{err}"
    );
    assert_eq!(env2.contents("a.md"), "mine\n", "nothing was merged");
    assert_eq!(space2.ahead_behind().unwrap(), (1, 1));
}

#[test]
fn fetch_without_a_remote_is_quiet_and_a_branch_with_no_upstream_says_so() {
    let (_env, space) = repo(&[("a.md", "a\n")]);
    assert!(!space.has_remote());
    assert!(!space.has_upstream());
    space.fetch().unwrap();
    assert!(matches!(
        space.ahead_behind().unwrap_err(),
        HistoryError::NoUpstream
    ));
    assert!(matches!(
        space.pull().unwrap_err(),
        HistoryError::NoUpstream
    ));

    // A folder that isn't a repository at all: fetch has nothing to do,
    // the counts say what's wrong.
    let plain = TempSpace::new();
    let plain_space = plain.spaces().default_space().clone();
    plain_space.fetch().unwrap();
    assert!(matches!(
        plain_space.ahead_behind().unwrap_err(),
        HistoryError::NotARepo(_)
    ));
}

/// An empty bare `empty.git` in `env`'s root: a remote nothing has been
/// pushed to yet.
fn empty_remote(env: &TempSpace) -> PathBuf {
    let remote = env.root().join("empty.git");
    git(
        env.root(),
        &[
            "init",
            "--quiet",
            "--bare",
            "--initial-branch=main",
            remote.to_str().unwrap(),
        ],
    );
    remote
}

#[test]
fn remote_is_none_until_one_is_set_and_origin_answers_before_any_other() {
    let (env, space) = repo(&[("a.md", "a\n")]);
    assert_eq!(space.remote(), None);
    assert!(!space.has_remote());

    let url = env.root().join("remote.git").to_str().unwrap().to_string();
    space.set_remote(&url).unwrap();
    assert_eq!(space.remote().as_deref(), Some(url.as_str()));
    assert!(space.has_remote());

    // Another remote beside origin: origin still answers.
    let other = env.root().join("other.git").to_str().unwrap().to_string();
    git(&env.dir(), &["remote", "add", "upstream", &other]);
    assert_eq!(space.remote().as_deref(), Some(url.as_str()));

    // Setting it again changes origin's URL, not adding another remote.
    space.set_remote(&other).unwrap();
    assert_eq!(space.remote().as_deref(), Some(other.as_str()));
    let remotes = git(&env.dir(), &["remote"]);
    assert_eq!(
        remotes.lines().count(),
        2,
        "still just origin and upstream, no third: {remotes}"
    );

    // A Space whose only remote isn't called origin: the first one answers.
    let (env2, space2) = repo(&[("a.md", "a\n")]);
    let only = env2.root().join("only.git").to_str().unwrap().to_string();
    git(&env2.dir(), &["remote", "add", "upstream", &only]);
    assert_eq!(space2.remote().as_deref(), Some(only.as_str()));
}

#[test]
fn set_remote_refuses_a_space_that_isnt_a_repo_and_a_url_it_cant_read() {
    let (env, space) = repo(&[("a.md", "a\n")]);
    let url = env.root().join("remote.git").to_str().unwrap().to_string();

    // A space or a newline: git would take it as two words, or a blob of
    // them, so the URL is refused before git sees it.
    let err = space.set_remote(&format!("{url} elsewhere")).unwrap_err();
    assert!(matches!(err, HistoryError::BadUrl { .. }), "{err}");
    assert!(err.to_string().contains("space or newline"), "{err}");
    let err = space
        .set_remote(&format!("{url}\nhttps://x.git"))
        .unwrap_err();
    assert!(matches!(err, HistoryError::BadUrl { .. }), "{err}");
    assert!(matches!(
        space.set_remote("   ").unwrap_err(),
        HistoryError::BadUrl { .. }
    ));
    assert!(!space.has_remote(), "nothing was set");

    // A folder that isn't a repository at all.
    let plain = TempSpace::new();
    let plain_space = plain.spaces().default_space().clone();
    assert!(matches!(
        plain_space.set_remote(&url).unwrap_err(),
        HistoryError::NotARepo(_)
    ));
}

#[test]
fn test_remote_answers_for_a_remote_and_says_why_for_one_it_cant_reach() {
    let (env, space) = repo(&[("a.md", "a\n")]);
    let remote = bare_remote(&env, &space);
    space.test_remote(remote.to_str().unwrap()).unwrap();

    // An empty remote answers too: nothing to list is a success, so this
    // must not use `--exit-code` (which calls that a failure).
    let empty = empty_remote(&env);
    space.test_remote(empty.to_str().unwrap()).unwrap();

    // A URL that isn't there: git's own message, as an error.
    let missing = env.root().join("nope.git").to_str().unwrap().to_string();
    let err = space.test_remote(&missing).unwrap_err();
    assert!(matches!(err, HistoryError::Git { .. }), "{err}");
    assert!(err.to_string().contains("ls-remote"), "{err}");
    assert!(
        err.to_string()
            .contains("does not appear to be a git repository"),
        "{err}"
    );

    // A URL with a space in it never reaches git.
    let err = space.test_remote("/a/b c").unwrap_err();
    assert!(matches!(err, HistoryError::BadUrl { .. }), "{err}");
}

#[test]
fn clone_into_makes_a_new_space_from_a_remote_and_wont_overwrite_a_folder() {
    let (env, space) = repo(&[("a.md", "a\n")]);
    let remote = bare_remote(&env, &space);
    let url = remote.to_str().unwrap().to_string();

    // Its parents are made on the way.
    let target = env.root().join("new/cloned");
    Space::clone_into(&target, &url).unwrap();
    assert_eq!(std::fs::read_to_string(target.join("a.md")).unwrap(), "a\n");
    assert!(target.join(".git").exists(), "a repository, to be a Space");

    // An existing empty folder is fine; one with Pages in it is refused.
    let blank = env.root().join("blank");
    std::fs::create_dir_all(&blank).unwrap();
    Space::clone_into(&blank, &url).unwrap();
    assert!(blank.join("a.md").is_file());

    let full = env.root().join("full");
    std::fs::create_dir_all(&full).unwrap();
    std::fs::write(full.join("keep.md"), "mine\n").unwrap();
    let err = Space::clone_into(&full, &url).unwrap_err();
    assert!(err.to_string().contains("isn't an empty folder"), "{err}");
    assert_eq!(
        std::fs::read_to_string(full.join("keep.md")).unwrap(),
        "mine\n",
        "the folder was left as it was"
    );

    // An empty remote clones as a repository with no commits yet.
    let empty = empty_remote(&env);
    let fresh = env.root().join("fresh");
    Space::clone_into(&fresh, empty.to_str().unwrap()).unwrap();
    assert!(fresh.join(".git").exists());
    assert!(!fresh.join("a.md").exists());
}

#[test]
fn a_first_push_to_an_empty_remote_sets_the_upstream() {
    let (env, space) = repo(&[("a.md", "a\n")]);
    let remote = empty_remote(&env);
    let url = remote.to_str().unwrap().to_string();

    space.set_remote(&url).unwrap();
    assert_eq!(space.remote().as_deref(), Some(url.as_str()));
    assert!(!space.has_upstream(), "nothing pushed yet");

    space.push().unwrap();
    assert!(space.has_upstream(), "the push set the upstream");
    assert_eq!(space.ahead_behind().unwrap(), (0, 0));
    let on_remote = git(env.root(), &["--git-dir", &url, "branch", "--list"]);
    assert!(on_remote.contains("main"), "{on_remote}");
}

#[test]
fn a_branch_not_named_main_pushes_and_sets_its_own_upstream() {
    let (env, space) = repo(&[("a.md", "a\n")]);
    git(&env.dir(), &["checkout", "--quiet", "-b", "work"]);
    let remote = empty_remote(&env);
    let url = remote.to_str().unwrap().to_string();

    space.set_remote(&url).unwrap();
    space.push().unwrap();
    assert!(space.has_upstream());
    assert_eq!(space.ahead_behind().unwrap(), (0, 0));
    let on_remote = git(env.root(), &["--git-dir", &url, "branch", "--list"]);
    assert!(on_remote.contains("work"), "{on_remote}");
    assert_eq!(space.remote().as_deref(), Some(url.as_str()));
}

#[test]
fn an_unreachable_remote_is_told_from_one_that_refuses() {
    let (env, space) = repo(&[("a.md", "a\n")]);

    // Nothing listens on port 1.
    let down = space.test_remote("http://127.0.0.1:1/x.git").unwrap_err();
    assert!(down.is_unreachable(), "{down}");

    let missing = env.root().join("nowhere.git");
    let wrong = space.test_remote(missing.to_str().unwrap()).unwrap_err();
    assert!(!wrong.is_unreachable(), "{wrong}");
}
