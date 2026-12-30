//! A plan's run history: one small JSON-lines log per plan in the data
//! dir (`<data root>/runs/<plan uid>.jsonl`, never in a Space), the
//! sessions listed from it, and an agent's own session transcript (Claude
//! Code's project session file), read from a fixture home.

mod support;

use std::path::Path;

use slate_core::agents::{AgentKind, AgentSession, RunMode};
use slate_core::runs::{RunLog, RunRecord, sessions};
use slate_core::transcript::{
    claude_project_dir, find_claude_transcript, read_transcript, transcript_of,
};
use support::TempSpace;

fn run(id: u64, session: &str, started: i64) -> RunRecord {
    RunRecord {
        id,
        space: "notes".into(),
        page: "plans/v1/plan.md".into(),
        plan: Some("plans/v1/plan.md".into()),
        plan_uid: Some("abc123".into()),
        agent: AgentKind::Claude,
        mode: RunMode::Headless,
        command: "claude -p".into(),
        prompt: "/sw:grill".into(),
        session: Some(session.into()),
        started,
        ended: None,
        exit_code: None,
        pages: Vec::new(),
        running: true,
        ticket: None,
        worktree: None,
    }
}

#[test]
fn the_run_log_lives_in_the_data_dir_one_file_per_plan() {
    let space = TempSpace::new();
    let config = space.config();
    let log = RunLog::new(config.runs_dir());

    let mut first = run(1, "s1", 100);
    log.append(&first).unwrap();
    first.running = false;
    first.ended = Some(160);
    first.exit_code = Some(0);
    first.pages = vec!["plans/v1/grill/round-01.md".into()];
    log.append(&first).unwrap();
    log.append(&run(2, "s1", 200)).unwrap();

    let file = config.runs_dir().join("abc123.jsonl");
    assert!(file.is_file(), "{}", file.display());
    assert!(!file.starts_with(space.dir()), "never in the Space");
    assert_eq!(
        std::fs::read_to_string(&file).unwrap().lines().count(),
        3,
        "one line per change"
    );
    let runs = log.runs("abc123");
    assert_eq!(runs.len(), 2, "the latest line per run");
    assert_eq!(
        (runs[0].id, runs[0].exit_code, runs[0].ended),
        (1, Some(0), Some(160))
    );
    assert_eq!(runs[0].pages, ["plans/v1/grill/round-01.md"]);
    assert!(runs[1].running);
    assert_eq!(log.last_id(), 2);
}

#[test]
fn a_run_outside_a_plan_isnt_logged_and_a_new_log_reads_back_the_same() {
    let dir = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(dir.path().join("runs"));
    let mut lone = run(1, "s1", 100);
    lone.plan = None;
    lone.plan_uid = None;

    assert!(!log.append(&lone).unwrap());
    log.append(&run(2, "s1", 100)).unwrap();

    let again = RunLog::new(dir.path().join("runs"));
    assert_eq!(again.all().len(), 1);
    assert_eq!(again.all()[0].id, 2);
    assert!(again.runs("nope").is_empty());
}

#[test]
fn a_broken_line_is_skipped_and_a_plan_uid_cant_leave_the_folder() {
    let dir = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(dir.path().join("runs"));
    log.append(&run(1, "s1", 100)).unwrap();
    let file = dir.path().join("runs/abc123.jsonl");
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str("{not json\n");
    std::fs::write(&file, text).unwrap();
    let mut sneaky = run(2, "s1", 100);
    sneaky.plan_uid = Some("../../etc".into());

    log.append(&sneaky).unwrap();

    assert_eq!(log.runs("abc123").len(), 1);
    assert!(!dir.path().join("etc.jsonl").exists());
    assert_eq!(log.runs("../../etc").len(), 1, "named safely in the folder");
}

