//! The agent runner's side of the window commands (see `crate::agent`):
//! where the agents are (`AgentEnv`), Settings → Agents, preparing a run,
//! and a plan's sessions.

use super::*;
pub use crate::agent::AgentEnv;
use crate::agent::{RunClaim, slate_path};
use slate_core::in_progress::Guard;
use slate_core::platform::with_program;

impl AgentEnv {
    /// What slate says once on start about its sw plugin: that its copy
    /// couldn't be made (an error), and that Claude Code's `sw@slate` is at
    /// another version than slate carries (pointing at Update,
    /// `crate::agent::sw_start_notice`). Only the first call gets them
    /// (`taken`: the app can have several windows). Without `settings`
    /// (they wouldn't load) the Claude check is skipped.
    pub fn sw_start_notices(
        &self,
        runner: &dyn crate::agent::ProcessRunner,
        settings: Option<&AgentsSettings>,
        taken: &AtomicBool,
    ) -> Vec<StartNotice> {
        if taken.swap(true, Ordering::SeqCst) {
            return Vec::new();
        }
        let mut notices = Vec::new();
        if let Some(e) = &self.sw_plugin_error {
            notices.push(StartNotice {
                kind: NoticeKind::Error,
                text: format!(
                    "slate couldn't copy its sw plugin to {} on start: {e}",
                    self.sw_plugin.copy_dir().display()
                ),
            });
        }
        if let Some(settings) = settings {
            let slate = slate_path(&self.home);
            let path = self.child_path();
            let cli = self.find(settings, AgentKind::Claude);
            let env = self.connect_env(settings, &slate, &path, cli);
            if let Some(text) = crate::agent::sw_start_notice(runner, &env) {
                notices.push(StartNotice {
                    kind: NoticeKind::Info,
                    text,
                });
            }
        }
        notices
    }
}

/// A toast's kind, as the UI's toasts name them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NoticeKind {
    Error,
    Info,
}

/// A toast slate shows once on start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StartNotice {
    pub kind: NoticeKind,
    pub text: String,
}

/// One agent as Settings → Agents shows it.
#[derive(Debug, Clone, Serialize)]
pub struct AgentInfo {
    pub name: &'static str,
    pub label: &'static str,
    /// Its CLI, if found.
    pub path: Option<String>,
    /// Whether Settings shows its settings (`AgentsSettings::shows`).
    pub shown: bool,
    /// The exact headless command a plan's first run uses (the prompt goes
    /// to stdin for Claude), with placeholders for the plan and session.
    pub headless: String,
    /// The exact terminal command.
    pub interactive: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentsView {
    pub agents: Vec<AgentInfo>,
    pub settings: AgentsSettings,
    /// What this computer is called while `settings.computer` is empty.
    pub computer: String,
}

pub fn agents_view(config: &SpacesConfig, env: &AgentEnv) -> CommandResult<AgentsView> {
    let settings = config.load_settings().map_err(message)?.agents;
    let sample = slate_core::claude::ForClaude {
        command: slate_core::claude::SwCommand::Grill,
        file: PathBuf::from("<plan.md>"),
        review: None,
        tour: Default::default(),
    };
    let agents = AgentKind::ALL
        .iter()
        .map(|&agent| {
            let prompt = slate_core::agents::prompt_for(
                agent,
                &sample,
                &settings,
                &env.home,
                env.sw_plugin.skills().as_deref(),
            )
            .unwrap_or_else(|_| "<prompt>".to_string());
            let session = SessionUse::New("<session id>".to_string());
            let cwd = PathBuf::from("<project repo>");
            let shown = |line: Result<slate_core::agents::CommandLine, _>| {
                line.map(|l: slate_core::agents::CommandLine| {
                    let mut text = format!(
                        "cd {} && {l}",
                        slate_core::agents::shell_quote(&l.cwd.display().to_string())
                    );
                    if let Some(stdin) = &l.stdin {
                        text.push_str(&format!("\n  stdin: {stdin}"));
                    }
                    text
                })
                .unwrap_or_else(|e: slate_core::agents::AgentError| e.to_string())
            };
            let path = env.find(&settings, agent).map(|p| p.display().to_string());
            AgentInfo {
                name: agent.name(),
                label: agent.label(),
                shown: settings.shows(agent, path.is_some()),
                path,
                headless: shown(slate_core::agents::headless_command(
                    &settings, agent, &prompt, &session, &cwd, None,
                )),
                interactive: shown(slate_core::agents::interactive_command(
                    &settings,
                    agent,
                    Some(&prompt),
                    &session,
                    &cwd,
                    None,
                )),
            }
        })
        .collect();
    Ok(AgentsView {
        agents,
        settings,
        computer: slate_core::claim::computer_name(""),
    })
}

/// What a run is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunFor {
    /// The Page's next sw step (Copy for agent's command), refused while
    /// the in-progress guard holds it.
    NextStep,
    /// Build anyway: the next step past the in-progress guard (a ticket in
    /// Doing with no agent heard).
    BuildAnyway,
    /// Build in a worktree: a ready ticket's build beside the one in
    /// progress, in its own worktree, terminal and session.
    Worktree,
    /// A continuous run's ticket: its build in the main checkout, in a
    /// terminal titled with its id, in a session of its own (held by the
    /// in-progress guard as the next step is).
    TicketSession,
    /// "Send answers" on a grill round: the grill skill again on its plan.
    SendAnswers,
}

