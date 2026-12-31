//! Commands behind the agent runner (see `crate::agent` and `super::agents`).

use super::*;
use slate_core::ticket_runs::TicketRunMode;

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
/// or `skills-reinstall` (the sw row's Reinstall), then detects again.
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
                &env.connect_env(&settings, &slate, &env.child_path(), Some(cli.clone())),
            )?;
        }
        (AgentKind::Claude, "skills-reinstall") => {
            let cli = env
                .find(&settings, agent)
                .ok_or("Claude Code isn't installed")?;
            crate::agent::sw_reinstall(
                state.agents.runner().as_ref(),
                &cli,
                &env.connect_env(&settings, &slate, &env.child_path(), Some(cli.clone())),
            )?;
        }
        (AgentKind::OpenCode, "mcp") => {
            let file = crate::agent::opencode_config(&env.home);
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            let (new, _) = crate::agent::opencode_mcp_edit(&text, &slate)?;
            crate::agent::write_with_backup(&file, &new, slate_core::presence::now_seconds())?;
        }
        (AgentKind::T3, "mcp") => {
            let file = crate::agent::t3_config(&env.home);
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            let (new, _) = crate::agent::t3_mcp_edit(&text, &slate)?;
            crate::agent::write_with_backup(&file, &new, slate_core::presence::now_seconds())?;
        }
        (AgentKind::T3, "skills") | (AgentKind::T3, "skills-reinstall") => {
            // T3 Code's skills are Claude Code's plugins: same fix.
            let claude = slate_core::agents::find_program("claude", &env.path, &env.extra)
                .ok_or("Claude Code isn't installed")?;
            let child_path = env.child_path();
            let connect = env.connect_env(&settings, &slate, &child_path, Some(claude.clone()));
            let runner = state.agents.runner();
            if check == "skills-reinstall" {
                crate::agent::sw_reinstall(runner.as_ref(), &claude, &connect)?;
            } else {
                crate::agent::sw_fix(runner.as_ref(), &claude, &connect)?;
            }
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

/// What slate says once on start about its sw plugin (see
/// `AgentEnv::sw_start_notices`): the first window to ask gets it.
#[tauri::command]
pub async fn sw_plugin_notices(state: tauri::State<'_, State>) -> CommandResult<Vec<StartNotice>> {
    // Settings that won't load only skip the Claude check.
    let settings = state.config.load_settings().ok().map(|s| s.agents);
    Ok(state.agent_env.sw_start_notices(
        state.agents.runner().as_ref(),
        settings.as_ref(),
        &state.sw_notices_taken,
    ))
}

/// Runs the open Page's next sw step with `agent` (else the default),
/// headless or in a terminal (`mode`, else the step's default).
#[tauri::command]
pub async fn agent_run(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    agent: Option<String>,
    mode: Option<RunMode>,
    anyway: Option<bool>,
) -> CommandResult<crate::agent::RunRecord> {
    // Build anyway runs past the in-progress guard; anything else is held by it.
    let purpose = if anyway == Some(true) {
        RunFor::BuildAnyway
    } else {
        RunFor::NextStep
    };
    start_run(&window, &state, &space, &path, agent, mode, purpose)
}

/// Build in a worktree: the ready ticket at `path` builds in its own
/// worktree, terminal and session, beside its plan's ticket in progress.
#[tauri::command]
pub async fn agent_run_worktree(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    agent: Option<String>,
) -> CommandResult<crate::agent::RunRecord> {
    start_run(
        &window,
        &state,
        &space,
        &path,
        agent,
        None,
        RunFor::Worktree,
    )
}

/// What the plan of `path`'s Run does now (its best Ticket Run Plan), with
/// the label the Run button says.
#[tauri::command]
pub fn ticket_run_plan(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<TicketRunView> {
    let settings = state.config.load_settings().map_err(message)?.agents;
    on_space(&window, &state, &space, |s| {
        s.with(|sp| {
            let plan = sp.plan_of(&path).unwrap_or(path.clone());
            let run = sp
                .ticket_run_plan(&plan, &settings, None)
                .map_err(message)?;
            let label = run.label(sp).map_err(message)?;
            Ok(TicketRunView { run, label })
        })
    })
}

/// Run on a plan: its best Ticket Run Plan. A parallel run starts every
/// ready ticket in its own worktree (and later what each Done unblocks);
/// one ticket builds as Run always did.
#[tauri::command]
pub async fn agent_run_plan(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    agent: Option<String>,
) -> CommandResult<Vec<crate::agent::RunRecord>> {
    let settings = state.config.load_settings().map_err(message)?.agents;
    let agent = agent.as_deref().map(agent_named).transpose()?;
    let run = on_space(&window, &state, &space, |s| {
        s.with(|sp| {
            let plan = sp.plan_of(&path).unwrap_or(path.clone());
            sp.ticket_run_plan(&plan, &settings, agent).map_err(message)
        })
    })?;
    match run.mode {
        TicketRunMode::Parallel | TicketRunMode::Continuous => {
            start_ticket_run(&window, &state, &space, run)
        }
        TicketRunMode::One => {
            let agent = agent.map(|a| a.name().to_string());
            start_run(
                &window,
                &state,
                &space,
                &path,
                agent,
                None,
                RunFor::NextStep,
            )
            .map(|r| vec![r])
        }
    }
}

/// Starts a parallel or continuous run: what is ready now (a toast for
/// each ticket that couldn't start), or why nothing started.
fn start_ticket_run(
    window: &WebviewWindow,
    state: &State,
    space: &str,
    run: slate_core::ticket_runs::TicketRunPlan,
) -> CommandResult<Vec<crate::agent::RunRecord>> {
    let results = on_space_starting(window, state, space, |s| {
        state
            .ticket_runs
            .start(&s, run, &state.agent_env, &|req| state.agents.run(req))
    })?;
    let (runs, failed): (Vec<_>, Vec<_>) = results.into_iter().partition(Result::is_ok);
    let runs: Vec<_> = runs.into_iter().filter_map(Result::ok).collect();
    let mut failed = failed.into_iter().filter_map(Result::err);
    if runs.is_empty() {
        return Err(failed
            .next()
            .unwrap_or_else(|| "no ticket is ready to start".to_string()));
    }
    // A ticket that couldn't start (it left the run) is a toast.
    for text in failed {
        use tauri::Emitter;
        let _ = window.emit(
            AGENT_EVENT,
            crate::agent::AgentEvent::Notice { text, error: true },
        );
    }
    Ok(runs)
}

/// Run with options… on the plan of the Page at `path`: its best run (and
/// its label) and its open tickets to pick from.
#[tauri::command]
pub fn ticket_run_options(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<RunOptionsView> {
    let settings = state.config.load_settings().map_err(message)?.agents;
    on_space(&window, &state, &space, |s| {
        s.with(|sp| {
            let plan = sp.plan_of(&path).unwrap_or(path.clone());
            let options = sp.run_options(&plan, &settings).map_err(message)?;
            let label = options.best.label(sp).map_err(message)?;
            Ok(RunOptionsView {
                best: TicketRunView {
                    run: options.best,
                    label,
                },
                tickets: options.tickets,
                max_default: settings.max_at_once.clamp(1, 10),
            })
        })
    })
}

/// Run with options…'s Run: the run picked, checked by core (a run of one
/// ticket is a run in order of it), started as Run starts the best one
/// (replacing an active run of the same plan, as Run does).
#[tauri::command]
pub async fn agent_run_options(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    run: slate_core::ticket_runs::TicketRunPlan,
) -> CommandResult<Vec<crate::agent::RunRecord>> {
    let run = on_space(&window, &state, &space, |s| {
        s.with(|sp| {
            let mut run = sp.checked_run(run)?;
            if run.mode == TicketRunMode::One {
                run.mode = TicketRunMode::Continuous;
            }
            Ok(run)
        })
    })?;
    start_ticket_run(&window, &state, &space, run)
}

/// Run with options…: the best run as the button shows it, and the tickets.
#[derive(serde::Serialize)]
pub struct RunOptionsView {
    best: TicketRunView,
    tickets: Vec<slate_core::ticket_runs::RunChoice>,
    /// Settings → Agents' max at once: a switch to parallel starts there.
    max_default: u32,
}

/// A plan's Run as the button shows it.
#[derive(serde::Serialize)]
pub struct TicketRunView {
    #[serde(flatten)]
    run: slate_core::ticket_runs::TicketRunPlan,
    label: String,
}

/// "Send answers" on a grill round: the grill skill again on its plan,
/// in the plan's session, with the agent of that session.
#[tauri::command]
pub async fn agent_send_answers(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<crate::agent::RunRecord> {
    let agent = on_space(&window, &state, &space, |s| {
        Ok(s.plan_session_of(&path, &state.agent_env)
            .ok()
            .map(|s| s.session.agent))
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
/// from the Sessions view), interactively (its process here ends). T3 Code
/// has no terminal session: its thread opens in T3 Code, and a run of it
/// goes on. With `claude_opens`/`opencode_opens` = `app` it opens in the
/// agent's app instead.
#[tauri::command]
pub async fn agent_open_terminal(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    session: Option<String>,
) -> CommandResult<crate::agent::RunRecord> {
    use tauri_plugin_opener::OpenerExt;
    let env = &state.agent_env;
    let super::StoredSession {
        page: plan,
        plan: in_plan,
        session: stored,
        cwd,
    } = on_space(&window, &state, &space, |s| s.plan_session_of(&path, env))?;
    let session = match session {
        Some(s) => {
            AgentSession::parse(&s).ok_or_else(|| format!("no session `{s}`: <agent>:<id>"))?
        }
        None => stored,
    };
    let mut settings = state.config.load_settings().map_err(message)?.agents;
    if session.agent == AgentKind::T3 {
        let link = state
            .agents
            .t3_thread_link(&settings, &session.id, &env.child_path())?;
        app.opener()
            .open_url(super::external_url(&link)?, None::<&str>)
            .map_err(message)?;
        return Ok(opened(
            space,
            path,
            in_plan,
            session,
            RunMode::Headless,
            link,
        ));
    }
    if settings.opens(session.agent) == slate_core::agents::OpensIn::App {
        let cli = env.find(&settings, session.agent);
        let cli = cli.map_or(session.agent.name().to_string(), |c| {
            c.display().to_string()
        });
        // The app takes the session over, as a terminal does.
        state.agents.stop(&space, &plan);
        let command = state
            .agents
            .open_session_in_app(&session, &cli, &cwd, &env.child_path())?;
        return Ok(opened(space, path, in_plan, session, RunMode::App, command));
    }
    if let Some(cli) = env.find(&settings, session.agent) {
        let commands = super::settings_mut(&mut settings, session.agent);
        commands.interactive = slate_core::platform::with_program(&commands.interactive, &cli);
    }
    state.agents.stop(&space, &plan);
    let mut line = slate_core::agents::interactive_command(
        &settings,
        session.agent,
        None,
        &SessionUse::Resume(session.id.clone()),
        &cwd,
        None,
    )
    .map_err(message)?;
    line.env = crate::agent::env_for(&env.child_path(), &session.id, session.agent);
    state.agents.open_terminal(
        env.terminal(&settings),
        env.wezterm().as_deref(),
        &line,
        None,
    )?;
    let command = line.to_string();
    Ok(opened(
        space,
        path,
        in_plan,
        session,
        RunMode::Terminal,
        command,
    ))
}

/// What Open in terminal did, as a finished run (not one of the log's).
fn opened(
    space: String,
    page: String,
    plan: Option<String>,
    session: AgentSession,
    mode: RunMode,
    command: String,
) -> crate::agent::RunRecord {
    let now = slate_core::presence::now_seconds();
    crate::agent::RunRecord {
        id: 0,
        space,
        page,
        plan,
        plan_uid: None,
        agent: session.agent,
        mode,
        command,
        prompt: String::new(),
        session: Some(session.id),
        started: now,
        ended: Some(now),
        exit_code: Some(0),
        pages: Vec::new(),
        running: false,
        ticket: None,
        worktree: None,
    }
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
    let held = uncommitted(&state, &space);
    on_space(&window, &state, &space, |s| {
        s.with_uncommitted(held).next_step(&path, agent)
    })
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

/// Settings → Agents → Connect's Projects list.
#[tauri::command]
pub fn project_repos(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<Vec<slate_core::run_project::ProjectRepo>> {
    on_space(&window, &state, &space, |s| s.project_repos())
}

/// Connect's Browse… and Clear: a project's repo in `_config.md`.
#[tauri::command]
pub fn set_project_repo(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    project: String,
    repo: Option<String>,
) -> CommandResult<()> {
    on_space(&window, &state, &space, |s| {
        s.set_project_repo(&project, repo.as_deref(), &state.agent_env)
    })
}

/// The Sessions view: the sessions of the plan holding `path` (else of the Page).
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

/// The BOARD sidebar's Agents tab: the sessions at work in this Space.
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

/// What agent sessions are doing (agent activity): working mid-turn, or
/// waiting once the turn ended.
#[tauri::command]
pub fn agent_activity(state: tauri::State<'_, State>) -> Vec<slate_core::activity::Activity> {
    slate_core::activity::read(
        &state.config.presence_dir(),
        slate_core::presence::now_seconds(),
    )
}

fn agent_named(name: &str) -> CommandResult<AgentKind> {
    AgentKind::parse(name).ok_or_else(|| format!("no agent `{name}`: claude, opencode or t3"))
}

/// Settings → Agents' model pickers: the models `agent` runs with (see
/// `crate::agent::models` for where each list comes from).
#[tauri::command]
pub async fn agent_model_options(
    state: tauri::State<'_, State>,
    agent: String,
) -> CommandResult<crate::agent::ModelOptions> {
    let agent = agent_named(&agent)?;
    let settings = state.config.load_settings().map_err(message)?.agents;
    let env = &state.agent_env;
    Ok(crate::agent::model_options(
        agent,
        &settings,
        &env.home,
        &env.path,
        &env.extra,
        state.agents.runner().as_ref(),
    ))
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
        &env.connect_env(
            &settings,
            &slate,
            &env.child_path(),
            env.find(&settings, agent),
        ),
    );
    Ok(status)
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
    let held = uncommitted(state, space);
    on_space_starting(window, state, space, |s| {
        let request =
            s.with_uncommitted(held)
                .prepare_run(path, agent, mode, purpose, &state.agent_env)?;
        state.agents.run(request)
    })
}

fn session_named(session: &str) -> CommandResult<AgentSession> {
    AgentSession::parse(session).ok_or_else(|| format!("no session `{session}`: <agent>:<id>"))
}
