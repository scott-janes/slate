//! Commands behind the agent runner (see `crate::agent` and `super::agents`).

use super::*;

#[tauri::command]
pub fn agents(state: tauri::State<'_, State>) -> CommandResult<AgentsView> {
    super::agents_view(&state.config, &state.agent_env)
}

/// Settings → Agents' "Test": the agent's `--version`, and nothing else.
#[tauri::command]
pub async fn agent_version(state: tauri::State<'_, State>, agent: String) -> CommandResult<String> {
    let agent = agent_named(&agent)?;
    let settings = state.config.load_settings().map_err(message)?.agents;
    let env = &state.agent_env;
    let cli = env
        .find(&settings, agent)
        .ok_or_else(|| format!("{} isn't installed", agent.label()))?;
    let line = slate_core::agents::CommandLine {
        program: cli.display().to_string(),
        args: vec!["--version".to_string()],
        cwd: env.home.clone(),
        env: vec![("PATH".to_string(), env.child_path())],
        stdin: None,
    };
    let (code, out) = state.agents.runner().output(&line)?;
    if code != 0 {
        return Err(format!("`{line}` failed: {}", out.trim()));
    }
    Ok(format!("{line} → {}", out.trim()))
}

/// Settings → Agents → Connect: what is set up (read-only detection).
#[tauri::command]
pub async fn agent_connect(
    state: tauri::State<'_, State>,
    agent: String,
) -> CommandResult<crate::agent::ConnectStatus> {
    connect_env_status(&state, agent_named(&agent)?)
}

/// Runs the fix for check `check` (the user confirmed the command shown),
/// then detects again.
#[tauri::command]
pub async fn agent_connect_fix(
    state: tauri::State<'_, State>,
    agent: String,
    check: String,
) -> CommandResult<crate::agent::ConnectStatus> {
    let agent = agent_named(&agent)?;
    let settings = state.config.load_settings().map_err(message)?.agents;
    let env = &state.agent_env;
    let slate = slate_path(&env.home);
    match (agent, check.as_str()) {
        (AgentKind::Claude, "mcp") => {
            let cli = env
                .find(&settings, agent)
                .ok_or("Claude Code isn't installed")?;
            let mut add = crate::agent::claude_mcp_add(&cli, &slate);
            add.env = vec![("PATH".to_string(), env.child_path())];
            let (code, out) = state.agents.runner().output(&add)?;
            if code != 0 {
                return Err(format!("`{add}` failed: {}", out.trim()));
            }
        }
        (AgentKind::Claude, "skills") => {
            let cli = env
                .find(&settings, agent)
                .ok_or("Claude Code isn't installed")?;
            crate::agent::sw_fix(
                state.agents.runner().as_ref(),
                &cli,
                &connect_env(env, &settings, &slate, &env.child_path(), Some(cli.clone())),
            )?;
        }
        (AgentKind::OpenCode, "mcp") => {
            let file = crate::agent::opencode_config(&env.home);
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            let (new, _) = crate::agent::opencode_mcp_edit(&text, &slate)?;
            crate::agent::write_with_backup(&file, &new, slate_core::presence::now_seconds())?;
        }
        _ => {
            return Err(format!(
                "slate can't fix `{check}` for {}: copy the command shown",
                agent.label()
            ));
        }
    }
    connect_env_status(&state, agent)
}

/// A toast slate shows once on start.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct StartNotice {
    /// `error` or `info` (the UI's toast kinds).
    pub kind: &'static str,
    pub text: String,
}

/// What slate says once on start about its sw plugin: that its copy
/// couldn't be made (an error), and that Claude Code's `sw@slate` is at
/// another version than slate carries (pointing at Update). The first
/// window to ask gets them; later ones get none.
#[tauri::command]
pub async fn sw_plugin_notices(state: tauri::State<'_, State>) -> CommandResult<Vec<StartNotice>> {
    if state
        .sw_notices_taken
        .swap(true, std::sync::atomic::Ordering::SeqCst)
    {
        return Ok(Vec::new());
    }
    let env = &state.agent_env;
    let mut notices = Vec::new();
    if let Some(e) = &env.sw_plugin_error {
        notices.push(StartNotice {
            kind: "error",
            text: format!(
                "slate couldn't copy its sw plugin to {} on start: {e}",
                env.sw_plugin.copy_dir().display()
            ),
        });
    }
    let settings = state.config.load_settings().map_err(message)?.agents;
    let slate = slate_path(&env.home);
    let path = env.child_path();
    let cli = env.find(&settings, AgentKind::Claude);
    let connect = connect_env(env, &settings, &slate, &path, cli);
    if let Some(text) = crate::agent::sw_start_notice(state.agents.runner().as_ref(), &connect) {
        notices.push(StartNotice { kind: "info", text });
    }
    Ok(notices)
}