impl WindowSpace<'_> {
    /// Everything a run of `agent` (else the default) on the Page at
    /// `path` needs: its prompt, mode (`mode`, else the step's default),
    /// folder, and the plan's session, started (and stored on the plan)
    /// when it has none for this agent.
    ///
    /// A Build's ticket is claimed on the way (`claims.rs`); start the
    /// request through [`WindowSpace::launch`], which gives it back if that
    /// fails, as this does when what comes after the claim fails.
    pub fn prepare_run(
        &self,
        path: &str,
        agent: Option<AgentKind>,
        mode: Option<RunMode>,
        purpose: RunFor,
        env: &AgentEnv,
    ) -> CommandResult<crate::agent::RunRequest> {
        let claim = std::cell::RefCell::default();
        let prepared = self.prepare(path, agent, mode, purpose, env, &claim);
        let claim = claim.into_inner();
        match prepared {
            Ok(req) => Ok(crate::agent::RunRequest { claim, ..req }),
            Err(e) => {
                self.give_back(&claim);
                Err(e)
            }
        }
    }

    fn prepare(
        &self,
        path: &str,
        agent: Option<AgentKind>,
        mode: Option<RunMode>,
        purpose: RunFor,
        env: &AgentEnv,
        claim: &std::cell::RefCell<RunClaim>,
    ) -> CommandResult<crate::agent::RunRequest> {
        let all = self.config.load_settings().map_err(message)?;
        let (mut settings, reviews) = (all.agents, all.code_review);
        let gated = self.review_gate();
        // The sw step this run is for, read before the agent is known: an
        // agent chosen at run time wins; otherwise the step's own choice
        // (`[agents] steps`) runs it, else the default agent.
        let step: Option<String> = self.with(|space| {
            let next = match purpose {
                RunFor::SendAnswers => space.answers_step(path).ok().map(|(next, _)| next),
                _ => space.for_claude_gated(path, &gated).ok(),
            };
            Ok(next.map(|next| next.command.name().to_string()))
        })?;
        let agent = agent.unwrap_or_else(|| {
            step.as_deref()
                .map(|step| settings.agent_for_step(step))
                .unwrap_or(settings.default)
        });
        let model = ready_agent(&mut settings, agent, step.as_deref(), env)?;
        let activity = self.activity();
        self.with(|space| {
            match (purpose, space.guard_of(path, &activity)) {
                // A worktree is its own checkout: only depending on the
                // ticket in progress (or being it) holds it.
                (
                    RunFor::Worktree,
                    Some(g @ (Guard::WaitsFor { .. } | Guard::InProgress { .. })),
                ) => return Err(g.refusal()),
                (RunFor::NextStep | RunFor::TicketSession, Some(g)) => return Err(g.refusal()),
                _ => {}
            }
            // Send answers runs the round's skill on the Page it asked about
            // (else the grill on its plan), from that Page: same folder,
            // session and live process as the run that asked.
            let (mut next, page) = match purpose {
                RunFor::NextStep
                | RunFor::BuildAnyway
                | RunFor::Worktree
                | RunFor::TicketSession => (
                    space.for_claude_gated(path, &gated).map_err(message)?,
                    path.to_string(),
                ),
                RunFor::SendAnswers => space.answers_step(path).map_err(message)?,
            };
            let path = page.as_str();
            // A Page in a plan runs in its project's repo, never the Space's
            // folder: refused (before anything is written) until it has one.
            let place = space.run_place(path, &env.home);
            let cwd = match (place.cwd, place.need, place.project) {
                (Some(cwd), _, _) => cwd,
                (None, _, Some(project)) => {
                    return Err(format!(
                        "`{project}` has no repo in _config.md: pick its project and repo first (Run asks for them)"
                    ));
                }
                (None, _, None) => {
                    return Err(format!(
                        "`{path}` is in a plan with no project: pick its project and repo first (Run asks for them)"
                    ));
                }
            };
            // Nothing here holds it: now the other computers.
            if next.command == slate_core::claude::SwCommand::Build {
                let made = self.claim_for(space, path, purpose)?;
                if let Some(made) = &made.made {
                    // A plan's Build builds the ticket claimed, no other.
                    next.file = space.path().join(&made.path);
                }
                *claim.borrow_mut() = made;
            }
            let next = space.with_tour(next, &reviews, &settings);
            // The ticket's id, for its terminal's title.
            let id_of = |path: &str| {
                space
                    .stack(path)
                    .ok()
                    .and_then(|s| s.into_iter().find(|t| t.path == path))
                    .map(|t| t.id)
            };
            // A run in the ticket's own session: its worktree (made, or
            // reused; none for a continuous run's main checkout) and its id.
            let own = match purpose {
                RunFor::TicketSession => Some((None, id_of(path))),
                RunFor::Worktree => {
                    let runner = slate_core::runner::SystemRunner::new(env.extra.clone());
                    let made = space.ticket_worktree(path, &env.home, &runner)?;
                    // Its build works on the branch the worktree is on.
                    if let Some(written) = space
                        .record_branch(path, &made.branch, Author::Slate)
                        .map_err(message)?
                    {
                        self.wrote(&written);
                    }
                    Some((Some(made.path), id_of(path)))
                }
                _ => None,
            };
            let cwd = match &own {
                Some((Some(dir), _)) => dir.clone(),
                _ => cwd,
            };
            // A ticket's own session runs in a terminal beside the plan's;
            // T3 Code has no terminal mode, so its runs stay headless, asked
            // for in a terminal or not.
            let mode = match own {
                _ if agent == AgentKind::T3 => RunMode::Headless,
                Some(_) => RunMode::Terminal,
                None => mode.unwrap_or(next.command.default_mode(agent)),
            };
            let mode = settings.run_mode_of(agent, mode);
            let prompt = slate_core::agents::prompt_for(
                agent,
                &next,
                &settings,
                &env.home,
                env.sw_plugin.skills().as_deref(),
            )
                .map_err(message)?;
            // Nobody can answer in the panel's chat: the skills ask through
            // a question round instead (`PANEL_NOTE`, `T3_NOTE`).
            let prompt = match mode {
                RunMode::Headless => slate_core::agents::panel_prompt(agent, &prompt),
                RunMode::Terminal | RunMode::App => prompt,
            };
            let plan = space.plan_of(path);
            // The run log is the session Page's (the plan, else the Page):
            // one without a `uid:` gets one first, as Copy link gives it.
            let plan_uid = match space.session_page(path) {
                Some(owner) => {
                    let ensured = space
                        .ensure_uid(&owner, &mut RandomUids, Author::Slate)
                        .map_err(message)?;
                    if let Some(written) = &ensured.written {
                        self.wrote(written);
                    }
                    Some(ensured.uid)
                }
                None => None,
            };
            // The plan's session, or a lone Page's own (kept the same way);
            // a worktree or continuous run's is its ticket's own.
            let log = self.run_log();
            if let Some((dir, id)) = own {
                let ensured = space
                    .ensure_uid(path, &mut RandomUids, Author::Slate)
                    .map_err(message)?;
                if let Some(written) = &ensured.written {
                    self.wrote(written);
                }
                let (session, store) = run_session(
                    mode,
                    log.current(&ensured.uid).as_ref(),
                    agent,
                    slate_core::agents::new_session_id,
                );
                if let Some(store) = store {
                    log.set_current(&ensured.uid, Some(&store)).map_err(message)?;
                }
                return Ok(crate::agent::RunRequest {
                    space: space.name().to_string(),
                    page: page.clone(),
                    plan,
                    plan_uid,
                    agent,
                    model: model.clone(),
                    mode,
                    prompt,
                    cwd,
                    terminal: env.terminal(&settings),
                    wezterm: env.wezterm(),
                    session,
                    settings: settings.clone(),
                    path: env.child_path(),
                    ticket: Some(page),
                    worktree: dir,
                    title: id,
                    claim: RunClaim::default(),
                });
            }
            // An older plan's `agent_session:` line moves to the store first.
            let moved = space
                .migrate_agent_session(path, &log, &mut RandomUids, Author::Slate)
                .map_err(message)?;
            self.wrote_all(&moved);
            let (session, store) = run_session(
                mode,
                space.agent_session(path, &log).as_ref(),
                agent,
                slate_core::agents::new_session_id,
            );
            if let Some(store) = store {
                let written = space
                    .set_agent_session(path, Some(&store), &log, &mut RandomUids, Author::Slate)
                    .map_err(message)?;
                self.wrote_all(&written);
            }
            Ok(crate::agent::RunRequest {
                space: space.name().to_string(),
                page,
                plan,
                plan_uid,
                agent,
                model: model.clone(),
                mode,
                prompt,
                cwd,
                terminal: env.terminal(&settings),
                wezterm: env.wezterm(),
                session,
                settings: settings.clone(),
                path: env.child_path(),
                ticket: None,
                worktree: None,
                title: None,
                claim: RunClaim::default(),
            })
        })
    }

    /// The stored session of the Page's plan (else of the Page) and its
    /// folder, for Open in terminal.
    pub fn plan_session_of(&self, path: &str, env: &AgentEnv) -> CommandResult<StoredSession> {
        self.with(|space| {
            let page = space
                .session_page(path)
                .ok_or_else(|| format!("no Page `{path}`, so it has no agent session"))?;
            let session = space.agent_session(path, &self.run_log()).ok_or_else(|| {
                format!("`{page}` has no agent session yet: run an agent on it first (SPC a a)")
            })?;
            Ok(StoredSession {
                plan: space.plan_of(&page),
                cwd: space.agent_cwd(&page, &env.home),
                page,
                session,
            })
        })
    }

    /// New session: drops the agent session of the Page's plan (or of the
    /// lone Page). Returns that plan or Page.
    pub fn drop_agent_session(&self, path: &str) -> CommandResult<Option<String>> {
        self.with(|space| {
            let Some(plan) = space.session_page(path) else {
                return Ok(None);
            };
            let written = space
                .set_agent_session(path, None, &self.run_log(), &mut RandomUids, Author::User)
                .map_err(message)?;
            self.wrote_all(&written);
            Ok(Some(plan))
        })
    }

    /// Where the plans' runs and agent sessions are kept (the data dir).
    pub(super) fn run_log(&self) -> slate_core::runs::RunLog {
        slate_core::runs::RunLog::new(self.config.runs_dir())
    }

    fn wrote_all(&self, written: &[slate_core::pages::Written]) {
        for w in written {
            self.wrote(w);
        }
    }
}

