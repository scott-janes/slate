use super::*;
use crate::agent::fake::FakeRunner;
use std::sync::atomic::{AtomicI64, Ordering};

struct Rig {
    fake: Arc<FakeRunner>,
    runs: AgentRuns,
    events: Arc<Mutex<Vec<AgentEvent>>>,
    clock: Arc<AtomicI64>,
}

fn rig() -> Rig {
    let fake = Arc::new(FakeRunner::default());
    let events = Arc::new(Mutex::new(Vec::new()));
    let clock = Arc::new(AtomicI64::new(1000));
    let runs = AgentRuns::new(
        fake.clone(),
        {
            let events = events.clone();
            Arc::new(move |e| events.lock().unwrap().push(e))
        },
        {
            let clock = clock.clone();
            Arc::new(move || clock.load(Ordering::SeqCst))
        },
    )
    .on(Os::Mac);
    Rig {
        fake,
        runs,
        events,
        clock,
    }
}

fn request(agent: AgentKind, mode: RunMode, prompt: &str, session: SessionUse) -> RunRequest {
    RunRequest {
        space: "chalk".into(),
        page: "plans/v1/plan.md".into(),
        plan: Some("plans/v1/plan.md".into()),
        agent,
        model: None,
        mode,
        prompt: prompt.into(),
        cwd: PathBuf::from("/repo"),
        terminal: Terminal::Terminal,
        wezterm: None,
        plan_uid: Some("p1".into()),
        session: Some(session),
        settings: AgentsSettings::default(),
        path: "/usr/bin:/opt/homebrew/bin".into(),
        ticket: None,
        worktree: None,
        claim: Default::default(),
        title: None,
    }
}

const RESULT: &str = r#"{"type":"result","subtype":"success","is_error":false}"#;

#[test]
fn a_plans_first_run_starts_a_session_and_later_ones_resume_it() {
    let stored = AgentSession {
        agent: AgentKind::Claude,
        id: "u1".into(),
    };

    assert_eq!(
        plan_session(None, AgentKind::Claude, || "new".into()),
        (
            SessionUse::New("new".into()),
            Some(AgentSession {
                agent: AgentKind::Claude,
                id: "new".into()
            })
        )
    );
    assert_eq!(
        plan_session(Some(&stored), AgentKind::Claude, || unreachable!()),
        (SessionUse::Resume("u1".into()), None)
    );
    assert_eq!(
        plan_session(Some(&stored), AgentKind::OpenCode, || "s2".into()).0,
        SessionUse::New("s2".into()),
        "another agent's session isn't continued"
    );
}

#[test]
fn a_headless_claude_run_is_one_process_that_later_messages_go_to() {
    let r = rig();

    let first = r
        .runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "/sw:grill \"/s/plan.md\"",
            SessionUse::New("u1".into()),
        ))
        .unwrap();
    r.fake.play(
        0,
        ProcessEvent::Line(r#"{"type":"assistant","message":{}}"#.into()),
    );
    r.fake.play(0, ProcessEvent::Line(RESULT.into()));
    let second = r
        .runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "/sw:grill \"/s/plan.md\"",
            SessionUse::Resume("u1".into()),
        ))
        .unwrap();

    assert_eq!(r.fake.spawned().len(), 1, "one process for the plan");
    let spawned = r.fake.spawned.lock().unwrap()[0].0.clone();
    assert!(spawned.args.windows(2).any(|w| w == ["--session-id", "u1"]));
    assert!(
        spawned
            .env
            .contains(&("SLATE_AGENT_SESSION".to_string(), "u1".to_string()))
    );
    assert!(
        spawned
            .env
            .contains(&("SLATE_AGENT".to_string(), "claude".to_string())),
        "the MCP server names the session by the agent slate started"
    );
    assert_eq!(spawned.cwd, PathBuf::from("/repo"));
    assert_eq!(
        r.fake.stdin(0).len(),
        2,
        "the prompt, then the next message"
    );
    assert!(r.fake.stdin(0)[1].contains("/sw:grill"));
    let history = r.runs.history();
    assert_eq!(history[0].id, first.id);
    assert_eq!((history[0].running, history[0].exit_code), (false, Some(0)));
    assert!(history[1].running);
    assert_eq!(history[1].id, second.id);
    assert!(r.runs.is_live("chalk", "plans/v1/plan.md"));
    let outputs = r
        .events
        .lock()
        .unwrap()
        .iter()
        .filter(|e| matches!(e, AgentEvent::Output { .. }))
        .count();
    assert_eq!(outputs, 2);
}

