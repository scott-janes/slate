use std::process::Command;

#[test]
fn slate_with_an_unknown_command_fails_and_shows_usage() {
    let output = Command::new(env!("CARGO_BIN_EXE_slate"))
        .arg("bogus")
        .output()
        .expect("run slate");

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("unknown command: bogus"),
        "stderr was: {stderr}"
    );
    assert!(stderr.contains("slate mcp"), "stderr was: {stderr}");
    assert!(stderr.contains("slate <slate://"), "stderr was: {stderr}");
}

/// `slate migrate-status <space> [--dry-run]` on a temp Space in git, with
/// the config, home, cache and data in temp dirs.
fn migrate(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_slate"))
        .arg("migrate-status")
        .args(args)
        .env("SLATE_CONFIG_DIR", root.join("config"))
        .env("HOME", root.join("home"))
        .env_remove("SLATE_CACHE_DIR")
        .env_remove("SLATE_DATA_DIR")
        .env_remove("LOCALAPPDATA")
        .env_remove("APPDATA")
        .env_remove("XDG_CACHE_HOME")
        .env_remove("XDG_DATA_HOME")
        .output()
        .expect("run slate migrate-status")
}

fn git(dir: &std::path::Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn migrate_status_dry_runs_then_rewrites_and_commits_once() {
    let root = tempfile::tempdir().unwrap();
    let space = root.path().join("notes");
    std::fs::create_dir_all(space.join("t")).unwrap();
    std::fs::create_dir_all(root.path().join("config")).unwrap();
    std::fs::create_dir_all(root.path().join("home")).unwrap();
    std::fs::write(
        root.path().join("config/config.toml"),
        format!(
            "[[space]]\nname = \"notes\"\npath = '{}'\n",
            space.display()
        ),
    )
    .unwrap();
    let old = "---\ntype: ticket\nstate: doing\n---\n# T\n";
    std::fs::write(space.join("t/a.md"), old).unwrap();
    std::fs::write(space.join("b.md"), "# B\n").unwrap();
    git(&space, &["init", "--quiet", "--initial-branch=main"]);
    git(&space, &["add", "-A"]);
    git(&space, &["commit", "--quiet", "-m", "Start"]);

    let dry = migrate(root.path(), &["notes", "--dry-run"]);
    assert!(dry.status.success(), "{dry:?}");
    assert_eq!(
        String::from_utf8(dry.stdout).unwrap(),
        "t/a.md\nwould rewrite 1 page(s) in notes\n"
    );
    assert_eq!(std::fs::read_to_string(space.join("t/a.md")).unwrap(), old);

    let done = migrate(root.path(), &["notes"]);
    assert!(done.status.success(), "{done:?}");
    let out = String::from_utf8(done.stdout).unwrap();
    assert!(
        out.starts_with("t/a.md\nrewrote 1 page(s) in notes\ncommitted "),
        "{out}"
    );
    assert!(out.ends_with(" slate: migrate status\n"), "{out}");
    assert_eq!(
        std::fs::read_to_string(space.join("t/a.md")).unwrap(),
        "---\ntype: ticket\nstatus: doing\n---\n# T\n"
    );
    assert_eq!(
        git(&space, &["log", "-1", "--format=%s"]),
        "slate: migrate status\n"
    );

    let again = migrate(root.path(), &["notes"]);
    assert_eq!(
        String::from_utf8(again.stdout).unwrap(),
        "rewrote 0 page(s) in notes\n"
    );

    let bad = migrate(root.path(), &[]);
    assert_eq!(bad.status.code(), Some(2));
    let missing = migrate(root.path(), &["nope"]);
    assert!(!missing.status.success());
}

#[test]
fn migrate_sessions_moves_plans_agent_session_lines_to_the_data_dir() {
    let root = tempfile::tempdir().unwrap();
    let space = root.path().join("notes");
    std::fs::create_dir_all(space.join("plans/v1")).unwrap();
    std::fs::create_dir_all(root.path().join("config")).unwrap();
    std::fs::create_dir_all(root.path().join("home")).unwrap();
    std::fs::write(
        root.path().join("config/config.toml"),
        format!(
            "[[space]]\nname = \"notes\"\npath = '{}'\n",
            space.display()
        ),
    )
    .unwrap();
    let old = "---\ntype: plan\nuid: plan0001\nagent_session: claude:s-1\n---\n# V1\n";
    std::fs::write(space.join("plans/v1/plan.md"), old).unwrap();
    let data = root.path().join("data");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_slate"))
            .arg("migrate-sessions")
            .args(args)
            .env("SLATE_CONFIG_DIR", root.path().join("config"))
            .env("HOME", root.path().join("home"))
            .env("SLATE_DATA_DIR", &data)
            .env_remove("SLATE_CACHE_DIR")
            .env_remove("LOCALAPPDATA")
            .env_remove("XDG_CACHE_HOME")
            .output()
            .expect("run slate migrate-sessions")
    };

    let dry = run(&["notes", "--dry-run"]);
    assert!(dry.status.success(), "{dry:?}");
    assert_eq!(
        String::from_utf8(dry.stdout).unwrap(),
        "plans/v1/plan.md\nwould move 1 plan(s) in notes\n"
    );
    assert_eq!(
        std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap(),
        old
    );

    let done = run(&["notes"]);
    assert!(done.status.success(), "{done:?}");
    assert_eq!(
        String::from_utf8(done.stdout).unwrap(),
        "plans/v1/plan.md\nmoved 1 plan(s) in notes\n"
    );
    assert_eq!(
        std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap(),
        "---\ntype: plan\nuid: plan0001\n---\n# V1\n"
    );
    assert_eq!(
        std::fs::read_to_string(data.join("runs/plan0001.session")).unwrap(),
        "claude:s-1\n"
    );
    assert_eq!(run(&[]).status.code(), Some(2));
}