#[test]
fn sessions_are_listed_newest_first_with_their_runs_and_pages() {
    let mut a1 = run(1, "s1", 100);
    a1.running = false;
    a1.ended = Some(150);
    a1.exit_code = Some(0);
    a1.pages = vec!["plans/v1/grill/round-01.md".into()];
    let mut a2 = run(2, "s1", 200);
    a2.running = false;
    a2.ended = Some(260);
    a2.exit_code = Some(1);
    a2.pages = vec![
        "plans/v1/grill/round-01.md".into(),
        "plans/v1/plan.md".into(),
    ];
    let mut b1 = run(3, "s2", 300);
    b1.agent = AgentKind::OpenCode;
    let current = AgentSession {
        agent: AgentKind::OpenCode,
        id: "s2".into(),
    };

    let list = sessions(&[a1, a2, b1], Some(&current), &["s2".to_string()]);

    let rows: Vec<(&str, AgentKind, usize, bool, bool)> = list
        .iter()
        .map(|s| (s.id.as_str(), s.agent, s.run_count, s.live, s.current))
        .collect();
    assert_eq!(
        rows,
        [
            ("s2", AgentKind::OpenCode, 1, true, true),
            ("s1", AgentKind::Claude, 2, false, false)
        ]
    );
    let s1 = &list[1];
    assert_eq!((s1.started, s1.last_active), (100, 260));
    assert_eq!(
        s1.pages,
        ["plans/v1/grill/round-01.md", "plans/v1/plan.md"],
        "every Page touched, once"
    );
    assert_eq!(
        s1.runs.iter().map(|r| r.id).collect::<Vec<_>>(),
        [2, 1],
        "its runs newest first"
    );
    assert_eq!(list[0].last_active, 300, "a running run is active now");
}

#[test]
fn the_current_session_is_listed_even_before_its_first_logged_run() {
    let current = AgentSession {
        agent: AgentKind::Claude,
        id: "fresh".into(),
    };

    let list = sessions(&[], Some(&current), &[]);

    assert_eq!(list.len(), 1);
    assert_eq!(
        (list[0].id.as_str(), list[0].run_count, list[0].current),
        ("fresh", 0, true)
    );
}

#[test]
fn forget_drops_a_sessions_runs_from_the_plans_log() {
    let dir = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(dir.path().join("runs"));
    log.append(&run(1, "s1", 100)).unwrap();
    log.append(&run(2, "s2", 200)).unwrap();
    log.append(&run(3, "s1", 300)).unwrap();

    assert_eq!(log.forget("abc123", "s1").unwrap(), 2);

    let left: Vec<u64> = log.runs("abc123").iter().map(|r| r.id).collect();
    assert_eq!(left, [2]);
}

#[test]
fn a_run_appended_while_a_session_is_forgotten_is_never_lost() {
    let dir = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(dir.path().join("runs"));
    let appender = {
        let log = log.clone();
        std::thread::spawn(move || {
            for id in 1..=300 {
                log.append(&run(id, "kept", id as i64)).unwrap();
            }
        })
    };
    for id in 1000..1300 {
        log.append(&run(id, "gone", id as i64)).unwrap();
        log.forget("abc123", "gone").unwrap();
    }
    appender.join().unwrap();

    let kept = log
        .runs("abc123")
        .iter()
        .filter(|r| r.session.as_deref() == Some("kept"))
        .count();
    assert_eq!(kept, 300);
}

// Transcripts: Claude Code keeps each session as
// `~/.claude/projects/<cwd, every non-alphanumeric as ->/<session id>.jsonl`.

const TRANSCRIPT: &str = concat!(
    r#"{"type":"summary","summary":"Grill v1"}"#,
    "\n",
    r#"{"type":"user","timestamp":"2026-12-24T10:00:00Z","message":{"role":"user","content":"/sw:grill \"/s/plan.md\""}}"#,
    "\n",
    r#"{"type":"assistant","timestamp":"2026-12-24T10:00:05Z","message":{"role":"assistant","content":[{"type":"text","text":"Writing round 1."},{"type":"tool_use","name":"mcp__slate__write","input":{"path":"grill/round-01.md"}}]}}"#,
    "\n",
    r#"{"type":"user","timestamp":"2026-12-24T10:00:06Z","message":{"role":"user","content":[{"type":"tool_result","content":"ok"}]}}"#,
    "\n",
    "{broken\n",
);

fn fixture_home(cwd: &Path, id: &str) -> tempfile::TempDir {
    let home = tempfile::TempDir::new().unwrap();
    let dir = claude_project_dir(home.path(), cwd);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{id}.jsonl")), TRANSCRIPT).unwrap();
    home
}

#[test]
fn claudes_project_folder_is_the_cwd_with_every_other_character_a_dash() {
    let dir = claude_project_dir(
        Path::new("/Users/me"),
        Path::new("/Users/me/git/personal/slate.app_x"),
    );

    assert_eq!(
        dir,
        Path::new("/Users/me/.claude/projects/-Users-me-git-personal-slate-app-x")
    );
}