/// The live process exits (on its reader thread) while a message to it
/// is being sent: no panic, and no run is left running with no process.
#[test]
fn an_exit_while_a_message_is_sent_to_the_live_process_never_panics_or_sticks() {
    for _ in 0..200 {
        let r = rig();
        r.runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "a",
                SessionUse::New("u1".into()),
            ))
            .unwrap();
        r.fake.play(0, ProcessEvent::Line(RESULT.into()));
        let exit = {
            let sink = r.fake.sinks.lock().unwrap()[0].clone();
            std::thread::spawn(move || sink(ProcessEvent::Exit(Some(0))))
        };

        let sent = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            r.runs.run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "b",
                SessionUse::Resume("u1".into()),
            ))
        }));
        exit.join().unwrap();

        let sent = sent.expect("run panicked");
        assert!(sent.is_ok(), "{sent:?}");
        let live = r.runs.is_live("chalk", "plans/v1/plan.md");
        let running = r.runs.history().iter().filter(|h| h.running).count();
        assert!(running <= usize::from(live), "a run is stuck running");
    }
}

/// A process that exits while its first prompt is still being written:
/// its exit ends the run, which never stays running with no process.
#[test]
fn a_process_that_exits_at_once_ends_its_run() {
    let r = rig();
    r.fake.exits_at_once.store(true, Ordering::SeqCst);

    let run = r
        .runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "a",
            SessionUse::New("u1".into()),
        ))
        .unwrap();

    let mut ended = None;
    for _ in 0..100 {
        ended = r
            .runs
            .history()
            .into_iter()
            .find(|h| h.id == run.id && !h.running);
        if ended.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let ended = ended.expect("the run is stuck running");
    assert_eq!(ended.exit_code, Some(1));
    assert!(!r.runs.is_live("chalk", "plans/v1/plan.md"));
}

#[test]
fn a_second_run_while_one_is_working_is_refused() {
    let r = rig();
    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "a",
            SessionUse::New("u1".into()),
        ))
        .unwrap();

    let busy = r.runs.run(request(
        AgentKind::Claude,
        RunMode::Headless,
        "b",
        SessionUse::Resume("u1".into()),
    ));

    assert!(busy.unwrap_err().contains("still working"));
}

#[test]
fn stop_ends_the_process_and_the_next_run_resumes_by_id() {
    let r = rig();
    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "a",
            SessionUse::New("u1".into()),
        ))
        .unwrap();

    assert!(r.runs.stop("chalk", "plans/v1/plan.md"));
    r.fake.play(0, ProcessEvent::Exit(None));
    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "b",
            SessionUse::Resume("u1".into()),
        ))
        .unwrap();

    assert_eq!(*r.fake.killed.lock().unwrap(), [0]);
    assert_eq!(r.fake.spawned().len(), 2);
    assert!(r.fake.spawned()[1].contains("--resume u1"));
    let history = r.runs.history();
    assert_eq!((history[0].running, history[0].exit_code), (false, None));
    assert!(
        history[1].running,
        "the old process's exit doesn't end the new run"
    );
}

#[test]
fn an_idle_process_ends_after_the_idle_minutes() {
    let r = rig();
    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "a",
            SessionUse::New("u1".into()),
        ))
        .unwrap();
    r.fake.play(0, ProcessEvent::Line(RESULT.into()));

    assert_eq!(r.runs.reap_idle(1000 + 29 * 60, 30), 0);
    assert_eq!(r.runs.reap_idle(1000 + 30 * 60, 30), 1);
    assert!(!r.runs.is_live("chalk", "plans/v1/plan.md"));
    assert_eq!(*r.fake.killed.lock().unwrap(), [0]);
}

#[test]
fn a_process_on_a_run_isnt_idle_and_stop_all_ends_everything() {
    let r = rig();
    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "a",
            SessionUse::New("u1".into()),
        ))
        .unwrap();

    assert_eq!(r.runs.reap_idle(1000 + 120 * 60, 30), 0);
    r.runs.stop_all();
    assert!(!r.runs.is_live("chalk", "plans/v1/plan.md"));
}

