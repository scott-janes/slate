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

    let err = Syncs::default().sync(&config, "notes").unwrap_err();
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

    let out = Syncs::default().sync(&config, "notes").unwrap();
    assert!(out.pulled, "pulled the remote commit");
    assert!(!out.pushed, "nothing local to push");
    assert_eq!(out.behind, 1);
    assert!(root.join("notes/c.md").is_file());

    // A local commit goes out on the next sync.
    std::fs::write(root.join("notes/d.md"), "# D\n").unwrap();
    git(&root.join("notes"), &["add", "-A"]);
    git(&root.join("notes"), &["commit", "--quiet", "-m", "Local"]);
    let out = Syncs::default().sync(&config, "notes").unwrap();
    assert!(!out.pulled);
    assert!(out.pushed);
    assert_eq!(out.ahead, 1);
    let info = notes(&config).history_info().unwrap();
    assert_eq!((info.ahead, info.behind), (0, 0), "caught up after pushing");
}

#[test]
fn sync_puts_changes_to_one_page_together_only_when_they_are_in_different_places() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    git_space(root);
    bare_remote(root);
    let config = config_with_space(root);

    // The remote moved (another clone) and so did the Space, on the same Page.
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
    std::fs::write(clone.join("d.md"), "# Theirs\n").unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "--quiet", "-m", "From elsewhere"]);
    git(&clone, &["push", "--quiet"]);

    std::fs::write(root.join("notes/d.md"), "# Mine\n").unwrap();
    git(&root.join("notes"), &["add", "-A"]);
    git(&root.join("notes"), &["commit", "--quiet", "-m", "Local"]);

    let err = Syncs::default().sync(&config, "notes").unwrap_err();
    assert!(err.contains("d.md changed in the same place"), "{err}");
    // Nothing was merged: the local commit and Page are as they were.
    let mine = std::fs::read_to_string(root.join("notes/d.md")).unwrap();
    assert_eq!(mine, "# Mine\n");
    let info = notes(&config).history_info().unwrap();
    assert!(info.upstream);
    assert_eq!((info.ahead, info.behind), (1, 1), "as fetched");

    // Mine elsewhere instead: both are kept.
    git(&root.join("notes"), &["mv", "d.md", "e.md"]);
    git(
        &root.join("notes"),
        &["commit", "--quiet", "--amend", "-m", "Local"],
    );
    let out = Syncs::default().sync(&config, "notes").unwrap();
    assert!(out.pulled && out.pushed);
    let read = |page: &str| std::fs::read_to_string(root.join("notes").join(page)).unwrap();
    assert_eq!(
        (read("d.md"), read("e.md")),
        ("# Theirs\n".into(), "# Mine\n".into())
    );
}

/// Names `notes` in `[history] auto_sync_spaces`.
fn auto_sync_notes(config: &SpacesConfig) {
    let mut settings = config.load_settings().unwrap();
    settings.history.auto_sync_spaces = vec!["notes".to_string()];
    config.save_settings(&settings).unwrap();
}

#[test]
fn auto_sync_leaves_a_space_alone_until_it_is_asked_for() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    git_space(root);
    bare_remote(root);
    let config = config_with_space(root);
    std::fs::write(root.join("notes/d.md"), "# D\n").unwrap();
    git(&root.join("notes"), &["add", "-A"]);
    git(&root.join("notes"), &["commit", "--quiet", "-m", "Local"]);
    let syncs = Syncs::default();

    assert_eq!(syncs.auto(&config, "notes"), None);
    assert_eq!(notes(&config).history_info().unwrap().ahead, 1);

    auto_sync_notes(&config);
    assert_eq!(syncs.auto(&config, "notes"), Some(Ok(())));
    assert_eq!(notes(&config).history_info().unwrap().ahead, 0);
}