/// The session a Page shares ([`WindowSpace::plan_session_of`]).
#[derive(Debug, Clone)]
pub struct StoredSession {
    /// Its plan's `plan.md`, else the Page itself: the session's key.
    pub page: String,
    /// The plan, when it is one.
    pub plan: Option<String>,
    pub session: AgentSession,
    /// Where it runs.
    pub cwd: PathBuf,
}

/// A plan's agent sessions, as its Sessions view shows them.
#[derive(Debug, Clone, Serialize)]
pub struct PlanSessions {
    /// The plan's `plan.md`.
    pub plan: String,
    pub title: String,
    pub sessions: Vec<SessionView>,
}

/// One session, and whether "View conversation" has a transcript to open.
#[derive(Debug, Clone, Serialize)]
pub struct SessionView {
    #[serde(flatten)]
    pub summary: slate_core::runs::SessionSummary,
    pub transcript: bool,
}

/// An agent session at work now, for the BOARD sidebar's Agents tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LiveSession {
    pub id: String,
    /// "Claude", "OpenCode", or the MCP client's name.
    pub agent: String,
    /// The plan it works on, when its Pages are in one.
    pub plan: Option<String>,
    pub plan_title: Option<String>,
    /// The Pages it wrote lately.
    pub pages: Vec<String>,
    /// Unix seconds.
    pub last_seen: i64,
}