#[test]
fn an_exit_ends_the_run_with_its_code() {
    let r = rig();
    r.runs
        .run(request(
            AgentKind::OpenCode,
            RunMode::Headless,
            "go",
            SessionUse::New("s1".into()),
        ))
        .unwrap();
    r.clock.store(1060, Ordering::SeqCst);

    r.fake
        .play(0, ProcessEvent::Line("{\"type\":\"text\"}".into()));
    r.fake.play(0, ProcessEvent::Exit(Some(2)));

    let run = &r.runs.history()[0];
    assert_eq!(
        (run.running, run.exit_code, run.ended),
        (false, Some(2), Some(1060))
    );
    let env = r.fake.spawned.lock().unwrap()[0].0.env.clone();
    assert!(env.contains(&("SLATE_AGENT".to_string(), "opencode".to_string())));
    assert_eq!(
        r.fake.spawned()[0],
        "opencode run --session s1 --format json go"
    );
    assert!(r.fake.stdin(0).is_empty());
    assert!(!r.runs.is_live("chalk", "plans/v1/plan.md"));
}

#[test]
fn pages_changed_while_a_run_works_are_its_pages() {
    let r = rig();
    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "a",
            SessionUse::New("u1".into()),
        ))
        .unwrap();

    r.runs
        .touched("chalk", &["plans/v1/grill/round-01.md".into()]);
    r.runs.touched("work", &["x.md".into()]);
    r.runs
        .touched("chalk", &["plans/v1/grill/round-01.md".into()]);

    assert_eq!(r.runs.history()[0].pages, ["plans/v1/grill/round-01.md"]);
}

#[test]
fn a_terminal_run_opens_the_terminal_with_the_interactive_command() {
    let r = rig();
    let mut req = request(
        AgentKind::Claude,
        RunMode::Terminal,
        "/sw:build \"/s/t.md\"",
        SessionUse::Resume("u1".into()),
    );
    req.terminal = Terminal::Ghostty;

    let run = r.runs.run(req).unwrap();

    let opened = r.fake.outputs.lock().unwrap()[0].to_string();
    assert_eq!(
        opened,
        "open -na Ghostty --args --working-directory=/repo -e env PATH=/usr/bin:/opt/homebrew/bin SLATE_AGENT_SESSION=u1 SLATE_AGENT=claude claude --resume u1 '/sw:build \"/s/t.md\"'"
    );
    assert_eq!(run.command, "claude --resume u1 '/sw:build \"/s/t.md\"'");
    assert_eq!(run.exit_code, Some(0));
    assert!(r.fake.spawned().is_empty());
}

fn logged_rig(dir: &Path) -> Rig {
    let mut r = rig();
    r.runs = AgentRuns::new(
        r.fake.clone(),
        {
            let events = r.events.clone();
            Arc::new(move |e| events.lock().unwrap().push(e))
        },
        {
            let clock = r.clock.clone();
            Arc::new(move || clock.load(Ordering::SeqCst))
        },
    )
    .with_log(RunLog::new(dir));
    r
}

#[test]
fn runs_are_kept_in_the_plans_log_and_read_back_after_a_restart() {
    let dir = tempfile::TempDir::new().unwrap();
    let r = logged_rig(dir.path());
    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "a",
            SessionUse::New("u1".into()),
        ))
        .unwrap();
    r.runs
        .touched("chalk", &["plans/v1/grill/round-01.md".into()]);
    r.fake.play(0, ProcessEvent::Line(RESULT.into()));
    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "b",
            SessionUse::Resume("u1".into()),
        ))
        .unwrap();

    let log = RunLog::new(dir.path());
    let logged = log.runs("p1");
    assert_eq!(logged.len(), 2);
    assert_eq!(logged[0].exit_code, Some(0));
    assert_eq!(logged[0].pages, ["plans/v1/grill/round-01.md"]);
    assert_eq!(logged[0].plan_uid.as_deref(), Some("p1"));

    // slate quits and starts again.
    let again = logged_rig(dir.path());
    let history = again.runs.history();
    assert_eq!(history.len(), 2, "the Agent panel's history reads the log");
    assert!(
        history.iter().all(|r| !r.running),
        "a run that was going when slate quit has ended"
    );
    let next = again
        .runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "c",
            SessionUse::Resume("u1".into()),
        ))
        .unwrap();
    assert_eq!(next.id, 3, "ids go on from the log");
}

#[test]
fn the_live_sessions_are_the_live_processes() {
    let r = rig();
    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "a",
            SessionUse::New("u1".into()),
        ))
        .unwrap();

    assert_eq!(r.runs.live_sessions(), ["u1"]);
    r.runs.stop("chalk", "plans/v1/plan.md");
    assert!(r.runs.live_sessions().is_empty());
}

