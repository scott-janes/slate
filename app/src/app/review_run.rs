//! Request changes on a code review (`slate_core::code_review`): the user's
//! round is written, and the session that built the change is resumed on its
//! comments ([`WindowSpace::request_code_changes`]). A run of its own beside
//! those of `RunFor`: always in a terminal (an agent's panel and app can't
//! take it; T3 Code's runs are headless and have the shell), in the folder
//! that session ran in. All that can refuse it is asked before anything is
//! written; after that, an agent that can't start is no error but a prompt
//! to paste.

use std::path::Path;

use slate_core::activity::{Activity, ActivityState};
use slate_core::claim::Past;
use slate_core::claude::{ForClaude, SwCommand};
use slate_core::in_progress::Guard;

use super::*;

/// What Request changes did, once the comments are saved and the ticket is
/// in Doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangesSent {
    /// The agent in words: "Claude".
    pub agent: &'static str,
    /// What the agent is told, to paste when it wasn't started.
    pub prompt: String,
    /// Why no agent was started; none: it was.
    pub held: Option<String>,
    /// The claim on the ticket, which stays when nothing was started too: its
    /// prompt is to be pasted on this computer.
    #[serde(skip)]
    pub claim: crate::agent::RunClaim,
}

/// Where a change is gone on with.
struct Builder {
    /// The session that built it, if this computer still has it.
    session: Option<AgentSession>,
    /// It is (or will be) the ticket's own, not its plan's.
    own: bool,
    /// The ticket's worktree it ran in; none: the project's repo.
    worktree: Option<PathBuf>,
}

impl Builder {
    /// The ticket's own session (a worktree or in-order run) in the folder it
    /// ran in, else its plan's. A session whose worktree is gone can't be
    /// resumed, and one that was dropped leaves its worktree.
    fn of(space: &Space, path: &str, log: &slate_core::runs::RunLog) -> Self {
        let uid = |page: &str| space.read(page).ok().and_then(|p| p.uid());
        let owner = space.session_page(path);
        let runs = owner.as_deref().and_then(uid).map(|uid| log.runs(&uid));
        let runs = runs.unwrap_or_default();
        let current = (owner.as_deref() != Some(path))
            .then(|| uid(path).and_then(|uid| log.current(&uid)))
            .flatten();
        let id = current.as_ref().map(|s| s.id.as_str());
        let its = |r: &&slate_core::runs::RunRecord| id.is_some() && r.session.as_deref() == id;
        let on_it = |r: &&slate_core::runs::RunRecord| r.ticket.as_deref() == Some(path);
        let last = runs.iter().rev().find(its);
        let last = last.or_else(|| runs.iter().rev().find(on_it));
        let folder = last.and_then(|r| r.worktree.as_deref()).map(Path::new);
        let worktree = folder.filter(|dir| dir.is_dir()).map(Path::to_path_buf);
        let own = current.is_some() || worktree.is_some();
        Self {
            session: match own {
                true => current.filter(|_| worktree.is_some() || folder.is_none()),
                false => space.agent_session(path, log),
            },
            own,
            worktree,
        }
    }

    /// Why no second agent goes on with the session: it is still open. One of
    /// slate's own processes that only waits (`live`) is taken over, as any
    /// run does; a T3 Code thread takes another message once its turn ended.
    fn open(&self, activity: &[Activity], live: &[String]) -> Option<String> {
        let session = self.session.as_ref()?;
        let agent = session.agent.short();
        let live = live.contains(&session.id);
        let state = activity
            .iter()
            .find(|a| a.session == session.id)
            .map(|a| a.state);
        let t3 = session.agent == AgentKind::T3;
        match state {
            Some(ActivityState::Working) => Some(format!(
                "{agent} is still working in the session that built this"
            )),
            Some(ActivityState::Waiting) if !t3 && !live => {
                Some(format!("The {agent} session that built this is still open"))
            }
            _ if t3 && live => Some(format!(
                "{agent} still has a turn going in the thread that built this"
            )),
            _ => None,
        }
    }
}

