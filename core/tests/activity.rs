//! Agent activity: whether an agent session is mid-turn (working) or has
//! finished its turn with the session still open (waiting), kept beside
//! presence and read by the app. Claude Code's hooks set it through
//! `slate hook`; the clock is the `now` passed in.

use slate_core::activity::{Activity, ActivityState, HookEvent, clear, hook, read, record};
use slate_core::agents::{AgentKind, RunMode};
use slate_core::presence::FORGET_SECONDS;
use slate_core::runs::{RunLog, RunRecord};

fn run(id: u64, session: &str, page: &str, started: i64) -> RunRecord {
    RunRecord {
        id,
        space: "chalk".into(),
        page: page.into(),
        plan: Some("plans/v1/plan.md".into()),
        plan_uid: Some("abc123".into()),
        agent: AgentKind::Claude,
        mode: RunMode::Terminal,
        command: "claude".into(),
        prompt: "/sw:build".into(),
        session: Some(session.into()),
        started,
        ended: Some(started),
        exit_code: Some(0),
        pages: Vec::new(),
        running: false,
        ticket: None,
        worktree: None,
    }
}

fn activity(session: &str, page: &str, state: ActivityState, at: i64) -> Activity {
    Activity {
        session: session.into(),
        agent: AgentKind::Claude,
        space: "chalk".into(),
        page: page.into(),
        state,
        at,
    }
}

#[test]
fn a_recorded_activity_reads_back_until_cleared() {
    let dir = tempfile::TempDir::new().unwrap();
    record(
        dir.path(),
        &activity("s1", "plans/v1/plan.md", ActivityState::Working, 100),
    )
    .unwrap();
    record(
        dir.path(),
        &activity("s2", "plans/v2/plan.md", ActivityState::Waiting, 120),
    )
    .unwrap();
    // The same session again replaces its activity.
    record(
        dir.path(),
        &activity("s1", "plans/v1/plan.md", ActivityState::Waiting, 130),
    )
    .unwrap();

    assert_eq!(
        read(dir.path(), 140),
        [
            activity("s1", "plans/v1/plan.md", ActivityState::Waiting, 130),
            activity("s2", "plans/v2/plan.md", ActivityState::Waiting, 120),
        ]
    );

    clear(dir.path(), "s1").unwrap();
    clear(dir.path(), "never-there").unwrap();
    assert_eq!(
        read(dir.path(), 140),
        [activity(
            "s2",
            "plans/v2/plan.md",
            ActivityState::Waiting,
            120
        )]
    );
}

#[test]
fn stale_activity_is_forgotten_like_presence_and_leaves_presence_files_alone() {
    let dir = tempfile::TempDir::new().unwrap();
    record(
        dir.path(),
        &activity("old", "a.md", ActivityState::Working, 0),
    )
    .unwrap();
    record(
        dir.path(),
        &activity("new", "b.md", ActivityState::Working, 10),
    )
    .unwrap();
    std::fs::write(dir.path().join("broken.activity"), "not json").unwrap();
    std::fs::write(dir.path().join("u1.json"), "{}").unwrap();

    let now = FORGET_SECONDS + 5;
    assert_eq!(
        read(dir.path(), now),
        [activity("new", "b.md", ActivityState::Working, 10)]
    );
    assert!(!dir.path().join("old.activity").exists(), "stale: removed");
    assert!(
        !dir.path().join("broken.activity").exists(),
        "unreadable: removed"
    );
    assert!(
        dir.path().join("u1.json").exists(),
        "a presence file isn't activity's to remove"
    );
}

#[test]
fn hook_events_name_claude_codes_hooks() {
    assert_eq!(
        HookEvent::parse("UserPromptSubmit"),
        Some(HookEvent::PromptSubmit)
    );
    assert_eq!(HookEvent::parse("Stop"), Some(HookEvent::Stop));
    assert_eq!(HookEvent::parse("SessionEnd"), Some(HookEvent::SessionEnd));
    assert_eq!(HookEvent::parse("PreToolUse"), None);
}

#[test]
fn a_hook_maps_its_session_to_the_page_of_the_sessions_latest_run() {
    let data = tempfile::TempDir::new().unwrap();
    let dir = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(data.path().join("runs"));
    log.append(&run(1, "s1", "plans/v1/tickets/TICK-001-a.md", 50))
        .unwrap();
    log.append(&run(2, "s1", "plans/v1/tickets/TICK-002-b.md", 60))
        .unwrap();
    let payload =
        r#"{"session_id":"s1","cwd":"/repo","hook_event_name":"UserPromptSubmit","prompt":"go"}"#;

    let set = hook(HookEvent::PromptSubmit, payload, &log, dir.path(), 100).unwrap();
    let working = activity(
        "s1",
        "plans/v1/tickets/TICK-002-b.md",
        ActivityState::Working,
        100,
    );
    assert_eq!(set, Some(working.clone()));
    assert_eq!(read(dir.path(), 100), [working]);

    hook(
        HookEvent::Stop,
        r#"{"session_id":"s1"}"#,
        &log,
        dir.path(),
        110,
    )
    .unwrap();
    assert_eq!(
        read(dir.path(), 110),
        [activity(
            "s1",
            "plans/v1/tickets/TICK-002-b.md",
            ActivityState::Waiting,
            110
        )]
    );

    hook(
        HookEvent::SessionEnd,
        r#"{"session_id":"s1"}"#,
        &log,
        dir.path(),
        120,
    )
    .unwrap();
    assert_eq!(read(dir.path(), 120), []);
}

#[test]
fn a_hook_for_a_session_slate_never_ran_or_a_bad_payload_does_nothing() {
    let data = tempfile::TempDir::new().unwrap();
    let dir = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(data.path().join("runs"));
    log.append(&run(1, "s1", "plans/v1/plan.md", 50)).unwrap();

    assert_eq!(
        hook(
            HookEvent::PromptSubmit,
            r#"{"session_id":"elsewhere"}"#,
            &log,
            dir.path(),
            100
        )
        .unwrap(),
        None
    );
    assert_eq!(
        hook(HookEvent::PromptSubmit, "not json", &log, dir.path(), 100).unwrap(),
        None
    );
    assert_eq!(
        hook(HookEvent::PromptSubmit, "{}", &log, dir.path(), 100).unwrap(),
        None
    );
    assert_eq!(read(dir.path(), 100), []);
}