fn wezterm_request() -> RunRequest {
    let mut req = request(
        AgentKind::Claude,
        RunMode::Terminal,
        "/sw:build \"/s/t.md\"",
        SessionUse::Resume("u1".into()),
    );
    req.terminal = Terminal::WezTerm;
    req.wezterm = Some(PathBuf::from("/opt/homebrew/bin/wezterm"));
    req
}

#[test]
fn wezterm_opens_a_tab_in_the_running_wezterm() {
    let r = rig();
    r.fake
        .answers
        .lock()
        .unwrap()
        .insert("cli list --format json".into(), (0, "[]".into()));

    r.runs.run(wezterm_request()).unwrap();

    let ran: Vec<String> = r
        .fake
        .outputs
        .lock()
        .unwrap()
        .iter()
        .map(|c| c.to_string())
        .collect();
    assert_eq!(
        ran,
        [
            "/opt/homebrew/bin/wezterm cli list --format json",
            "/opt/homebrew/bin/wezterm cli spawn --cwd /repo -- env PATH=/usr/bin:/opt/homebrew/bin SLATE_AGENT_SESSION=u1 SLATE_AGENT=claude claude --resume u1 '/sw:build \"/s/t.md\"'"
        ]
    );
    assert!(r.fake.spawned().is_empty());
}

#[test]
fn wezterm_is_started_when_it_isnt_running_and_not_waited_for() {
    let r = rig();
    r.fake.answers.lock().unwrap().insert(
        "cli list --format json".into(),
        (1, "failed to connect to the gui".into()),
    );

    let run = r.runs.run(wezterm_request()).unwrap();

    assert_eq!(
        r.fake.spawned(),
        [
            "/opt/homebrew/bin/wezterm start --cwd /repo -- env PATH=/usr/bin:/opt/homebrew/bin SLATE_AGENT_SESSION=u1 SLATE_AGENT=claude claude --resume u1 '/sw:build \"/s/t.md\"'"
        ]
    );
    assert_eq!(r.fake.outputs.lock().unwrap().len(), 1, "only the check");
    assert_eq!(run.exit_code, Some(0));
    assert!(!r.runs.is_live("chalk", "plans/v1/plan.md"));
}

/// On Linux the desktop's terminal is the first one installed, started and
/// not waited for.
#[test]
fn on_linux_the_first_terminal_there_opens() {
    let mut r = rig();
    r.runs = r.runs.on(Os::Linux);
    *r.fake.missing.lock().unwrap() = ["xdg-terminal-exec", "x-terminal-emulator"]
        .map(String::from)
        .to_vec();
    let mut req = wezterm_request();
    req.terminal = Terminal::Terminal;

    let run = r.runs.run(req.clone()).unwrap();

    let spawned = r.fake.spawned();
    assert_eq!(spawned.len(), 1);
    assert!(
        spawned[0].starts_with("gnome-terminal -- sh -c "),
        "{}",
        spawned[0]
    );
    assert_eq!(run.exit_code, Some(0));

    // With none at all, the run fails and says so.
    let mut r = rig();
    r.runs = r.runs.on(Os::Windows);
    *r.fake.missing.lock().unwrap() = ["wt.exe", "powershell.exe"].map(String::from).to_vec();
    let err = r.runs.run(req).unwrap_err();
    assert_eq!(
        err,
        "no terminal opened: can't start powershell.exe: not found"
    );
}

#[test]
fn a_terminal_that_doesnt_open_is_an_error_and_a_failed_run() {
    let r = rig();
    r.fake
        .answers
        .lock()
        .unwrap()
        .insert("end tell'".into(), (1, "no Terminal".into()));
    let mut req = wezterm_request();
    req.terminal = Terminal::Terminal;

    let err = r.runs.run(req).unwrap_err();

    assert!(err.contains("no Terminal"), "{err}");
    assert_eq!(r.runs.history()[0].exit_code, Some(1));
}

fn outputs(r: &Rig) -> Vec<String> {
    r.events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Output { line, .. } => Some(line.clone()),
            _ => None,
        })
        .collect()
}

fn started(r: &Rig) {
    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "go",
            SessionUse::New("s1".into()),
        ))
        .unwrap();
}

