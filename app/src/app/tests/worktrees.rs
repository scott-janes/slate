//! Build in a worktree: a ready ticket of a plan whose other ticket is in
//! progress runs in its own worktree (real git in a temp repo), in a
//! terminal titled with its id, in a session of its own.

use super::agents::{agent_env, give_repo};
use super::*;

fn git(dir: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=T",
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

/// Plan v1 in project `p` (a git repo on `main`): TICK-020 in Doing,
/// TICK-021 ready, TICK-022 waiting on TICK-020.
fn setup(root: &std::path::Path) -> std::path::PathBuf {
    let space = root.join("notes/plans/v1");
    std::fs::create_dir_all(space.join("tickets")).unwrap();
    std::fs::write(
        space.join("plan.md"),
        "---\ntype: plan\nproject: p\n---\n# V1\n",
    )
    .unwrap();
    let ticket = |n: u32, front: &str| {
        std::fs::write(
            space.join(format!("tickets/TICK-0{n}-t.md")),
            format!("---\ntype: ticket\nid: TICK-0{n}\n{front}---\n# TICK-0{n}: T\n"),
        )
        .unwrap();
    };
    ticket(20, "status: doing\n");
    ticket(21, "status: todo\n");
    ticket(22, "status: todo\nblocked_by: [TICK-020]\n");
    let repo = give_repo(root);
    git(&repo, &["init", "--quiet", "--initial-branch=main"]);
    std::fs::write(repo.join("readme"), "r").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "--quiet", "-m", "Start"]);
    repo
}

#[test]
fn a_ready_ticket_builds_in_its_worktree_titled_in_a_session_of_its_own() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let repo = setup(root.path());
    let ticket = "plans/v1/tickets/TICK-021-t.md";

    let req = notes(&config)
        .prepare_run(ticket, None, None, RunFor::Worktree, &env)
        .unwrap();

    let dir = repo.join(".worktrees/v1-TICK-021");
    assert!(dir.join("readme").is_file(), "the worktree is made");
    let text = std::fs::read_to_string(root.path().join("notes").join(ticket)).unwrap();
    assert!(
        text.contains("branch: feat/v1-21-t\n"),
        "its branch is written for its build: {text}"
    );
    assert_eq!(req.cwd, dir);
    assert_eq!(req.worktree.as_deref(), Some(dir.as_path()));
    assert_eq!(req.mode, RunMode::Terminal);
    assert_eq!(req.title.as_deref(), Some("TICK-021"));
    assert_eq!(req.ticket.as_deref(), Some(ticket));
    let Some(slate_core::agents::SessionUse::New(id)) = &req.session else {
        panic!("a new session: {:?}", req.session);
    };
    // Kept as the ticket's own (its uid's), not the plan's.
    let text = std::fs::read_to_string(root.path().join("notes").join(ticket)).unwrap();
    let uid = text
        .lines()
        .find_map(|l| l.strip_prefix("uid: "))
        .expect("the ticket gets a uid");
    let log = notes(&config).run_log();
    assert_eq!(log.current(uid).map(|s| s.id), Some(id.clone()));
    assert_eq!(
        notes(&config)
            .with(|s| Ok::<_, String>(s.agent_session("plans/v1/plan.md", &log)))
            .unwrap(),
        None
    );

    // Again: the same worktree, resuming its session.
    let again = notes(&config)
        .prepare_run(ticket, None, None, RunFor::Worktree, &env)
        .unwrap();
    assert_eq!(again.cwd, dir);
    assert_eq!(
        again.session,
        Some(slate_core::agents::SessionUse::Resume(id.clone()))
    );
}

#[test]
fn a_ticket_waiting_on_the_one_in_progress_never_builds_in_a_worktree() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let repo = setup(root.path());

    let err = notes(&config)
        .prepare_run(
            "plans/v1/tickets/TICK-022-t.md",
            None,
            None,
            RunFor::Worktree,
            &env,
        )
        .unwrap_err();
    assert_eq!(err, "waits for TICK-020 (building)");
    let doing = notes(&config)
        .prepare_run(
            "plans/v1/tickets/TICK-020-t.md",
            None,
            None,
            RunFor::Worktree,
            &env,
        )
        .unwrap_err();
    assert_eq!(doing, "TICK-020 is in progress: Build anyway runs it again");
    assert!(!repo.join(".worktrees").exists());
}

/// T3 Code has no terminal mode: its worktree build runs headless (in
/// the panel), still in the worktree and the ticket's own session.
#[test]
fn a_t3_worktree_build_runs_headless() {
    use std::os::unix::fs::PermissionsExt;

    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let repo = setup(root.path());
    let bin = root.path().join("bin/t3");
    std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
    std::fs::write(&bin, "#!/bin/sh\nexit 1\n").unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    for skill in ["grill", "build"] {
        let dir = root.path().join("skills").join(skill);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SKILL.md"), "# skill\n").unwrap();
    }
    let settings = Settings {
        agents: slate_core::agents::AgentsSettings {
            sw_skills: root.path().join("skills").display().to_string(),
            ..Default::default()
        },
        ..Settings::default()
    };
    config.save_settings(&settings).unwrap();
    let ticket = "plans/v1/tickets/TICK-021-t.md";

    let req = notes(&config)
        .prepare_run(
            ticket,
            Some(slate_core::agents::AgentKind::T3),
            None,
            RunFor::Worktree,
            &env,
        )
        .unwrap();
    assert_eq!(req.mode, RunMode::Headless);
    assert_eq!(req.cwd, repo.join(".worktrees/v1-TICK-021"));
    assert_eq!(req.ticket.as_deref(), Some(ticket));
}
