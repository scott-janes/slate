use super::*;

/// A rig whose t3 runs store their adopted session through `store`.
fn rig_storing(store: SessionStore) -> Rig {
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
    .with_session_store(store);
    Rig {
        fake,
        runs,
        events,
        clock,
    }
}

/// Final mode: `--wait` on the command, the reply shown as its lines, and
/// the server-minted thread id adopted into the run, the live process and
/// the session store.
#[test]
fn a_t3_final_run_waits_and_adopts_its_thread_id() {
    let stored: Arc<Mutex<Vec<(String, String, AgentSession)>>> = Arc::new(Mutex::new(Vec::new()));
    let r = rig_storing({
        let stored = stored.clone();
        Arc::new(move |space, page, own, session| {
            assert!(!own, "a plan's run stores the plan's session");
            stored
                .lock()
                .unwrap()
                .push((space.to_string(), page.to_string(), session));
        })
    });
    let mut req = request(
        AgentKind::T3,
        RunMode::Headless,
        "do it",
        SessionUse::New("placeholder-1".into()),
    );
    req.settings.t3_output = T3Output::Final;
    let run = r.runs.run(req).unwrap();

    let spawned = r.fake.spawned.lock().unwrap()[0].0.clone();
    assert!(
        spawned.args.contains(&"--wait".to_string()),
        "Final mode waits: {spawned:?}"
    );
    assert!(
        spawned.args.windows(2).any(|w| w == ["thread", "start"]),
        "a placeholder starts a thread: {spawned:?}"
    );

    r.fake.play(
        0,
        ProcessEvent::Line(
            r#"{"threadId":"mcp:42","runId":"run:1","status":"completed","reply":"hello\nworld"}"#
                .into(),
        ),
    );
    assert_eq!(
        r.runs.live()[0].session,
        "mcp:42",
        "the live process adopts the server's id"
    );
    assert_eq!(
        r.runs.history()[0].session.as_deref(),
        Some("mcp:42"),
        "the run record carries it too"
    );
    assert_eq!(
        stored.lock().unwrap().as_slice(),
        &[(
            "chalk".to_string(),
            "plans/v1/plan.md".to_string(),
            AgentSession {
                agent: AgentKind::T3,
                id: "mcp:42".into()
            }
        )],
        "the plan's session is stored where prepare stores it"
    );
    r.fake.play(0, ProcessEvent::Exit(Some(0)));

    assert_eq!(
        outputs(&r),
        vec!["hello".to_string(), "world".to_string()],
        "the reply shows as its own lines"
    );
    let history = r.runs.history();
    assert_eq!(
        (history[0].id, history[0].running, history[0].exit_code),
        (run.id, false, Some(0))
    );
}

/// A resume whose thread is gone (`show` exits non-zero) starts a new
/// thread instead; a live one is sent to.
#[test]
fn a_t3_resume_checks_the_thread_and_falls_back_when_it_is_gone() {
    let r = rig();
    r.fake.answers.lock().unwrap().insert(
        "thread show gone --json".into(),
        (1, "no longer available".into()),
    );
    let mut req = request(
        AgentKind::T3,
        RunMode::Headless,
        "x",
        SessionUse::Resume("gone".into()),
    );
    req.settings.t3_output = T3Output::Final;
    r.runs.run(req).unwrap();
    assert_eq!(
        r.fake.outputs.lock().unwrap().len(),
        1,
        "the thread is checked"
    );
    let spawned = r.fake.spawned.lock().unwrap()[0].0.clone();
    assert!(
        spawned.args.windows(2).any(|w| w == ["thread", "start"]),
        "a dead thread starts a new one: {spawned:?}"
    );

    let r = rig();
    r.fake
        .answers
        .lock()
        .unwrap()
        .insert("thread show live --json".into(), (0, "{}".into()));
    let mut req = request(
        AgentKind::T3,
        RunMode::Headless,
        "x",
        SessionUse::Resume("live".into()),
    );
    req.settings.t3_output = T3Output::Final;
    r.runs.run(req).unwrap();
    let spawned = r.fake.spawned.lock().unwrap()[0].0.clone();
    assert!(
        spawned.args.windows(2).any(|w| w == ["thread", "send"]),
        "a live thread is sent to: {spawned:?}"
    );
    assert!(spawned.args.contains(&"live".to_string()), "{spawned:?}");
}