/// How presence names a client: `claude-code` → Claude.
pub(super) fn client_label(client: &str) -> String {
    let lower = client.to_lowercase();
    if lower.contains("claude") {
        "Claude".to_string()
    } else if lower.contains("opencode") {
        "OpenCode".to_string()
    } else {
        client.to_string()
    }
}

/// The live sessions in `space`: processes slate runs (`live`) and MCP
/// sessions writing its Pages (`presence`), one row per session id, each
/// with the plan it works on (`plan_of`) and that plan's title.
pub fn live_sessions(
    space: &str,
    live: &[crate::agent::LiveProcess],
    presence: &[slate_core::presence::SessionPresence],
    plan_of: impl Fn(&str) -> Option<(String, String)>,
) -> Vec<LiveSession> {
    let mut rows: Vec<LiveSession> = Vec::new();
    for p in presence {
        let pages: Vec<String> = p
            .pages
            .iter()
            .filter(|t| t.space == space)
            .map(|t| t.path.clone())
            .collect();
        if pages.is_empty() {
            continue;
        }
        let plan = pages.iter().find_map(|page| plan_of(page));
        rows.push(LiveSession {
            id: p.id.clone(),
            agent: client_label(&p.client),
            plan_title: plan.as_ref().map(|(_, t)| t.clone()),
            plan: plan.map(|(p, _)| p),
            pages,
            last_seen: p.last_seen,
        });
    }
    for l in live.iter().filter(|l| l.space == space) {
        if rows.iter().any(|r| r.id == l.session) {
            continue;
        }
        let plan = plan_of(&l.plan);
        // A process on a Page outside any plan is keyed by that Page.
        let pages = match plan {
            Some(_) => Vec::new(),
            None => vec![l.plan.clone()],
        };
        rows.push(LiveSession {
            id: l.session.clone(),
            agent: l.agent.short().to_string(),
            plan_title: plan.as_ref().map(|(_, t)| t.clone()),
            plan: plan.map(|(p, _)| p),
            pages,
            last_seen: l.last_active,
        });
    }
    rows.sort_by(|a, b| b.last_seen.cmp(&a.last_seen).then(a.id.cmp(&b.id)));
    rows
}

