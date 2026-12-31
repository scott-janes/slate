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
/// the panel), still in the worktree and the ticket's own session. slate
/// doesn't limit its tools, so neither its first prompt nor a resumed one
/// forbids the shell a build needs.
#[test]
fn a_t3_worktree_build_runs_headless() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let repo = setup(root.path());
    crate::agent::fake::cli_stub(&root.path().join("bin"), "t3");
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
    let prompt = format!(
        "Read the skill at {} and follow it, with the argument \"{}\".\n\n\
         slate started this T3 Code thread. Put any question you would ask in chat \
         in a question round (a grill round Page) and wait for it with \
         wait_for_answers, so it shows in slate. Your tools work as usual, the shell \
         too, under T3 Code's own permissions.",
        root.path().join("skills/build/SKILL.md").display(),
        root.path().join("notes").join(ticket).display()
    );
    assert_eq!(req.prompt.replace('\\', "/"), prompt.replace('\\', "/"));

    // Run again once T3 Code has named the ticket's thread.
    let text = std::fs::read_to_string(root.path().join("notes").join(ticket)).unwrap();
    let uid = text.lines().find_map(|l| l.strip_prefix("uid: ")).unwrap();
    slate_core::runs::RunLog::new(config.runs_dir())
        .set_current(
            uid,
            Some(&slate_core::agents::AgentSession {
                agent: slate_core::agents::AgentKind::T3,
                id: "th-1".into(),
            }),
        )
        .unwrap();
    let again = notes(&config)
        .prepare_run(
            ticket,
            Some(slate_core::agents::AgentKind::T3),
            None,
            RunFor::Worktree,
            &env,
        )
        .unwrap();
    assert_eq!(again.session, Some(SessionUse::Resume("th-1".into())));
    assert_eq!(again.prompt, req.prompt);
}

/// Send answers to a T3 Code thread: the same note as its other runs.
#[test]
fn send_answers_with_t3_code_does_not_forbid_the_shell() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    setup(root.path());
    crate::agent::fake::cli_stub(&root.path().join("bin"), "t3");
    let settings = Settings {
        agents: slate_core::agents::AgentsSettings {
            sw_skills: root.path().join("skills").display().to_string(),
            ..Default::default()
        },
        ..Settings::default()
    };
    config.save_settings(&settings).unwrap();
    let grill = root.path().join("notes/plans/v1/grill");
    std::fs::create_dir_all(&grill).unwrap();
    std::fs::write(
        grill.join("round-01.md"),
        "---\ntype: grill-round\nstatus: answered\n---\n",
    )
    .unwrap();

    let req = notes(&config)
        .prepare_run(
            "plans/v1/grill/round-01.md",
            Some(slate_core::agents::AgentKind::T3),
            None,
            RunFor::SendAnswers,
            &env,
        )
        .unwrap();

    assert_eq!(req.mode, RunMode::Headless);
    assert!(
        req.prompt
            .contains("\n\nslate started this T3 Code thread. "),
        "{}",
        req.prompt
    );
    assert!(!req.prompt.contains("no shell"), "{}", req.prompt);
    assert!(!req.prompt.contains("[slate panel run]"), "{}", req.prompt);
}
