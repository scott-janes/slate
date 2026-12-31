//! Runs and sessions that open in the agent's own desktop app
//! (`slate_core::agents::OpensIn::App`).

use std::path::Path;

use slate_core::agents::{
    AgentKind, AgentSession, AppSession, app_new_session, app_session, link_handler, open_link,
};
use slate_core::platform::Os;

use super::super::env_for;
use super::{AgentRuns, RunRecord, RunRequest};

impl AgentRuns {
    /// Opens the run's prompt in a new session of the agent's app. The app
    /// makes the session, so the run has none; the plan's stays as it is.
    pub(super) fn run_in_app(&self, mut req: RunRequest) -> Result<RunRecord, String> {
        req.session = None;
        let link = app_new_session(req.agent, &req.prompt, &req.cwd)
            .ok_or_else(|| format!("{} has no app slate can open", req.agent.label()))?;
        let mut run = self.record(&req, link.clone());
        let opened = self.open_app_link(req.agent, &link);
        run.ended = Some((self.now)());
        run.exit_code = Some(if opened.is_ok() { 0 } else { 1 });
        self.push(run.clone());
        opened.map(|_| run)
    }

    /// Opens `session` in its agent's app; `cli` is the agent's, `path` its
    /// `PATH`. What was opened, for the toast.
    pub fn open_session_in_app(
        &self,
        session: &AgentSession,
        cli: &str,
        cwd: &Path,
        path: &str,
    ) -> Result<String, String> {
        match app_session(session.agent, &session.id, cli, cwd) {
            Some(AppSession::Run(mut line)) => {
                line.env = env_for(path, &session.id, session.agent);
                let (code, out) = self.runner.output(&line)?;
                if code != 0 {
                    return Err(format!(
                        "the {} app didn't open: {}",
                        session.agent.short(),
                        out.trim()
                    ));
                }
                Ok(line.to_string())
            }
            Some(AppSession::Link(link)) => {
                self.open_app_link(session.agent, &link)?;
                Ok(link)
            }
            None => Err(format!(
                "{} has no app slate can open",
                session.agent.label()
            )),
        }
    }

    fn open_app_link(&self, agent: AgentKind, link: &str) -> Result<(), String> {
        let missing = || {
            format!(
                "the {} app isn't installed: install it, or choose a terminal in Settings → Agents",
                agent.short()
            )
        };
        let open = open_link(self.os, link);
        match self.os {
            Os::Mac => match self.runner.output(&open)? {
                (0, _) => Ok(()),
                _ => Err(missing()),
            },
            Os::Linux => {
                if matches!(self.runner.output(&link_handler(link)), Ok((0, out)) if out.trim().is_empty())
                {
                    return Err(missing());
                }
                self.runner.launch(&open)
            }
            // Windows says itself when nothing opens the link.
            Os::Windows => self.runner.launch(&open),
        }
    }
}