#[test]
fn a_claude_sessions_transcript_reads_as_turns() {
    let cwd = Path::new("/work/slate");
    let id = "11111111-2222-4333-8444-555555555555";
    let home = fixture_home(cwd, id);

    let file = find_claude_transcript(home.path(), cwd, id).unwrap();
    let turns = read_transcript(&file).unwrap();

    let rows: Vec<(&str, &str)> = turns
        .iter()
        .map(|t| (t.role.as_str(), t.text.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("user", "/sw:grill \"/s/plan.md\""),
            ("assistant", "Writing round 1."),
            ("tool", "mcp__slate__write"),
            ("tool", "(result)")
        ]
    );
    assert_eq!(turns[1].at.as_deref(), Some("2026-12-24T10:00:05Z"));
}

#[test]
fn a_transcript_is_found_in_another_project_folder_and_none_is_none() {
    let id = "11111111-2222-4333-8444-555555555555";
    let home = fixture_home(Path::new("/elsewhere"), id);

    assert!(find_claude_transcript(home.path(), Path::new("/work/slate"), id).is_some());
    assert!(find_claude_transcript(home.path(), Path::new("/work/slate"), "other").is_none());
    assert!(
        find_claude_transcript(home.path(), Path::new("/work/slate"), "../../etc/passwd").is_none(),
        "only a session id"
    );
}

#[test]
fn only_claude_keeps_a_transcript_slate_can_read() {
    let cwd = Path::new("/work/slate");
    let id = "s1";
    let home = fixture_home(cwd, id);

    assert!(transcript_of(home.path(), cwd, AgentKind::Claude, id).is_some());
    assert!(transcript_of(home.path(), cwd, AgentKind::OpenCode, id).is_none());
    assert!(transcript_of(home.path(), cwd, AgentKind::T3, id).is_none());
}

#[test]
fn a_transcripts_tool_calls_carry_their_target_as_the_live_panel_shows_it() {
    let dir = tempfile::TempDir::new().unwrap();
    let file = dir.path().join("s.jsonl");
    let call = |input: &str| {
        format!(
            "{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"tool_use\",\"name\":\"Read\",\"input\":{input}}}]}}}}\n"
        )
    };
    let lines = [
        call(r#"{"path":"plans/v1/plan.md","file_path":"/x"}"#),
        call(r#"{"file_path":"/w/src/lib.rs","content":"…"}"#),
        call(r#"{"pattern":"fn main"}"#),
        call(r#"{"question":"Which repo?"}"#),
        call(r#"{"command":"ls"}"#),
        call(r#"{"path":7}"#),
    ]
    .concat();
    std::fs::write(&file, lines).unwrap();

    let turns = read_transcript(&file).unwrap();
    let targets: Vec<Option<&str>> = turns.iter().map(|t| t.target.as_deref()).collect();
    assert_eq!(
        targets,
        [
            Some("plans/v1/plan.md"),
            Some("/w/src/lib.rs"),
            Some("fn main"),
            Some("Which repo?"),
            None,
            None
        ]
    );
}

#[test]
fn a_ticket_keeps_its_own_session_beside_its_plans() {
    let dir = tempfile::tempdir().unwrap();
    let log = RunLog::new(dir.path());
    let plan = AgentSession {
        agent: AgentKind::Claude,
        id: "plan-s".into(),
    };
    let ticket = AgentSession {
        agent: AgentKind::Claude,
        id: "ticket-s".into(),
    };

    log.set_current("planuid1", Some(&plan)).unwrap();
    log.set_current("tickuid2", Some(&ticket)).unwrap();

    assert_eq!(log.current("planuid1"), Some(plan));
    assert_eq!(log.current("tickuid2"), Some(ticket));
    assert!(dir.path().join("tickuid2.session").is_file());
}

#[test]
fn a_run_notes_its_ticket_and_worktree_and_older_lines_without_them_still_read() {
    let dir = tempfile::tempdir().unwrap();
    let log = RunLog::new(dir.path());
    let mut r = run(1, "s1", 10);
    r.ticket = Some("plans/v1/tickets/TICK-002.md".into());
    r.worktree = Some("/repo/.worktrees/v1-TICK-002".into());
    log.append(&r).unwrap();
    let old = serde_json::to_string(&run(2, "s1", 20))
        .unwrap()
        .replace(",\"ticket\":null,\"worktree\":null", "");
    std::fs::write(
        dir.path().join("abc123.jsonl"),
        std::fs::read_to_string(dir.path().join("abc123.jsonl")).unwrap() + &old + "\n",
    )
    .unwrap();

    let runs = log.runs("abc123");
    assert_eq!(
        runs[0].worktree.as_deref(),
        Some("/repo/.worktrees/v1-TICK-002")
    );
    assert_eq!((runs[1].id, runs[1].ticket.clone()), (2, None));
}
