//! Runs and sessions in the agents' own apps.

use super::*;

fn app_run(agent: AgentKind) -> RunRequest {
    request(
        agent,
        RunMode::App,
        "/sw:build \"/s/t & u.md\"",
        SessionUse::Resume("u1".into()),
    )
}

fn outputs(r: &Rig) -> Vec<String> {
    r.fake
        .outputs
        .lock()
        .unwrap()
        .iter()
        .map(|c| c.to_string())
        .collect()
}

#[test]
fn a_run_opens_the_app_with_the_prompt_typed_in_and_keeps_no_session() {
    let r = rig();

    let run = r.runs.run(app_run(AgentKind::Claude)).unwrap();

    let link = "claude://code/new?q=%2Fsw%3Abuild%20%22%2Fs%2Ft%20%26%20u.md%22&folder=%2Frepo";
    assert_eq!(run.command, link);
    assert_eq!(run.mode, RunMode::App);
    assert_eq!(run.session, None, "the app makes its own");
    assert_eq!(run.exit_code, Some(0));
    assert_eq!(outputs(&r), [format!("open '{link}'")]);
    assert!(!r.runs.is_live("chalk", "plans/v1/plan.md"));

    let run = r.runs.run(app_run(AgentKind::OpenCode)).unwrap();
    assert_eq!(
        run.command,
        "opencode://new-session?directory=%2Frepo&prompt=%2Fsw%3Abuild%20%22%2Fs%2Ft%20%26%20u.md%22"
    );
}

#[test]
fn an_app_that_isnt_installed_is_an_error_and_a_failed_run() {
    let mut r = rig();
    r.runs = r.runs.on(Os::Linux);

    let err = r.runs.run(app_run(AgentKind::OpenCode)).unwrap_err();

    assert_eq!(
        err,
        "the OpenCode app isn't installed: install it, or choose a terminal in Settings → Agents"
    );
    assert_eq!(
        outputs(&r),
        ["xdg-mime query default x-scheme-handler/opencode"]
    );
    assert_eq!(r.runs.history()[0].exit_code, Some(1));

    r.fake.answers.lock().unwrap().insert(
        "x-scheme-handler/opencode".into(),
        (0, "opencode-desktop.desktop\n".into()),
    );
    r.runs.run(app_run(AgentKind::OpenCode)).unwrap();
    assert!(r.fake.spawned()[0].starts_with("xdg-open "));
}

#[test]
fn a_session_opens_in_its_app_by_its_id() {
    let r = rig();
    let session = |s: &str| AgentSession::parse(s).unwrap();
    let open = |s: &str| {
        r.runs
            .open_session_in_app(&session(s), "/bin/claude", Path::new("/repo"), "/bin")
    };

    open("claude:u1").unwrap();
    open("opencode:ses_1").unwrap();

    let ran = r.fake.outputs.lock().unwrap().clone();
    assert_eq!(ran[0].program, "/bin/claude");
    assert_eq!(ran[0].args, ["--desktop", "--resume", "u1"]);
    assert_eq!(ran[0].cwd, PathBuf::from("/repo"));
    assert_eq!(ran[1].args, ["opencode://session/ses_1"]);

    r.fake.answers.lock().unwrap().insert(
        "--desktop --resume u1".into(),
        (1, "Claude Desktop is not installed.\n".into()),
    );
    assert_eq!(
        open("claude:u1").unwrap_err(),
        "the Claude app didn't open: Claude Desktop is not installed."
    );
}

/// What restarting for an update warns of: runs it ends, and T3 Code's,
/// which go on without slate. A session waiting for a message is neither.
#[test]
fn the_runs_a_restart_touches_are_the_ones_under_way() {
    let r = rig();
    assert_eq!(r.runs.under_way(), (0, 0));

    let session = SessionUse::New("u1".into());
    r.runs
        .run(request(AgentKind::Claude, RunMode::Headless, "go", session))
        .unwrap();
    assert_eq!(r.runs.under_way(), (1, 0));
    r.fake.play(0, ProcessEvent::Line(RESULT.into()));
    assert_eq!(r.runs.under_way(), (0, 0), "its session only waits");

    let mut t3 = request(
        AgentKind::T3,
        RunMode::Headless,
        "go",
        SessionUse::New("placeholder-1".into()),
    );
    t3.page = "plans/v2/plan.md".into();
    t3.plan = Some("plans/v2/plan.md".into());
    t3.plan_uid = Some("p2".into());
    r.runs.run(t3).unwrap();
    assert_eq!(r.runs.under_way(), (0, 1));
}