/// Runs the open Page's next sw step with `agent` (else the default),
/// headless or in a terminal (`mode`, else the step's default).
#[tauri::command]
pub fn agent_run(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    agent: Option<String>,
    mode: Option<RunMode>,
) -> CommandResult<crate::agent::RunRecord> {
    start_run(
        &window,
        &state,
        &space,
        &path,
        agent,
        mode,
        RunFor::NextStep,
    )
}

/// "Send answers" on a grill round: the grill skill again on its plan,
/// in the plan's session, with the agent of that session.
#[tauri::command]
pub fn agent_send_answers(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<crate::agent::RunRecord> {
    let agent = on_space(&window, &state, &space, |s| {
        Ok(s.plan_session_of(&path, &state.agent_env)
            .ok()
            .map(|(_, a, _)| a.agent))
    })?;
    start_run(
        &window,
        &state,
        &space,
        &path,
        agent.map(|a| a.name().to_string()),
        // The grill step's own: headless with Claude, a terminal with OpenCode.
        None,
        RunFor::SendAnswers,
    )
}

/// Stop: ends the plan's process; the session is kept.
#[tauri::command]
pub fn agent_stop(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<bool> {
    let plan = on_space(&window, &state, &space, |s| {
        s.with(|space| Ok(space.session_page(&path).unwrap_or(path.clone())))
    })?;
    Ok(state.agents.stop(&space, &plan))
}

/// New session: stops the plan's process and drops its current session.
#[tauri::command]
pub fn agent_new_session(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<()> {
    let plan = on_space(&window, &state, &space, |s| s.drop_agent_session(&path))?;
    state.agents.stop(&space, plan.as_deref().unwrap_or(&path));
    Ok(())
}

/// Open in terminal: the plan's session (or `session`, `<agent>:<id>`,
/// from the Sessions view), interactively (its process here ends).
#[tauri::command]
pub fn agent_open_terminal(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    session: Option<String>,
) -> CommandResult<crate::agent::RunRecord> {
    let env = &state.agent_env;
    let (plan, stored, cwd) = on_space(&window, &state, &space, |s| s.plan_session_of(&path, env))?;
    let session = match session {
        Some(s) => {
            AgentSession::parse(&s).ok_or_else(|| format!("no session `{s}`: <agent>:<id>"))?
        }
        None => stored,
    };
    let mut settings = state.config.load_settings().map_err(message)?.agents;
    if let Some(cli) = env.find(&settings, session.agent) {
        let commands = super::settings_mut(&mut settings, session.agent);
        let rest: Vec<String> = commands
            .interactive
            .split_whitespace()
            .skip(1)
            .map(str::to_string)
            .collect();
        commands.interactive = std::iter::once(cli.display().to_string())
            .chain(rest)
            .collect::<Vec<_>>()
            .join(" ");
    }
    state.agents.stop(&space, &plan);
    let mut line = slate_core::agents::interactive_command(
        &settings,
        session.agent,
        None,
        &SessionUse::Resume(session.id.clone()),
        &cwd,
    )
    .map_err(message)?;
    line.env = crate::agent::env_for(&env.child_path(), &session.id, session.agent);
    state
        .agents
        .open_terminal(env.terminal(&settings), env.wezterm().as_deref(), &line)?;
    Ok(crate::agent::RunRecord {
        id: 0,
        space,
        page: path,
        plan: Some(plan),
        plan_uid: None,
        agent: session.agent,
        mode: RunMode::Terminal,
        command: line.to_string(),
        prompt: String::new(),
        session: Some(session.id),
        started: slate_core::presence::now_seconds(),
        ended: Some(slate_core::presence::now_seconds()),
        exit_code: Some(0),
        pages: Vec::new(),
        running: false,
    })
}

/// The run buttons' label: the Page's next step with `agent` (else the default).
#[tauri::command]
pub fn next_step(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    agent: Option<String>,
) -> CommandResult<slate_core::agents::NextStep> {
    let agent = agent.as_deref().map(agent_named).transpose()?;
    on_space(&window, &state, &space, |s| s.next_step(&path, agent))
}

/// Where a run on the Page starts, or what Run must ask first.
#[tauri::command]
pub fn run_place(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<slate_core::run_project::RunPlace> {
    on_space(&window, &state, &space, |s| {
        s.run_place(&path, &state.agent_env)
    })
}

/// Run's project and repo picker: writes the plan's `project:` and the
/// project's `_config.md` row.
#[tauri::command]
pub fn set_run_project(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    project: String,
    repo: Option<String>,
) -> CommandResult<slate_core::run_project::RunPlace> {
    on_space(&window, &state, &space, |s| {
        s.set_run_project(&path, &project, repo.as_deref(), &state.agent_env)
    })
}

/// The Sessions view: the sessions of the plan holding `path`.
#[tauri::command]
pub fn plan_sessions(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<super::PlanSessions> {
    let mut live = state.agents.live_sessions();
    live.extend(
        slate_core::presence::read_active(
            &state.config.presence_dir(),
            slate_core::presence::now_seconds(),
        )
        .into_iter()
        .map(|p| p.id),
    );
    on_space(&window, &state, &space, |s| {
        s.plan_sessions(&path, &live, &state.agent_env)
    })
}

/// Make current: the plan's current session becomes `session` (`<agent>:<id>`).
#[tauri::command]
pub fn session_make_current(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    session: String,
) -> CommandResult<()> {
    let session = session_named(&session)?;
    let plan = on_space(&window, &state, &space, |s| {
        s.make_session_current(&path, &session)
    })?;
    // A live process on another session ends; the next run resumes this one.
    if !state.agents.live_sessions().contains(&session.id) {
        state.agents.stop(&space, &plan);
    }
    Ok(())
}

/// Forget: the session's runs leave the plan's log (and its
/// current session when it is this one).
#[tauri::command]
pub fn session_forget(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    session: String,
) -> CommandResult<()> {
    let session = session_named(&session)?;
    let plan = on_space(&window, &state, &space, |s| {
        s.forget_session(&path, &session.id)
    })?;
    if state.agents.live_sessions().contains(&session.id) {
        state.agents.stop(&space, &plan);
    }
    Ok(())
}

/// View conversation: the agent's own transcript of `session`, read-only.
#[tauri::command]
pub fn session_transcript(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    session: String,
) -> CommandResult<Vec<slate_core::transcript::Turn>> {
    let session = session_named(&session)?;
    on_space(&window, &state, &space, |s| {
        s.session_transcript(&path, &session, &state.agent_env)
    })
}

/// The PLAN sidebar's Agents tab: the sessions at work in this Space.
#[tauri::command]
pub fn live_sessions(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<Vec<super::LiveSession>> {
    let presence = slate_core::presence::read_active(
        &state.config.presence_dir(),
        slate_core::presence::now_seconds(),
    );
    let live = state.agents.live();
    on_space(&window, &state, &space, |s| {
        s.live_sessions(&live, &presence)
    })
}

/// This slate's agent runs, oldest first.
#[tauri::command]
pub fn agent_history(state: tauri::State<'_, State>) -> Vec<crate::agent::RunRecord> {
    state.agents.history()
}

/// The agent sessions writing Pages lately (presence).
#[tauri::command]
pub fn presence(state: tauri::State<'_, State>) -> Vec<slate_core::presence::SessionPresence> {
    slate_core::presence::read_active(
        &state.config.presence_dir(),
        slate_core::presence::now_seconds(),
    )
}

fn agent_named(name: &str) -> CommandResult<AgentKind> {
    AgentKind::parse(name).ok_or_else(|| format!("no agent `{name}`: claude or opencode"))
}

fn connect_env_status(
    state: &State,
    agent: AgentKind,
) -> CommandResult<crate::agent::ConnectStatus> {
    let settings = state.config.load_settings().map_err(message)?.agents;
    let env = &state.agent_env;
    let slate = slate_path(&env.home);
    let status = crate::agent::connect_status(
        agent,
        state.agents.runner().as_ref(),
        &connect_env(
            env,
            &settings,
            &slate,
            &env.child_path(),
            env.find(&settings, agent),
        ),
    );
    Ok(status)
}

/// What Connect's detection and fixes know about this machine.
fn connect_env<'a>(
    env: &'a AgentEnv,
    settings: &'a AgentsSettings,
    slate: &'a std::path::Path,
    path: &'a str,
    cli: Option<PathBuf>,
) -> crate::agent::ConnectEnv<'a> {
    crate::agent::ConnectEnv {
        home: &env.home,
        slate,
        cli,
        settings,
        path,
        sw_plugin: env.sw_plugin.clone(),
        copy_error: env.sw_plugin_error.clone(),
    }
}

fn start_run(
    window: &WebviewWindow,
    state: &State,
    space: &str,
    path: &str,
    agent: Option<String>,
    mode: Option<RunMode>,
    purpose: RunFor,
) -> CommandResult<crate::agent::RunRecord> {
    let agent = agent.as_deref().map(agent_named).transpose()?;
    let request = on_space(window, state, space, |s| {
        s.prepare_run(path, agent, mode, purpose, &state.agent_env)
    })?;
    state.agents.run(request)
}

fn session_named(session: &str) -> CommandResult<AgentSession> {
    AgentSession::parse(session).ok_or_else(|| format!("no session `{session}`: <agent>:<id>"))
}