impl WindowSpace<'_> {
    /// The Page's next step with `agent` (else the default): the run
    /// buttons' label.
    pub fn next_step(
        &self,
        path: &str,
        agent: Option<AgentKind>,
    ) -> CommandResult<slate_core::agents::NextStep> {
        let settings = self.config.load_settings().map_err(message)?;
        let agent = agent.unwrap_or(settings.agents.default);
        let gated = self.review_gate();
        let activity = self.activity();
        self.with(|space| {
            let mut step = space
                .next_step_gated(path, agent, &gated)
                .map_err(message)?;
            step.guard = space.guard_of(path, &activity);
            Ok(step)
        })
    }

    /// Where a run on the Page at `path` starts, or what Run must ask
    /// first (its plan's project, the project's repo).
    pub fn run_place(
        &self,
        path: &str,
        env: &AgentEnv,
    ) -> CommandResult<slate_core::run_project::RunPlace> {
        self.with(|space| Ok(space.run_place(path, &env.home)))
    }

    /// Run's answer: the plan's project and (when given) the project's repo,
    /// written through slate-core; where the run starts now.
    pub fn set_run_project(
        &self,
        path: &str,
        project: &str,
        repo: Option<&str>,
        env: &AgentEnv,
    ) -> CommandResult<slate_core::run_project::RunPlace> {
        self.with(|space| {
            let written = space
                .set_run_project(path, project, repo, self.config, Author::Slate)
                .map_err(message)?;
            for w in &written {
                self.wrote(w);
            }
            Ok(())
        })?;
        // The Space again: the repo may be in the config now.
        self.run_place(path, env)
    }

    /// Settings → Agents → Connect's Projects: each project with its repo.
    pub fn project_repos(&self) -> CommandResult<Vec<slate_core::run_project::ProjectRepo>> {
        self.with(|space| Ok(space.project_repos(self.config.home())))
    }

    /// Connect's Browse… (a repo) and Clear (`None`) on a project's `_config.md` row.
    pub fn set_project_repo(&self, project: &str, repo: Option<&str>) -> CommandResult<()> {
        self.with(|space| {
            let written = space
                .set_project_repo(project, repo, self.config, Author::User)
                .map_err(message)?;
            if let Some(written) = &written {
                self.wrote(written);
            }
            Ok(())
        })
    }

    /// The Page whose sessions `path` shares (its plan, else itself, see
    /// `Space::session_page`) and that Page's title.
    fn session_page_and_title(space: &Space, path: &str) -> Option<(String, String)> {
        let owner = space.session_page(path)?;
        Some((owner.clone(), Self::title_of(space, &owner)?))
    }

    /// The plan of the Page at `path`: its `plan.md` and title.
    pub(super) fn plan_and_title(space: &Space, path: &str) -> Option<(String, String)> {
        let plan = space.plan_of(path)?;
        Some((plan.clone(), Self::title_of(space, &plan)?))
    }

    /// A plan's or Page's title: its card's, else its first `# ` heading,
    /// else its file name. None when it can't be read.
    fn title_of(space: &Space, path: &str) -> Option<String> {
        let page = space.read(path).ok()?;
        Some(
            slate_core::page_cards::PageCard::read(space.name(), path, page.text())
                .map(|c| c.title)
                .unwrap_or_else(|| slate_core::search::title(path, page.text())),
        )
    }

    /// The sessions of the plan holding the Page at `path` (else of the
    /// Page itself), from its run log, its current session and the
    /// sessions `live` now.
    pub fn plan_sessions(
        &self,
        path: &str,
        live: &[String],
        env: &AgentEnv,
    ) -> CommandResult<PlanSessions> {
        self.with(|space| {
            let (plan, title) = Self::session_page_and_title(space, path)
                .ok_or_else(|| format!("no Page `{path}`, so it has no sessions"))?;
            let runs = space
                .read(&plan)
                .map_err(message)?
                .uid()
                .map(|uid| self.run_log().runs(&uid))
                .unwrap_or_default();
            let current = space.agent_session(&plan, &self.run_log());
            let cwd = space.agent_cwd(&plan, &env.home);
            let sessions = slate_core::runs::sessions(&runs, current.as_ref(), live)
                .into_iter()
                .map(|summary| SessionView {
                    transcript: slate_core::transcript::transcript_of(
                        &env.home,
                        &cwd,
                        summary.agent,
                        &summary.id,
                    )
                    .is_some(),
                    summary,
                })
                .collect();
            Ok(PlanSessions {
                plan,
                title,
                sessions,
            })
        })
    }

    /// Make current: the agent session of the Page's plan (else of the
    /// Page) becomes `session`.
    pub fn make_session_current(
        &self,
        path: &str,
        session: &AgentSession,
    ) -> CommandResult<String> {
        self.with(|space| {
            let plan = space
                .session_page(path)
                .ok_or_else(|| format!("no Page `{path}`"))?;
            let written = space
                .set_agent_session(
                    path,
                    Some(session),
                    &self.run_log(),
                    &mut RandomUids,
                    Author::User,
                )
                .map_err(message)?;
            self.wrote_all(&written);
            Ok(plan)
        })
    }

    /// Forget: the session's runs leave the log of the Page's plan (else
    /// of the Page), and its current session goes when it is this one.
    /// Returns that plan or Page.
    pub fn forget_session(&self, path: &str, id: &str) -> CommandResult<String> {
        self.with(|space| {
            let plan = space
                .session_page(path)
                .ok_or_else(|| format!("no Page `{path}`"))?;
            if let Some(uid) = space.read(&plan).map_err(message)?.uid() {
                self.run_log()
                    .forget(&uid, id)
                    .map_err(|e| format!("can't forget the session: {e}"))?;
            }
            let log = self.run_log();
            if space.agent_session(&plan, &log).is_some_and(|s| s.id == id) {
                let written = space
                    .set_agent_session(path, None, &log, &mut RandomUids, Author::User)
                    .map_err(message)?;
                self.wrote_all(&written);
            }
            Ok(plan)
        })
    }

    /// View conversation: the agent's own transcript of `session`.
    pub fn session_transcript(
        &self,
        path: &str,
        session: &AgentSession,
        env: &AgentEnv,
    ) -> CommandResult<Vec<slate_core::transcript::Turn>> {
        self.with(|space| {
            let cwd = space.agent_cwd(path, &env.home);
            let file =
                slate_core::transcript::transcript_of(&env.home, &cwd, session.agent, &session.id)
                    .ok_or_else(|| {
                        format!(
                            "{} keeps no transcript of session {} that slate can find",
                            session.agent.label(),
                            session.id
                        )
                    })?;
            slate_core::transcript::read_transcript(&file)
                .map_err(|e| format!("can't read {}: {e}", file.display()))
        })
    }

    /// The live sessions in this Space (see [`live_sessions`]).
    pub fn live_sessions(
        &self,
        live: &[crate::agent::LiveProcess],
        presence: &[slate_core::presence::SessionPresence],
    ) -> CommandResult<Vec<LiveSession>> {
        self.with(|space| {
            Ok(live_sessions(space.name(), live, presence, |page| {
                Self::plan_and_title(space, page)
            }))
        })
    }
}