#[test]
fn the_agents_log_lines_stay_out_of_the_transcript() {
    let r = rig();
    started(&r);

    r.fake.play(
        0,
        ProcessEvent::Log("unknown format \"uint8\" ignored in schema".into()),
    );
    r.fake
        .play(0, ProcessEvent::Line("{\"type\":\"text\"}".into()));
    r.fake.play(0, ProcessEvent::Exit(Some(0)));

    assert_eq!(outputs(&r), ["{\"type\":\"text\"}"]);
}

#[test]
fn a_failed_exit_shows_the_last_log_lines() {
    let r = rig();
    started(&r);

    for n in 0..30 {
        r.fake.play(0, ProcessEvent::Log(format!("log {n}")));
    }
    r.fake.play(0, ProcessEvent::Exit(Some(1)));

    let shown = outputs(&r);
    assert_eq!(shown.len(), 20, "{shown:?}");
    assert_eq!(shown.first().map(String::as_str), Some("log 10"));
    assert_eq!(shown.last().map(String::as_str), Some("log 29"));
    assert_eq!(r.runs.history()[0].exit_code, Some(1));
}

#[test]
fn a_turn_ending_is_error_while_the_process_runs_on_logs_its_failure() {
    let dir = tempfile::TempDir::new().unwrap();
    let r = logged_rig(dir.path());
    let run = r
        .runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "a",
            SessionUse::New("u1".into()),
        ))
        .unwrap();
    let failed = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"Bad tool"}"#;
    r.fake.play(0, ProcessEvent::Line(failed.into()));

    // The process is still there for the next turn.
    assert!(r.runs.is_live("chalk", "plans/v1/plan.md"));
    // Its failure line reached the panel, and the run ended failed, logged.
    let lines: Vec<String> = r
        .events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Output { run: id, line } if *id == run.id => Some(line.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(lines, [failed]);
    let logged = RunLog::new(dir.path()).runs("p1");
    assert_eq!(logged.len(), 1);
    assert_eq!(
        (logged[0].running, logged[0].exit_code, logged[0].ended),
        (false, Some(1), Some(1000))
    );
}

/// A headless run is its session's agent activity: working while on a
/// run, waiting once Claude's `result` ends the turn, gone once the
/// process exits or is stopped.
#[test]
fn a_headless_run_sets_its_sessions_activity_working_then_waiting_then_gone() {
    use slate_core::activity::{Activity, ActivityState, read};
    let dir = tempfile::TempDir::new().unwrap();
    let mut r = rig();
    r.runs = r.runs.with_activity(dir.path().to_path_buf());
    let now = |r: &Rig| r.clock.load(Ordering::SeqCst);
    let activity = |page: &str, state, at| Activity {
        session: "u1".into(),
        agent: AgentKind::Claude,
        space: "chalk".into(),
        page: page.into(),
        state,
        at,
    };

    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "a",
            SessionUse::New("u1".into()),
        ))
        .unwrap();
    assert_eq!(
        read(dir.path(), now(&r)),
        [activity("plans/v1/plan.md", ActivityState::Working, 1000)]
    );

    r.clock.store(1010, Ordering::SeqCst);
    r.fake.play(0, ProcessEvent::Line(RESULT.into()));
    assert_eq!(
        read(dir.path(), now(&r)),
        [activity("plans/v1/plan.md", ActivityState::Waiting, 1010)]
    );

    // The next prompt to the live process is for a ticket of the plan.
    r.clock.store(1020, Ordering::SeqCst);
    let mut next = request(
        AgentKind::Claude,
        RunMode::Headless,
        "b",
        SessionUse::Resume("u1".into()),
    );
    next.page = "plans/v1/tickets/TICK-001-a.md".into();
    r.runs.run(next).unwrap();
    assert_eq!(
        read(dir.path(), now(&r)),
        [activity(
            "plans/v1/tickets/TICK-001-a.md",
            ActivityState::Working,
            1020
        )]
    );

    r.fake.play(0, ProcessEvent::Exit(Some(0)));
    assert_eq!(read(dir.path(), now(&r)), []);

    // Stopped: gone too.
    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "c",
            SessionUse::Resume("u1".into()),
        ))
        .unwrap();
    assert_eq!(read(dir.path(), now(&r)).len(), 1);
    assert!(r.runs.stop("chalk", "plans/v1/plan.md"));
    assert_eq!(read(dir.path(), now(&r)), []);
}

