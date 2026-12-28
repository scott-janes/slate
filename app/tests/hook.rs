//! `slate hook <event>`: Claude Code's hooks (the sw plugin's
//! `hooks/hooks.json`) tell slate a session is working, waiting or gone.
//! Spawns the binary with the config, home, cache and data in temp dirs and
//! Claude Code's JSON payload on stdin.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use slate_core::activity::{ActivityState, read};
use slate_core::agents::{AgentKind, RunMode};
use slate_core::runs::{RunLog, RunRecord};

fn hook(root: &Path, args: &[&str], payload: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_slate"))
        .arg("hook")
        .args(args)
        .env("SLATE_CONFIG_DIR", root.join("config"))
        .env("HOME", root.join("home"))
        .env("SLATE_CACHE_DIR", root.join("cache"))
        .env("SLATE_DATA_DIR", root.join("data"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run slate hook");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn ticket_run(session: &str) -> RunRecord {
    RunRecord {
        id: 1,
        space: "chalk".into(),
        page: "plans/v1/tickets/TICK-002-b.md".into(),
        plan: Some("plans/v1/plan.md".into()),
        plan_uid: Some("abc123".into()),
        agent: AgentKind::Claude,
        mode: RunMode::Terminal,
        command: "claude".into(),
        prompt: "/sw:build".into(),
        session: Some(session.into()),
        started: 50,
        ended: Some(50),
        exit_code: Some(0),
        pages: Vec::new(),
        running: false,
        ticket: None,
        worktree: None,
    }
}

#[test]
fn hooks_set_a_sessions_activity_working_then_waiting_then_gone() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("home")).unwrap();
    RunLog::new(root.path().join("data/runs"))
        .append(&ticket_run("s1"))
        .unwrap();
    let presence = root.path().join("cache/.presence");
    let payload = r#"{"session_id":"s1","cwd":"/repo","hook_event_name":"UserPromptSubmit"}"#;

    let out = hook(root.path(), &["UserPromptSubmit"], payload);
    assert!(out.status.success(), "{out:?}");
    assert!(
        out.stdout.is_empty(),
        "a hook's stdout reaches Claude: {out:?}"
    );
    let now = slate_core::presence::now_seconds();
    let set = read(&presence, now);
    assert_eq!(set.len(), 1, "{set:?}");
    assert_eq!(
        (set[0].page.as_str(), set[0].state, set[0].space.as_str()),
        (
            "plans/v1/tickets/TICK-002-b.md",
            ActivityState::Working,
            "chalk"
        )
    );

    let out = hook(root.path(), &["Stop"], r#"{"session_id":"s1"}"#);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(read(&presence, now)[0].state, ActivityState::Waiting);

    let out = hook(root.path(), &["SessionEnd"], r#"{"session_id":"s1"}"#);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(read(&presence, now), []);
}

#[test]
fn a_hook_never_fails_claude_whatever_it_is_given() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("home")).unwrap();
    for (args, payload) in [
        (&["UserPromptSubmit"][..], r#"{"session_id":"not-slates"}"#),
        (&["UserPromptSubmit"][..], "not json"),
        (&["PreToolUse"][..], r#"{"session_id":"s1"}"#),
        (&[][..], ""),
    ] {
        let out = hook(root.path(), args, payload);
        assert!(out.status.success(), "{args:?} {payload}: {out:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
    }
    assert!(!root.path().join("cache/.presence").exists());
}