#[test]
fn auto_sync_says_a_problem_once_and_says_nothing_offline() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    git_space(root);
    bare_remote(root);
    let config = config_with_space(root);
    auto_sync_notes(&config);
    let space = root.join("notes");
    let remote = root.join("remote.git");
    let point_at = |url: &str| git(&space, &["remote", "set-url", "origin", url]);
    let syncs = Syncs::default();

    // Offline: nothing listens on port 1.
    point_at("http://127.0.0.1:1/x.git");
    assert_eq!(syncs.auto(&config, "notes"), Some(Err(None)));

    // Gone: said the first time only, and again after it worked once.
    let gone = root.join("gone.git");
    point_at(gone.to_str().unwrap());
    let Some(Err(Some(said))) = syncs.auto(&config, "notes") else {
        panic!("the first refusal is a toast");
    };
    assert!(said.starts_with("Auto-sync notes: "), "{said}");
    assert_eq!(syncs.auto(&config, "notes"), Some(Err(None)));
    point_at(remote.to_str().unwrap());
    assert_eq!(syncs.auto(&config, "notes"), Some(Ok(())));
    point_at(gone.to_str().unwrap());
    assert!(matches!(syncs.auto(&config, "notes"), Some(Err(Some(_)))));
}

#[test]
fn a_clone_that_cant_be_added_leaves_no_folder_behind() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    git_space(root);
    bare_remote(root);
    let config = config_with_space(root);
    let folder = root.join("second");
    let url = root.join("remote.git").display().to_string();

    clone_space(&config, "notes", &folder, &url).unwrap_err();
    assert!(!folder.exists(), "`notes` is taken, so nothing was cloned");

    let spaces = clone_space(&config, "second", &folder, &url).unwrap();
    assert!(spaces.iter().any(|s| s.name == "second"));
    assert!(folder.join(".git").exists());
}

#[test]
fn on_a_new_machine_the_missing_space_is_cloned_from_its_remote() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    git_space(root);
    bare_remote(root);
    let url = root.join("remote.git").display().to_string();
    // No config file there yet: the built-in `chalk`, with no folder.
    let config = SpacesConfig::new(root.join("new/config"), root.join("new/home"))
        .with_cache_root(root.join("new/cache"))
        .with_data_root(root.join("new/data"));
    let chalk = root.join("new/home/chalk");

    let wrong = root.join("no-such.git").display().to_string();
    clone_missing_space(&config, "chalk", &wrong).unwrap_err();
    assert!(!chalk.exists(), "a failed clone leaves nothing behind");

    clone_missing_space(&config, "chalk", &url).unwrap();

    let view = space(&config, "chalk", None, AppMode::Today).unwrap();
    assert!(view.exists);
    assert_eq!(view.pages, ["b.md", "plans/a.md"]);
    let info = WindowSpace::new(&config, "chalk", None)
        .history_info()
        .unwrap();
    assert!(info.repo && info.remote && info.upstream, "ready to sync");

    let again = clone_missing_space(&config, "chalk", &url).unwrap_err();
    assert!(again.contains("it isn't an empty folder"), "{again}");
}

/// Claude's change to `plans/a.md`, a ticket now, committed in `space`.
fn claude_changes_a_ticket(space: &std::path::Path) {
    let ticket = "---\ntype: ticket\nstatus: todo\n---\n# A\n\nMore.\n";
    std::fs::write(space.join("plans/a.md"), ticket).unwrap();
    git(space, &["add", "-A"]);
    git(
        space,
        &["commit", "--quiet", "-m", "slate (claude): 1 page"],
    );
}