/// A terminal run with no session yet keeps the one it opened, so Claude
/// Code's hooks (`slate hook`) can map that session back to its Page.
#[test]
fn a_terminal_run_without_a_session_records_the_one_it_opens() {
    let r = rig();
    let mut req = request(
        AgentKind::Claude,
        RunMode::Terminal,
        "go",
        SessionUse::New("unused".into()),
    );
    req.session = None;
    let run = r.runs.run(req).unwrap();
    let session = run.session.expect("the run keeps its session");
    assert!(run.command.contains(&session), "{}", run.command);
}

/// A ticket's run in its worktree: the plan's run is the plan's key.
fn ticket_request(mode: RunMode, terminal: Terminal) -> RunRequest {
    let mut req = request(
        AgentKind::Claude,
        mode,
        "/sw:build \"/s/t.md\"",
        SessionUse::New("t1".into()),
    );
    req.page = "plans/v1/tickets/TICK-002.md".into();
    req.ticket = Some("plans/v1/tickets/TICK-002.md".into());
    req.worktree = Some(PathBuf::from("/repo/.worktrees/v1-TICK-002"));
    req.cwd = PathBuf::from("/repo/.worktrees/v1-TICK-002");
    req.title = Some("TICK-002".into());
    req.terminal = terminal;
    req
}

#[test]
fn a_tickets_worktree_run_opens_a_titled_terminal_there_and_leaves_the_plans_process_alone() {
    let r = rig();
    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "/sw:build",
            SessionUse::New("p".into()),
        ))
        .unwrap();

    let run = r
        .runs
        .run(ticket_request(RunMode::Terminal, Terminal::Ghostty))
        .unwrap();

    let opened = r.fake.outputs.lock().unwrap()[0].to_string();
    assert_eq!(
        opened,
        "open -na Ghostty --args --working-directory=/repo/.worktrees/v1-TICK-002 --title=TICK-002 -e env PATH=/usr/bin:/opt/homebrew/bin SLATE_AGENT_SESSION=t1 SLATE_AGENT=claude claude --session-id t1 '/sw:build \"/s/t.md\"'"
    );
    assert_eq!(run.ticket.as_deref(), Some("plans/v1/tickets/TICK-002.md"));
    assert_eq!(
        run.worktree.as_deref(),
        Some("/repo/.worktrees/v1-TICK-002")
    );
    assert_eq!(run.session.as_deref(), Some("t1"));
    assert!(
        r.runs.is_live("chalk", "plans/v1/plan.md"),
        "the plan's process runs on"
    );
}

#[test]
fn two_tickets_of_one_plan_run_at_once_each_live_by_its_ticket() {
    let r = rig();
    r.runs
        .run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "/sw:build",
            SessionUse::New("p".into()),
        ))
        .unwrap();
    r.runs
        .run(ticket_request(RunMode::Headless, Terminal::Terminal))
        .unwrap();

    assert!(r.runs.is_live("chalk", "plans/v1/plan.md"));
    assert!(r.runs.is_live("chalk", "plans/v1/tickets/TICK-002.md"));
    assert_eq!(r.fake.spawned().len(), 2);
}

#[test]
fn a_titled_run_in_terminal_app_names_its_window_and_in_wezterm_its_tab() {
    let r = rig();
    r.runs
        .run(ticket_request(RunMode::Terminal, Terminal::Terminal))
        .unwrap();
    // AppleScript's string doubles the backslashes; the shell gets `\033`.
    let script = r.fake.outputs.lock().unwrap()[0].args[5].clone();
    assert!(
        script.starts_with(
            r#"do script "printf '\\033]0;%s\\007' TICK-002; cd /repo/.worktrees/v1-TICK-002 && "#
        ),
        "{script}"
    );

    let r = rig();
    // The fake answers by how a command line ends: the spawn ends with the prompt.
    let answers = [
        ("cli list --format json", "[]"),
        ("'/sw:build \"/s/t.md\"'", "42\n"),
    ];
    for (args, out) in answers {
        r.fake
            .answers
            .lock()
            .unwrap()
            .insert(args.into(), (0, out.into()));
    }
    let mut req = ticket_request(RunMode::Terminal, Terminal::WezTerm);
    req.wezterm = Some(PathBuf::from("/opt/homebrew/bin/wezterm"));
    r.runs.run(req).unwrap();
    let ran: Vec<String> = r
        .fake
        .outputs
        .lock()
        .unwrap()
        .iter()
        .map(|c| c.to_string())
        .collect();
    assert_eq!(
        ran.last().unwrap(),
        "/opt/homebrew/bin/wezterm cli set-tab-title --pane-id 42 TICK-002"
    );
}

mod desktop;
mod t3;