/// Waits up to `ms` for `ok` (a poller runs on its own thread).
fn until(ms: u64, ok: impl Fn() -> bool) -> bool {
    let at = std::time::Instant::now();
    while at.elapsed() < std::time::Duration::from_millis(ms) {
        if ok() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    ok()
}

/// The run's record once it has ended and its poller has said so: the record
/// ends first, then come its last output and, after that, its event.
fn ended(r: &Rig, id: u64) -> Option<RunRecord> {
    let said = r.events.lock().unwrap().iter().any(
        |e| matches!(e, AgentEvent::Run { run } if run.id == id && !run.running && run.ended.is_some()),
    );
    if !said {
        return None;
    }
    r.runs
        .history()
        .into_iter()
        .find(|x| x.id == id && !x.running)
}

/// How often the poller asked for `key` (`thread show mcp:7 --messages 200 --json`).
fn shows(r: &Rig, key: &str) -> usize {
    r.fake
        .outputs
        .lock()
        .unwrap()
        .iter()
        .filter(|c| c.to_string().ends_with(key))
        .count()
}

/// How many Output lines run `id` got.
fn output_count(r: &Rig, id: u64) -> usize {
    r.events
        .lock()
        .unwrap()
        .iter()
        .filter(|e| matches!(e, AgentEvent::Output { run, .. } if *run == id))
        .count()
}

/// Live mode (the default): the launcher exits as soon as the server
/// names the thread, so a poller streams the run's messages (deduped,
/// the run's own prompt skipped), and the run ends when the thread
/// completes — with the adopted id stored like Final mode's.
#[test]
fn a_t3_live_run_polls_and_streams_until_the_thread_completes() {
    let stored: Arc<Mutex<Vec<(String, String, AgentSession)>>> = Arc::new(Mutex::new(Vec::new()));
    let r = rig_storing({
        let stored = stored.clone();
        Arc::new(move |space, page, own, session| {
            assert!(!own, "a plan's run stores the plan's session");
            stored
                .lock()
                .unwrap()
                .push((space.to_string(), page.to_string(), session));
        })
    });
    let run = r
        .runs
        .run(request(
            AgentKind::T3,
            RunMode::Headless,
            "do it",
            SessionUse::New("ph-1".into()),
        ))
        .unwrap();

    let spawned = r.fake.spawned.lock().unwrap()[0].0.clone();
    assert!(
        !spawned.args.contains(&"--wait".to_string()),
        "Live mode doesn't wait: {spawned:?}"
    );
    r.fake.sequence(
        "thread show mcp:7 --messages 200 --json",
        vec![
            (
                0,
                r#"{"thread":{"status":"running","activeRunId":"run:1","latestRunId":"run:1"},"messages":[{"role":"assistant","runId":"run:0","text":"an earlier run"},{"role":"user","runId":"run:1","text":"do it"},{"role":"assistant","runId":"run:1","text":"one"}]}"#.into(),
            ),
            (
                0,
                r#"{"thread":{"status":"completed","activeRunId":null,"latestRunId":"run:1"},"messages":[{"role":"user","runId":"run:1","text":"do it"},{"role":"assistant","runId":"run:1","text":"one"},{"role":"assistant","runId":"run:1","text":"two\nlines"}]}"#.into(),
            ),
        ],
    );
    r.fake.play(
        0,
        ProcessEvent::Line(r#"{"threadId":"mcp:7","projectId":"p","runId":"run:1"}"#.into()),
    );

    assert_eq!(
        r.runs.live()[0].session,
        "mcp:7",
        "the live process adopts the server's id"
    );
    assert!(
        !outputs(&r).iter().any(|l| l.contains("threadId")),
        "the launch ack shows nothing: {:?}",
        outputs(&r)
    );
    assert_eq!(
        stored.lock().unwrap().last().map(|(_, _, s)| s.id.as_str()),
        Some("mcp:7"),
        "the plan's session is stored where prepare stores it"
    );

    assert!(
        until(5000, || ended(&r, run.id).is_some()),
        "the poller ends the run"
    );
    let record = ended(&r, run.id).unwrap();
    assert_eq!(record.exit_code, Some(0), "{record:?}");
    assert_eq!(
        outputs(&r),
        ["one".to_string(), "two".to_string(), "lines".to_string()],
        "the agent's messages stream as lines, deduped across polls"
    );
    assert!(r.runs.live().is_empty(), "the live entry is gone");
}

/// A thread that fails ends the run with exit 1 and shows its error.
#[test]
fn a_t3_live_run_that_fails_ends_the_run_with_its_error() {
    let r = rig();
    let run = r
        .runs
        .run(request(
            AgentKind::T3,
            RunMode::Headless,
            "x",
            SessionUse::New("ph-1".into()),
        ))
        .unwrap();
    r.fake.sequence(
        "thread show mcp:8 --messages 200 --json",
        vec![(
            0,
            r#"{"thread":{"status":"failed","latestRunId":"r1"},"messages":[],"error":"Claude exploded"}"#.into(),
        )],
    );
    r.fake.play(
        0,
        ProcessEvent::Line(r#"{"threadId":"mcp:8","runId":"r1"}"#.into()),
    );

    assert!(
        until(5000, || ended(&r, run.id).is_some()),
        "the failed thread ends the run"
    );
    assert_eq!(ended(&r, run.id).unwrap().exit_code, Some(1));
    assert_eq!(outputs(&r), ["Claude exploded".to_string()]);
    assert!(r.runs.live().is_empty());
}

/// Stopping a live t3 run flags its poller: no further `show` calls,
/// the run ends with no exit code. (There is no CLI to stop the thread
/// itself — it keeps running in T3 Code.)
#[test]
fn stopping_a_live_t3_run_ends_the_poller() {
    let r = rig();
    let run = r
        .runs
        .run(request(
            AgentKind::T3,
            RunMode::Headless,
            "x",
            SessionUse::New("ph-1".into()),
        ))
        .unwrap();
    r.fake.answers.lock().unwrap().insert(
        "thread show mcp:9 --messages 200 --json".into(),
        (
            0,
            r#"{"thread":{"status":"running","activeRunId":"r1","latestRunId":"r1","link":"https://app.t3.codes/threads/e/mcp%3A9"},"messages":[]}"#.into(),
        ),
    );
    r.fake.play(
        0,
        ProcessEvent::Line(r#"{"threadId":"mcp:9","runId":"r1"}"#.into()),
    );
    assert!(
        until(3000, || !outputs(&r).is_empty()),
        "the poller asked once, and its answer was read"
    );

    assert!(r.runs.stop("chalk", "plans/v1/plan.md"));
    let at_stop = shows(&r, "thread show mcp:9 --messages 200 --json");
    // Longer than the poll interval: a surviving poller would ask again.
    std::thread::sleep(std::time::Duration::from_millis(1400));
    assert_eq!(
        shows(&r, "thread show mcp:9 --messages 200 --json"),
        at_stop,
        "the poller stopped with the run"
    );
    let record = ended(&r, run.id).unwrap();
    assert_eq!(record.exit_code, None, "{record:?}");
    // Slate can't stop the thread: the panel says so, with the way there.
    let link = "Open in T3 Code: https://app.t3.codes/threads/e/mcp%3A9".to_string();
    assert_eq!(
        outputs(&r),
        [
            link.clone(),
            "Stopped following: the turn keeps running in T3 Code, stop it there".to_string(),
            link,
        ]
    );
    assert!(notices(&r).contains(
        &"Stopped following: the turn keeps running in T3 Code, stop it there".to_string()
    ));
}

/// The toasts the runs sent.
fn notices(r: &Rig) -> Vec<String> {
    r.events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Notice { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A Final-mode resume learns the thread's page from `send`'s line;
/// Stop points there. A run with no link still says where it went on.
#[test]
fn stopping_a_final_t3_run_points_to_its_thread() {
    let r = rig();
    r.fake
        .answers
        .lock()
        .unwrap()
        .insert("thread show mcp:5 --json".into(), (0, "{}".into()));
    let mut req = request(
        AgentKind::T3,
        RunMode::Headless,
        "x",
        SessionUse::Resume("mcp:5".into()),
    );
    req.settings.t3_output = T3Output::Final;
    r.runs.run(req.clone()).unwrap();
    r.fake.play(
        0,
        ProcessEvent::Line(r#"{"threadId":"mcp:5","link":"https://app.t3.codes/threads/e/mcp%3A5","runId":"r2","status":"starting"}"#.into()),
    );
    assert!(r.runs.stop("chalk", "plans/v1/plan.md"));
    let shown = outputs(&r);
    assert_eq!(
        shown.last().map(String::as_str),
        Some("Open in T3 Code: https://app.t3.codes/threads/e/mcp%3A5"),
        "{shown:?}"
    );

    let r = rig();
    req.session = Some(SessionUse::New("ph".into()));
    r.runs.run(req).unwrap();
    r.runs.stop("chalk", "plans/v1/plan.md");
    assert_eq!(
        outputs(&r),
        ["Stopped following: the turn keeps running in T3 Code, stop it there".to_string()]
    );
}

/// A run replaced after Stop leaves its poller silent: no more `show`
/// calls for its thread and no more lines for its run.
#[test]
fn a_replaced_live_t3_run_leaves_its_poller_silent() {
    let r = rig();
    let first = r
        .runs
        .run(request(
            AgentKind::T3,
            RunMode::Headless,
            "x",
            SessionUse::New("ph-1".into()),
        ))
        .unwrap();
    r.fake.answers.lock().unwrap().insert(
        "thread show mcp:7 --messages 200 --json".into(),
        (
            0,
            r#"{"thread":{"status":"running","activeRunId":"r1","latestRunId":"r1"},"messages":[]}"#.into(),
        ),
    );
    r.fake.play(
        0,
        ProcessEvent::Line(r#"{"threadId":"mcp:7","runId":"r1"}"#.into()),
    );
    assert!(until(3000, || shows(
        &r,
        "thread show mcp:7 --messages 200 --json"
    ) > 0));
    let calls = shows(&r, "thread show mcp:7 --messages 200 --json");

    r.runs.stop("chalk", "plans/v1/plan.md");
    // Counted after Stop's own line: the poller must add none.
    let lines = output_count(&r, first.id);
    let second = r
        .runs
        .run(request(
            AgentKind::T3,
            RunMode::Headless,
            "y",
            SessionUse::New("ph-2".into()),
        ))
        .unwrap();
    r.fake.sequence(
        "thread show mcp:8 --messages 200 --json",
        vec![(
            0,
            r#"{"thread":{"status":"completed","latestRunId":"r2"},"messages":[{"role":"assistant","runId":"r2","text":"done"}]}"#
                .into(),
        )],
    );
    r.fake.play(
        1,
        ProcessEvent::Line(r#"{"threadId":"mcp:8","runId":"r2"}"#.into()),
    );
    assert!(until(5000, || ended(&r, second.id).is_some()));
    assert_eq!(ended(&r, second.id).unwrap().exit_code, Some(0));
    let second_lines: Vec<String> = r
        .events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Output { run, line } if *run == second.id => Some(line.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(second_lines, ["done".to_string()], "the new run streams");

    // The old poller's wake-up window has passed (interval is 1s).
    std::thread::sleep(std::time::Duration::from_millis(1400));
    assert_eq!(
        shows(&r, "thread show mcp:7 --messages 200 --json"),
        calls,
        "the replaced run's poller asks no more"
    );
    assert_eq!(
        output_count(&r, first.id),
        lines,
        "the replaced run's poller emits no more"
    );
}

/// A live resume: the first poll can land before the send, when the
/// thread still shows its last run completed. The run waits for the
/// launcher's run id and ends only when that run does, showing only its
/// own reply.
#[test]
fn a_live_t3_resume_follows_its_own_run_not_the_last_one() {
    let r = rig();
    r.fake
        .answers
        .lock()
        .unwrap()
        .insert("thread show mcp:5 --json".into(), (0, "{}".into()));
    let run = r
        .runs
        .run(request(
            AgentKind::T3,
            RunMode::Headless,
            "next",
            SessionUse::Resume("mcp:5".into()),
        ))
        .unwrap();
    r.fake.sequence(
        "thread show mcp:5 --messages 200 --json",
        vec![
            (
                0,
                r#"{"thread":{"status":"completed","activeRunId":null,"latestRunId":"run:1"},"messages":[{"role":"assistant","runId":"run:1","text":"old reply"}]}"#.into(),
            ),
            (
                0,
                r#"{"thread":{"status":"completed","activeRunId":null,"latestRunId":"run:2"},"messages":[{"role":"assistant","runId":"run:1","text":"old reply"},{"role":"user","runId":"run:2","text":"next"},{"role":"assistant","runId":"run:2","text":"new reply"}]}"#.into(),
            ),
        ],
    );
    // The poller doesn't poll before the launcher names the run.
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(shows(&r, "mcp:5 --messages 200 --json"), 0);
    r.fake.play(
        0,
        ProcessEvent::Line(
            r#"{"threadId":"mcp:5","runId":"run:2","status":"starting","delivery":"started"}"#
                .into(),
        ),
    );
    // The send's launcher exits at once: the poller owns the run.
    r.fake.play(0, ProcessEvent::Exit(Some(0)));
    assert!(
        ended(&r, run.id).is_none(),
        "the launcher's exit isn't the end"
    );

    // An earlier run's `completed` doesn't end it; its own does.
    assert!(until(5000, || ended(&r, run.id).is_some()));
    assert_eq!(ended(&r, run.id).unwrap().exit_code, Some(0));
    assert_eq!(outputs(&r), ["new reply".to_string()]);
}

/// A live launcher that exits without naming a run (t3 refused it: no
/// no server) ends the run failed, with what it said.
#[test]
fn a_live_t3_launcher_that_names_no_run_fails_the_run() {
    let r = rig();
    let run = r
        .runs
        .run(request(
            AgentKind::T3,
            RunMode::Headless,
            "x",
            SessionUse::New("ph-1".into()),
        ))
        .unwrap();
    r.fake.play(
        0,
        ProcessEvent::Line("No running T3 Code server uses /home/me/.t3.".into()),
    );
    r.fake.play(0, ProcessEvent::Exit(Some(1)));
    assert_eq!(ended(&r, run.id).unwrap().exit_code, Some(1));
    assert_eq!(
        outputs(&r),
        ["No running T3 Code server uses /home/me/.t3.".to_string()]
    );
    assert!(r.runs.live().is_empty());
}

/// A resume with a step's model sets it on the thread first (`thread
/// configure`, with T3's provider); with no model the send goes as it
/// is.
#[test]
fn a_t3_resume_with_a_model_configures_the_thread_first() {
    let r = rig();
    r.fake
        .answers
        .lock()
        .unwrap()
        .insert("thread show mcp:5 --json".into(), (0, "{}".into()));
    let mut req = request(
        AgentKind::T3,
        RunMode::Headless,
        "x",
        SessionUse::Resume("mcp:5".into()),
    );
    req.settings.t3_output = T3Output::Final;
    req.settings.t3_provider = "claudeAgent".into();
    req.model = Some("claude-haiku-5-5".into());
    r.runs.run(req.clone()).unwrap();
    let asked: Vec<String> = r
        .fake
        .outputs
        .lock()
        .unwrap()
        .iter()
        .map(|c| c.args.join(" "))
        .collect();
    assert_eq!(
        asked,
        [
            "thread show mcp:5 --json",
            "thread configure mcp:5 --provider claudeAgent --model claude-haiku-5-5 --json",
        ]
    );

    let r = rig();
    r.fake
        .answers
        .lock()
        .unwrap()
        .insert("thread show mcp:5 --json".into(), (0, "{}".into()));
    r.fake.answers.lock().unwrap().insert(
        "--model nope --json".into(),
        (1, "Unknown model nope".into()),
    );
    req.model = Some("nope".into());
    let err = r.runs.run(req.clone()).unwrap_err();
    assert!(err.contains("Unknown model nope"), "{err}");
    assert!(r.fake.spawned.lock().unwrap().is_empty(), "no send");

    let r = rig();
    r.fake
        .answers
        .lock()
        .unwrap()
        .insert("thread show mcp:5 --json".into(), (0, "{}".into()));
    req.settings.t3_provider = String::new();
    req.model = None;
    r.runs.run(req).unwrap();
    assert_eq!(
        r.fake.outputs.lock().unwrap().len(),
        1,
        "no model: no configure"
    );
}

/// A step's own provider goes with its model, whatever T3's provider
/// setting says, on a new thread and on a resumed one.
#[test]
fn a_t3_steps_provider_and_model_reach_the_command_line() {
    let r = rig();
    let mut req = request(
        AgentKind::T3,
        RunMode::Headless,
        "x",
        SessionUse::New("mcp:5".into()),
    );
    req.settings.t3_output = T3Output::Final;
    req.settings.t3_provider = "codex".into();
    req.model = Some("claudeAgent: claude-opus-5-6".into());
    r.runs.run(req.clone()).unwrap();
    assert_eq!(
        r.fake.spawned.lock().unwrap()[0].0.args.join(" "),
        "thread start . --provider claudeAgent --model claude-opus-5-6 x --json --wait"
    );

    let r = rig();
    r.fake
        .answers
        .lock()
        .unwrap()
        .insert("thread show mcp:5 --json".into(), (0, "{}".into()));
    req.session = Some(SessionUse::Resume("mcp:5".into()));
    r.runs.run(req).unwrap();
    assert_eq!(
        r.fake.outputs.lock().unwrap()[1].args.join(" "),
        "thread configure mcp:5 --provider claudeAgent --model claude-opus-5-6 --json"
    );
}

/// A worktree run registers its worktree as a T3 project first (else
/// its thread works in the main checkout); one already there is fine,
/// and a refusal stops the run before anything starts.
#[test]
fn a_t3_worktree_run_registers_its_worktree_as_a_project() {
    let worktree = |req: &mut RunRequest| {
        req.ticket = Some("plans/v1/tickets/TICK-002.md".into());
        req.worktree = Some(PathBuf::from("/repo/.worktrees/v1-TICK-002"));
        req.cwd = PathBuf::from("/repo/.worktrees/v1-TICK-002");
        req.title = Some("TICK-002".into());
        req.settings.t3_output = T3Output::Final;
    };
    for answer in [
        "Added project 6f2f (TICK-002) at /repo/.worktrees/v1-TICK-002.",
        "[13:07] ERROR (#1): ProjectAlreadyExistsError: An active project already exists for '/repo/.worktrees/v1-TICK-002'.",
    ] {
        let r = rig();
        r.fake
            .answers
            .lock()
            .unwrap()
            .insert("--title TICK-002".into(), (0, answer.into()));
        let mut req = request(
            AgentKind::T3,
            RunMode::Headless,
            "x",
            SessionUse::New("ph".into()),
        );
        worktree(&mut req);
        r.runs.run(req).unwrap();
        let asked: Vec<String> = r
            .fake
            .outputs
            .lock()
            .unwrap()
            .iter()
            .map(|c| c.args.join(" "))
            .collect();
        assert_eq!(
            asked,
            ["project add /repo/.worktrees/v1-TICK-002 --title TICK-002"]
        );
        let spawned = r.fake.spawned.lock().unwrap()[0].0.clone();
        assert_eq!(spawned.cwd, PathBuf::from("/repo/.worktrees/v1-TICK-002"));
    }

    let r = rig();
    r.fake.answers.lock().unwrap().insert(
        "--title TICK-002".into(),
        (0, "[13:07] ERROR (#1): WorkspaceRootNotExistsError: Workspace root does not exist\n    at x".into()),
    );
    let mut req = request(
        AgentKind::T3,
        RunMode::Headless,
        "x",
        SessionUse::New("ph".into()),
    );
    worktree(&mut req);
    let err = r.runs.run(req).unwrap_err();
    assert!(err.contains("WorkspaceRootNotExistsError"), "{err}");
    assert!(!err.contains("    at x"), "only the first line: {err}");
    assert!(r.fake.spawned.lock().unwrap().is_empty());
}

/// A ticket's own run stores its adopted thread as the ticket's session,
/// not its plan's.
#[test]
fn a_t3_ticket_run_stores_its_thread_as_the_tickets_own() {
    let stored: Arc<Mutex<Vec<(String, bool, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let r = rig_storing({
        let stored = stored.clone();
        Arc::new(move |_, page, own, session| {
            stored
                .lock()
                .unwrap()
                .push((page.to_string(), own, session.id));
        })
    });
    let mut req = request(
        AgentKind::T3,
        RunMode::Headless,
        "x",
        SessionUse::New("ph".into()),
    );
    req.page = "plans/v1/tickets/TICK-002.md".into();
    req.ticket = Some(req.page.clone());
    req.settings.t3_output = T3Output::Final;
    r.runs.run(req).unwrap();
    r.fake.play(
        0,
        ProcessEvent::Line(r#"{"threadId":"mcp:3","runId":"r1","reply":"ok"}"#.into()),
    );
    assert_eq!(
        stored.lock().unwrap().as_slice(),
        &[(
            "plans/v1/tickets/TICK-002.md".to_string(),
            true,
            "mcp:3".to_string()
        )]
    );
}

/// Final mode's `--wait` exits 2 when the thread waits on an answer:
/// the panel says to answer it in T3 Code.
#[test]
fn a_t3_final_run_waiting_on_an_answer_says_so() {
    let r = rig();
    let mut req = request(
        AgentKind::T3,
        RunMode::Headless,
        "x",
        SessionUse::New("ph".into()),
    );
    req.settings.t3_output = T3Output::Final;
    let run = r.runs.run(req).unwrap();
    r.fake.play(0, ProcessEvent::Exit(Some(2)));
    assert_eq!(
        outputs(&r),
        ["T3 Code is waiting on you: answer it in T3 Code".to_string()]
    );
    assert_eq!(r.runs.history()[0].id, run.id);
    assert_eq!(r.runs.history()[0].exit_code, Some(2));
}

/// t3's "no default model" refusal gets how to fix it underneath.
#[test]
fn a_project_with_no_default_model_says_how_to_fix_it() {
    let r = rig();
    r.runs
        .run(request(
            AgentKind::T3,
            RunMode::Headless,
            "x",
            SessionUse::New("ph".into()),
        ))
        .unwrap();
    r.fake.play(
        0,
        ProcessEvent::Line("Pass modelSelection: the project has no default model. orchestrator_capabilities lists providers and models.".into()),
    );
    let shown = outputs(&r);
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert!(
        shown[1].starts_with("Set T3 Code's provider and model in Settings → Agents"),
        "{shown:?}"
    );
}

/// A model with no T3 provider is refused before any CLI call: t3
/// would drop it and run the project's default.
#[test]
fn a_t3_model_without_a_provider_is_refused() {
    let r = rig();
    let mut req = request(
        AgentKind::T3,
        RunMode::Headless,
        "x",
        SessionUse::Resume("mcp:5".into()),
    );
    req.model = Some("claude-haiku-5-5".into());
    let err = r.runs.run(req).unwrap_err();
    assert!(err.contains("set T3 Code's provider"), "{err}");
    assert!(r.fake.outputs.lock().unwrap().is_empty(), "no CLI call");
    assert!(r.fake.spawned.lock().unwrap().is_empty());
}

/// A run asked for while one works is refused before the CLI touches the
/// thread (a resume would switch its model under the run).
#[test]
fn a_t3_run_while_one_works_asks_t3_nothing() {
    let r = rig();
    let ask = |session| {
        r.runs
            .run(request(AgentKind::T3, RunMode::Headless, "x", session))
    };
    ask(SessionUse::New("ph-1".into())).unwrap();
    let before = r.fake.outputs.lock().unwrap().len();

    let refused = ask(SessionUse::Resume("mcp:1".into())).unwrap_err();

    assert!(refused.contains("still working"), "{refused}");
    assert_eq!(r.fake.outputs.lock().unwrap().len(), before);
}

/// Open in terminal on a T3 thread opens its page: T3 has no terminal.
#[test]
fn a_t3_threads_link_is_the_one_t3_shows() {
    let r = rig();
    r.fake.sequence(
        "thread show mcp:9 --json",
        vec![
            (
                0,
                r#"{"thread":{"link":"https://app.t3.codes/threads/e/mcp%3A9"}}"#.into(),
            ),
            (1, "no such thread".into()),
        ],
    );
    let link = || {
        r.runs
            .t3_thread_link(&AgentsSettings::default(), "mcp:9", "/usr/bin")
    };

    assert_eq!(link().unwrap(), "https://app.t3.codes/threads/e/mcp%3A9");
    assert_eq!(
        link().unwrap_err(),
        "T3 Code can't show the thread: no such thread"
    );
}
