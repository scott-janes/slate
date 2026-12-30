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
        Arc::new(move |space, page, session| {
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

/// The run's record once it has ended.
fn ended(r: &Rig, id: u64) -> Option<RunRecord> {
    r.runs
        .history()
        .into_iter()
        .find(|x| x.id == id && !x.running)
}

/// How often the poller asked for `key` (`thread show mcp:7 --json`).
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
        Arc::new(move |space, page, session| {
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
        "thread show mcp:7 --json",
        vec![
            (
                0,
                r#"{"thread":{"status":"running","activeRunId":"run:1"},"messages":[{"role":"user","text":"do it"},{"role":"agent","text":"one"}]}"#.into(),
            ),
            (
                0,
                r#"{"thread":{"status":"completed","activeRunId":null},"messages":[{"role":"user","text":"do it"},{"role":"agent","text":"one"},{"role":"agent","text":"two\nlines"}]}"#.into(),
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
        "thread show mcp:8 --json",
        vec![(
            0,
            r#"{"thread":{"status":"failed"},"messages":[],"error":"Claude exploded"}"#.into(),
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
        "thread show mcp:9 --json".into(),
        (
            0,
            r#"{"thread":{"status":"running","activeRunId":"run:1"},"messages":[]}"#.into(),
        ),
    );
    r.fake.play(
        0,
        ProcessEvent::Line(r#"{"threadId":"mcp:9","runId":"r1"}"#.into()),
    );
    assert!(
        until(3000, || shows(&r, "thread show mcp:9 --json") > 0),
        "the poller asked once"
    );

    assert!(r.runs.stop("chalk", "plans/v1/plan.md"));
    let at_stop = shows(&r, "thread show mcp:9 --json");
    // Longer than the poll interval: a surviving poller would ask again.
    std::thread::sleep(std::time::Duration::from_millis(1400));
    assert_eq!(
        shows(&r, "thread show mcp:9 --json"),
        at_stop,
        "the poller stopped with the run"
    );
    let record = ended(&r, run.id).unwrap();
    assert_eq!(record.exit_code, None, "{record:?}");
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
        "thread show mcp:7 --json".into(),
        (
            0,
            r#"{"thread":{"status":"running","activeRunId":"run:1"},"messages":[]}"#.into(),
        ),
    );
    r.fake.play(
        0,
        ProcessEvent::Line(r#"{"threadId":"mcp:7","runId":"r1"}"#.into()),
    );
    assert!(until(3000, || shows(&r, "thread show mcp:7 --json") > 0));
    let calls = shows(&r, "thread show mcp:7 --json");
    let lines = output_count(&r, first.id);

    r.runs.stop("chalk", "plans/v1/plan.md");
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
        "thread show mcp:8 --json",
        vec![(
            0,
            r#"{"thread":{"status":"completed"},"messages":[{"role":"agent","text":"done"}]}"#
                .into(),
        )],
    );
    r.fake.play(
        1,
        ProcessEvent::Line(r#"{"threadId":"mcp:8","runId":"r2"}"#.into()),
    );
    assert!(until(5000, || ended(&r, second.id).is_some()));
    assert_eq!(ended(&r, second.id).unwrap().exit_code, Some(0));
    assert_eq!(outputs(&r), ["done".to_string()], "the new run streams");

    // The old poller's wake-up window has passed (interval is 1s).
    std::thread::sleep(std::time::Duration::from_millis(1400));
    assert_eq!(
        shows(&r, "thread show mcp:7 --json"),
        calls,
        "the replaced run's poller asks no more"
    );
    assert_eq!(
        output_count(&r, first.id),
        lines,
        "the replaced run's poller emits no more"
    );
}