/// Readies `settings` to run `agent` for the sw step `step`, refused when it
/// isn't installed. Gives the model it runs with: the step's own while that
/// is the step's agent (`[agents] steps`, its model), else the agent's
/// default (`[agents] <agent>_model`).
pub(super) fn ready_agent(
    settings: &mut AgentsSettings,
    agent: AgentKind,
    step: Option<&str>,
    env: &AgentEnv,
) -> CommandResult<Option<String>> {
    let model = match step {
        Some(step) if settings.agent_for_step(step) == agent => settings.model_for_step(step),
        _ => settings.model_for(agent),
    }
    .map(str::to_string);
    let cli = env
        .find(settings, agent)
        .ok_or_else(|| not_installed(agent))?;
    // Run the CLI found, not a name the app's PATH can't find.
    let commands = settings_mut(settings, agent);
    for template in [&mut commands.headless, &mut commands.interactive] {
        *template = with_program(template, &cli);
    }
    Ok(model)
}

pub(super) fn not_installed(agent: AgentKind) -> String {
    format!(
        "{} isn't installed (no `{}` on the PATH or in the usual folders): see Settings → Agents",
        agent.label(),
        agent.name()
    )
}

pub(super) fn settings_mut(
    settings: &mut AgentsSettings,
    agent: AgentKind,
) -> &mut slate_core::agents::AgentCommands {
    match agent {
        AgentKind::Claude => &mut settings.claude,
        AgentKind::OpenCode => &mut settings.opencode,
        AgentKind::T3 => &mut settings.t3,
    }
}

/// The session a run continues or starts, and the one to store
/// ([`crate::agent::plan_session`]); neither for a run in the agent's app,
/// which makes its own.
fn run_session(
    mode: RunMode,
    stored: Option<&AgentSession>,
    agent: AgentKind,
    new_id: impl FnOnce() -> String,
) -> (Option<SessionUse>, Option<AgentSession>) {
    if mode == RunMode::App {
        return (None, None);
    }
    let (session, store) = crate::agent::plan_session(stored, agent, new_id);
    (Some(session), store)
}
