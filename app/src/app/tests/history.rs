//! History and sync: `HistoryInfo`'s ahead/behind, and `sync` (pull then
//! push) on a real bare remote.

use super::*;

/// Runs git in `dir` as the test user, never signing.
fn git(dir: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git")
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
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The Space at `root/notes` as a git repo on `main`, with its repository
/// root at `root/notes` itself.
fn git_space(root: &std::path::Path) {
    let config = config_with_space(root);
    let space = root.join("notes");
    git(&space, &["init", "--quiet", "--initial-branch=main"]);
    git(&space, &["add", "-A"]);
    git(&space, &["commit", "--quiet", "-m", "Start"]);
    let _ = config;
}

/// A bare remote at `root/remote.git` with the Space pushed to it.
fn bare_remote(root: &std::path::Path) {
    let remote = root.join("remote.git");
    git(
        root,
        &[
            "init",
            "--quiet",
            "--bare",
            "--initial-branch=main",
            remote.to_str().unwrap(),
        ],
    );
    git(
        &root.join("notes"),
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(
        &root.join("notes"),
        &["push", "--quiet", "-u", "origin", "main"],
    );
}

#[test]
fn history_info_reports_the_upstream_and_the_counts_after_a_fetch() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    git_space(root);
    let config = config_with_space(root);

    let info = notes(&config).history_info().unwrap();
    assert!(info.repo);
    assert!(!info.remote, "no remote yet");
    assert!(!info.upstream);
    assert_eq!((info.ahead, info.behind), (0, 0));

    bare_remote(root);
    let info = notes(&config).history_info().unwrap();
    assert!(info.remote);
    assert!(info.upstream);
    assert_eq!((info.ahead, info.behind), (0, 0));
}

#[test]
fn sync_with_no_remote_says_so() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    git_space(root);
    let config = config_with_space(root);

    let err = notes(&config).sync().unwrap_err();
    assert!(err.contains("no remote"), "{err}");
}

#[test]
fn sync_pulls_a_remote_commit_and_pushes_a_local_one() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    git_space(root);
    bare_remote(root);
    let config = config_with_space(root);

    // Another machine pushes a commit through a clone of the remote.
    let other = tempfile::TempDir::new().unwrap();
    git(
        other.path(),
        &[
            "clone",
            "--quiet",
            root.join("remote.git").to_str().unwrap(),
            "clone",
        ],
    );
    let clone = other.path().join("clone");
    std::fs::write(clone.join("c.md"), "# C\n").unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "--quiet", "-m", "From elsewhere"]);
    git(&clone, &["push", "--quiet"]);

    let out = notes(&config).sync().unwrap();
    assert!(out.pulled, "pulled the remote commit");
    assert!(!out.pushed, "nothing local to push");
    assert_eq!(out.behind, 1);
    assert!(root.join("notes/c.md").is_file());

    // A local commit goes out on the next sync.
    std::fs::write(root.join("notes/d.md"), "# D\n").unwrap();
    git(&root.join("notes"), &["add", "-A"]);
    git(&root.join("notes"), &["commit", "--quiet", "-m", "Local"]);
    let out = notes(&config).sync().unwrap();
    assert!(!out.pulled);
    assert!(out.pushed);
    assert_eq!(out.ahead, 1);
    let info = notes(&config).history_info().unwrap();
    assert_eq!((info.ahead, info.behind), (0, 0), "caught up after pushing");
}

#[test]
fn sync_does_not_merge_a_diverged_branch_and_says_why() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    git_space(root);
    bare_remote(root);
    let config = config_with_space(root);

    // The remote moved (another clone) and so did the Space: diverged.
    let other = tempfile::TempDir::new().unwrap();
    git(
        other.path(),
        &[
            "clone",
            "--quiet",
            root.join("remote.git").to_str().unwrap(),
            "clone",
        ],
    );
    let clone = other.path().join("clone");
    std::fs::write(clone.join("c.md"), "# C\n").unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "--quiet", "-m", "From elsewhere"]);
    git(&clone, &["push", "--quiet"]);

    std::fs::write(root.join("notes/d.md"), "# D\n").unwrap();
    git(&root.join("notes"), &["add", "-A"]);
    git(&root.join("notes"), &["commit", "--quiet", "-m", "Local"]);

    let err = notes(&config).sync().unwrap_err();
    assert!(err.contains("local and remote both changed"), "{err}");
    // Nothing was merged: the local commit and Page are as they were, and
    // the remote's c.md wasn't checked out.
    assert!(root.join("notes/d.md").is_file());
    assert!(!root.join("notes/c.md").exists());
    let info = notes(&config).history_info().unwrap();
    assert!(info.upstream);
    assert_eq!((info.ahead, info.behind), (1, 1), "as fetched");
}