impl WindowSpace<'_> {
    /// Sends the code review of the Page at `path` back to the agent that
    /// built it: the note and the round's end on the review's Page, the
    /// ticket to Doing, and that agent's session resumed with `start`. While
    /// the session is open (`live`: the sessions of slate's own processes),
    /// nothing is started.
    pub fn request_code_changes(
        &self,
        path: &str,
        asked: &Asked,
        today: Date,
        env: &AgentEnv,
        live: &[String],
        start: &StartRun,
    ) -> CommandResult<ChangesSent> {
        let all = self.config.load_settings().map_err(message)?;
        let (mut settings, reviews) = (all.agents, all.code_review);
        let log = self.run_log();
        let activity = self.activity();
        self.with(|space| {
            let changes = space
                .changes(path, asked, self.config.home(), today)
                .map_err(message)?;
            let builder = Builder::of(space, path, &log);
            let step = SwCommand::Build.name();
            let agent = match &builder.session {
                Some(session) => session.agent,
                None => settings.agent_for_step(step),
            };
            let model = ready_agent(&mut settings, agent, Some(step), env)?;
            if builder.worktree.is_none() {
                checkout_is_free(space, path, builder.session.as_ref(), &activity)?;
            }
            let skills = env.sw_plugin.skills();
            let prompt = |review: &str| {
                let next = ForClaude {
                    review: Some(space.path().join(review)),
                    ..ForClaude::new(SwCommand::Build, space.path().join(path))
                };
                let next = space.with_tour(next, &reviews, &settings);
                slate_core::agents::prompt_for(
                    agent,
                    &next,
                    &settings,
                    &env.home,
                    skills.as_deref(),
                )
                .map_err(message)
            };
            prompt(&changes.review)?;
            let past = match builder.worktree {
                Some(_) => Past::Plan,
                None => Past::Nothing,
            };
            let claim = self
                .claim_page(space, path, past)
                .map_err(|e| format!("not sent: {e}"))?;

            let done = space
                .request_changes(path, asked, Author::User, today, claim.made.as_deref())
                .map_err(message)
                .inspect_err(|_| self.give_back(&claim))?;
            for written in done.review.iter().chain(&done.page) {
                self.wrote(written);
            }
            // Another computer's review may have come with the claim.
            let prompt = prompt(&done.at)?;

            let held = builder.open(&activity, live).or_else(|| {
                let cwd = builder.worktree.clone().unwrap_or(changes.repo);
                self.resume(space, path, &builder, agent, |plan_uid, session| {
                    let (mode, prompt) = match agent {
                        AgentKind::T3 => (
                            RunMode::Headless,
                            slate_core::agents::panel_prompt(agent, &prompt),
                        ),
                        _ => (RunMode::Terminal, prompt.clone()),
                    };
                    start(crate::agent::RunRequest {
                        space: space.name().to_string(),
                        page: path.to_string(),
                        plan: space.plan_of(path),
                        plan_uid,
                        agent,
                        model,
                        mode,
                        prompt,
                        cwd,
                        terminal: env.terminal(&settings),
                        wezterm: env.wezterm(),
                        session: Some(session),
                        path: env.child_path(),
                        ticket: builder.own.then(|| path.to_string()),
                        worktree: builder.worktree.clone(),
                        title: ticket_id(space, path),
                        settings,
                        claim: claim.clone(),
                    })
                })
                .err()
                .map(|e| format!("{} didn't start: {e}", agent.short()))
            });
            Ok(ChangesSent {
                agent: agent.short(),
                prompt,
                held,
                claim,
            })
        })
    }

    /// Runs `start` with the builder's session, or a new one, which is kept
    /// for the next run once it has started (T3 Code names its own).
    fn resume(
        &self,
        space: &Space,
        path: &str,
        builder: &Builder,
        agent: AgentKind,
        start: impl FnOnce(Option<String>, SessionUse) -> Result<crate::agent::RunRecord, String>,
    ) -> CommandResult<()> {
        let uid = |page: &str| -> CommandResult<String> {
            let ensured = space
                .ensure_uid(page, &mut RandomUids, Author::Slate)
                .map_err(message)?;
            if let Some(written) = &ensured.written {
                self.wrote(written);
            }
            Ok(ensured.uid)
        };
        // The run log is the session Page's, as `prepare_run` has it.
        let plan_uid = space.session_page(path).map(|p| uid(&p)).transpose()?;
        let (session, store) = crate::agent::plan_session(
            builder.session.as_ref(),
            agent,
            slate_core::agents::new_session_id,
        );
        start(plan_uid.clone(), session)?;
        if let Some(store) = store.filter(|s| s.agent != AgentKind::T3) {
            let of = match builder.own {
                true => Some(uid(path)?),
                false => plan_uid,
            };
            if let Some(of) = of {
                self.run_log()
                    .set_current(&of, Some(&store))
                    .map_err(message)?;
            }
        }
        Ok(())
    }
}

/// Refused while another ticket of the plan builds in the project's repo.
/// What `session`, the one to resume, or this very Page's agent is doing
/// doesn't count: they are who it is sent to.
fn checkout_is_free(
    space: &Space,
    path: &str,
    session: Option<&AgentSession>,
    activity: &[Activity],
) -> CommandResult<()> {
    let others: Vec<Activity> = activity
        .iter()
        .filter(|a| a.page != path && session.is_none_or(|s| s.id != a.session))
        .cloned()
        .collect();
    match space.guard_of(path, &others) {
        Some(guard @ (Guard::Busy { .. } | Guard::WaitsFor { .. })) => {
            Err(format!("not sent: {}", guard.refusal()))
        }
        _ => Ok(()),
    }
}

/// The ticket's id, for its terminal's title.
fn ticket_id(space: &Space, path: &str) -> Option<String> {
    let page = space.read(path).ok()?;
    PageCard::read(space.name(), path, page.text())?.ticket_id
}