#[test]
fn what_is_accepted_here_goes_out_in_one_commit_and_frees_the_card_elsewhere() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    git_space(root);
    bare_remote(root);
    let config = config_with_space(root);
    let space = root.join("notes");
    claude_changes_a_ticket(&space);
    std::fs::write(space.join("b.md"), "# B\n\nMore.\n").unwrap();
    git(&space, &["add", "-A"]);
    git(
        &space,
        &["commit", "--quiet", "-m", "slate (claude): 1 page"],
    );
    let history = Mutex::new(AutoCommit::default());
    share_reviews(&config, &history, "notes").unwrap();
    history.locked().flush();
    Syncs::default().sync(&config, "notes").unwrap();
    let other = SpacesConfig::new(root.join("new/config"), root.join("new/home"))
        .with_cache_root(root.join("new/cache"))
        .with_data_root(root.join("new/data"));
    let url = root.join("remote.git").display().to_string();
    clone_missing_space(&other, "chalk", &url).unwrap();
    let there = WindowSpace::new(&other, "chalk", None);
    assert!(there.review_gate().contains("plans/a.md"));

    let now = slate_core::presence::now_seconds();
    for page in ["plans/a.md", "b.md"] {
        notes(&config).review_accept(page, None, now, &[]).unwrap();
        share_reviews(&config, &history, "notes").unwrap();
    }
    let made: Vec<String> = history
        .locked()
        .flush()
        .into_iter()
        .map(|f| f.result.unwrap().unwrap().subject)
        .collect();
    Syncs::default().sync(&config, "notes").unwrap();
    Syncs::default().sync(&other, "chalk").unwrap();

    assert_eq!(made, ["slate: reviewed 2 pages"]);
    assert!(there.review_gate().is_empty());
}

#[test]
fn with_auto_commit_off_the_lists_wait_for_the_users_own_commit() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    git_space(root);
    bare_remote(root);
    let config = config_with_space(root);
    let mut settings = config.load_settings().unwrap();
    settings.history.off = vec!["notes".to_string()];
    config.save_settings(&settings).unwrap();
    let history = Mutex::new(AutoCommit::default());

    share_reviews(&config, &history, "notes").unwrap();

    assert!(history.locked().is_empty());
    assert!(root.join("notes/.slate/reviewed").is_dir());
    let state = notes(&config).git_state().unwrap().unwrap();
    assert_eq!(state.uncommitted, 0, "no uncommitted Page");
}

#[test]
fn a_sync_asked_for_commits_what_waits_as_whoever_changed_it() {
    use crate::app::sync::commit_waiting;
    for auto_commit in [true, false] {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path();
        git_space(root);
        bare_remote(root);
        let config = config_with_space(root);
        if !auto_commit {
            let mut settings = config.load_settings().unwrap();
            settings.history.off = vec!["notes".to_string()];
            config.save_settings(&settings).unwrap();
        }
        let space = config.load().unwrap().get(Some("notes")).unwrap().clone();
        let watcher = Watcher::start(
            &space,
            std::time::Duration::from_secs(60),
            Arc::new(slate_core::watcher::ManualTiming::new()),
            |_| {},
        )
        .unwrap();
        // Typed in slate and synced at once: the watcher hasn't reported it.
        let window = WindowSpace::new(&config, "notes", Some(&watcher));
        window.create_page("typed.md").unwrap();
        std::fs::write(root.join("notes/vim.md"), "# Vim\n").unwrap();
        let history = Mutex::new(AutoCommit::default());

        commit_waiting(&config, &history, Some(&watcher), "notes").unwrap();
        let out = Syncs::default().sync(&config, "notes").unwrap();

        assert!(out.pushed);
        let by = |page: &str| window.page_history(page).unwrap()[0].by;
        assert_eq!(by("typed.md"), By::You, "auto-commit: {auto_commit}");
        assert_eq!(by("vim.md"), By::Outside, "auto-commit: {auto_commit}");
        assert_eq!(window.git_state().unwrap().unwrap().uncommitted, 0);
    }
}

#[test]
fn nothing_is_committed_for_a_sync_with_no_remote() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    git_space(root);
    let config = config_with_space(root);
    std::fs::write(root.join("notes/c.md"), "# C\n").unwrap();

    crate::app::sync::commit_waiting(&config, &Mutex::new(AutoCommit::default()), None, "notes")
        .unwrap();

    assert_eq!(notes(&config).git_state().unwrap().unwrap().uncommitted, 1);
}
