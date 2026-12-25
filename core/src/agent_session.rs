//! A plan's agent session (`docs/space-format.md`, "A plan's agent
//! session"): bookkeeping, so it is kept out of the Space, in the plan's
//! run store in the data dir (`runs::RunLog::current`), keyed by the
//! plan's `uid:`. An older plan's `agent_session:` frontmatter line still
//! reads until it is moved there ([`Space::migrate_agent_session`],
//! `slate migrate-sessions`), which removes only that line.

use crate::agents::{AgentSession, SESSION_KEY};
use crate::format::Document;
use crate::history::{By, HistoryError};
use crate::links::UidSource;
use crate::pages::{Author, PageError, Written};
use crate::runs::RunLog;
use crate::spaces::Space;
use crate::status::Migrated;

/// The commit subject `slate migrate-sessions` commits with.
pub const MIGRATE_SUBJECT: &str = "slate: move agent sessions out of plans";

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error("`{page}` isn't in a plan (a folder holding a plan.md)")]
    NoPlan { page: String },
    #[error("couldn't keep the plan's agent session: {0}")]
    Store(#[from] std::io::Error),
    #[error(transparent)]
    History(#[from] HistoryError),
}

fn is_plan_md(path: &str) -> bool {
    path == "plan.md" || path.ends_with("/plan.md")
}

impl Space {
    /// The agent session of the plan holding the Page at `path`: the run
    /// store's for the plan's `uid:`, else an older `agent_session:` line.
    /// Writes nothing.
    pub fn agent_session(&self, path: &str, log: &RunLog) -> Option<AgentSession> {
        let plan = self.plan_of(path)?;
        let page = self.read(&plan).ok()?;
        page.uid().and_then(|uid| log.current(&uid)).or_else(|| {
            page.document()
                .value(SESSION_KEY)
                .and_then(AgentSession::parse)
        })
    }

    /// Sets (or with `None` drops) the agent session of the plan holding
    /// the Page at `path`, in the run store. A plan without a `uid:` gets
    /// one first; an older `agent_session:` line goes. Returns the plan's
    /// writes (none when it already had a `uid:` and no old line).
    pub fn set_agent_session(
        &self,
        path: &str,
        session: Option<&AgentSession>,
        log: &RunLog,
        uids: &mut dyn UidSource,
        by: Author,
    ) -> Result<Vec<Written>, SessionError> {
        let plan = self.plan_of(path).ok_or_else(|| SessionError::NoPlan {
            page: path.to_string(),
        })?;
        let mut written = Vec::new();
        let uid = match session {
            Some(_) => {
                let ensured = self.ensure_uid(&plan, uids, by.clone())?;
                written.extend(ensured.written);
                Some(ensured.uid)
            }
            None => self.read(&plan)?.uid(),
        };
        if let Some(uid) = &uid {
            log.set_current(uid, session)?;
        }
        written.extend(self.drop_session_line(&plan, by)?);
        Ok(written)
    }

    /// Moves an older `agent_session:` line on the plan holding the Page
    /// at `path` into the run store (unless the store has one for the plan
    /// already), giving the plan a `uid:` if it has none, and removes the
    /// line. Nothing to do (no plan, no line): no writes.
    pub fn migrate_agent_session(
        &self,
        path: &str,
        log: &RunLog,
        uids: &mut dyn UidSource,
        by: Author,
    ) -> Result<Vec<Written>, SessionError> {
        let Some(plan) = self.plan_of(path) else {
            return Ok(Vec::new());
        };
        let page = self.read(&plan)?;
        let doc = page.document();
        if doc.get(SESSION_KEY).is_none() {
            return Ok(Vec::new());
        }
        let old = doc.value(SESSION_KEY).and_then(AgentSession::parse);
        let mut written = Vec::new();
        if let Some(old) = old {
            let ensured = self.ensure_uid(&plan, uids, by.clone())?;
            written.extend(ensured.written);
            if log.current(&ensured.uid).is_none() {
                log.set_current(&ensured.uid, Some(&old))?;
            }
        }
        written.extend(self.drop_session_line(&plan, by)?);
        Ok(written)
    }

    /// `slate migrate-sessions`: moves every plan's `agent_session:` line
    /// into the run store, then commits the plans when the Space is in
    /// git. With `dry_run`, only lists them. In git, a plan with
    /// uncommitted edits refuses the whole run before anything moves; a
    /// run that fails partway commits the plans it already moved.
    pub fn migrate_agent_sessions(
        &self,
        log: &RunLog,
        uids: &mut dyn UidSource,
        dry_run: bool,
    ) -> Result<Migrated, SessionError> {
        let mut pages = Vec::new();
        for path in self.pages()?.into_iter().filter(|p| is_plan_md(p)) {
            let Ok(text) = std::fs::read_to_string(self.path().join(&path)) else {
                continue;
            };
            if Document::parse(text.as_str()).get(SESSION_KEY).is_some() {
                pages.push(path);
            }
        }
        if dry_run {
            return Ok(Migrated {
                pages,
                commit: None,
            });
        }
        self.refuse_uncommitted(&pages)?;
        let commit = |done: &[String]| {
            if done.is_empty() || !self.is_repo() {
                Ok(None)
            } else {
                self.commit_as(done, By::You, MIGRATE_SUBJECT)
            }
        };
        let mut done = Vec::new();
        for path in &pages {
            if let Err(e) = self.migrate_agent_session(path, log, uids, Author::User) {
                commit(&done)?;
                return Err(e);
            }
            done.push(path.clone());
        }
        let commit = commit(&done)?;
        Ok(Migrated { pages, commit })
    }

    /// Removes the `agent_session:` line from `plan` (only that line), if
    /// it has one.
    fn drop_session_line(&self, plan: &str, by: Author) -> Result<Option<Written>, PageError> {
        let page = self.read(plan)?;
        let mut doc = Document::parse(page.text());
        if doc.get(SESSION_KEY).is_none() {
            return Ok(None);
        }
        doc.remove(SESSION_KEY);
        self.write(plan, doc.as_str(), by).map(Some)
    }
}
