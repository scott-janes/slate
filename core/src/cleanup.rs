//! Cleaning up a plan's sessions once it has been Done for a while
//! (`[agents] cleanup_days`, 7 by default; 0 never): its Claude transcripts
//! (`crate::transcript`, with the session's folder beside each) go to the
//! Trash through an injected [`Trash`], its OpenCode sessions are deleted
//! with `opencode session delete` through `CommandRunner` (missing or
//! failing: skipped and reported), and its run log and `.session` files
//! (the plan's and its tickets', `crate::runs`) are deleted, unless
//! something was skipped (kept, so the next cleanup retries). T3 Code's
//! CLI can't delete a thread (it starts, sends, shows, configures and
//! lists them), so its threads stay in T3 Code and only slate's logs go.
//! A plan with a
//! run under way waits; a session another plan or Page uses stays. Pages
//! and worktrees are never touched. [`Cleanup`] is what went, for one toast.

use std::path::{Path, PathBuf};

use jiff::civil::Date;

use crate::agents::{AgentKind, AgentSession};
use crate::page_cards::Column;
use crate::runner::CommandRunner;
use crate::runs::RunLog;
use crate::spaces::Space;
use crate::transcript::find_claude_transcript;

/// Moves a file or folder to the Trash (a fake in tests).
pub trait Trash: Send + Sync {
    fn trash(&self, file: &Path) -> Result<(), String>;
}

/// The system's Trash (the Recycle Bin on Windows). On macOS through its
/// `trash` command, so Put Back works.
pub struct SystemTrash<'a>(pub &'a dyn CommandRunner);

impl Trash for SystemTrash<'_> {
    #[cfg(not(target_os = "macos"))]
    fn trash(&self, file: &Path) -> Result<(), String> {
        trash::delete(file).map_err(|e| e.to_string())
    }

    #[cfg(target_os = "macos")]
    fn trash(&self, file: &Path) -> Result<(), String> {
        let at = file.display().to_string();
        let cwd = file.parent().unwrap_or(Path::new("/"));
        let ran = self.0.run("trash", &[&at], cwd)?;
        if ran.ok() {
            Ok(())
        } else {
            Err(ran.stderr.trim().to_string())
        }
    }
}

/// What a cleanup did.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Cleanup {
    /// The plans cleaned up (their `plan.md`).
    pub plans: Vec<String>,
    /// The Claude transcripts (and their folders) moved to the Trash.
    pub trashed: Vec<PathBuf>,
    /// The OpenCode sessions deleted.
    pub opencode: Vec<String>,
    /// How many run logs and `.session` files were deleted.
    pub logs: usize,
    /// What couldn't be removed, and why.
    pub skipped: Vec<String>,
}

impl Cleanup {
    pub fn is_empty(&self) -> bool {
        self.plans.is_empty() && self.skipped.is_empty()
    }
}

impl Space {
    /// The plans whose `status:` is Done and whose `done:` date is more
    /// than `days` days before `today`; none when `days` is 0.
    pub fn plans_done_over(&self, days: u32, today: Date) -> Vec<String> {
        if days == 0 {
            return Vec::new();
        }
        let Ok(pages) = self.pages() else {
            return Vec::new();
        };
        pages
            .into_iter()
            .filter(|p| p == "plan.md" || p.ends_with("/plan.md"))
            .filter(|p| {
                let Ok(page) = self.read(p) else {
                    return false;
                };
                let doc = page.document();
                let done = doc.value("done").and_then(|d| d.parse::<Date>().ok());
                crate::status::read(p, doc).column == Column::Done
                    && done.is_some_and(|d| {
                        today.since(d).is_ok_and(|span| {
                            span.get_days() > i32::try_from(days).unwrap_or(i32::MAX)
                        })
                    })
            })
            .collect()
    }

    /// Cleans up the sessions of every plan Done more than `days` days
    /// before `today` (see the module comment); `~/` is `home`.
    pub fn clean_up_sessions(
        &self,
        days: u32,
        today: Date,
        log: &RunLog,
        home: &Path,
        runner: &dyn CommandRunner,
        trash: &dyn Trash,
    ) -> Cleanup {
        let mut done = Cleanup::default();
        for plan in self.plans_done_over(days, today) {
            let before = (
                done.trashed.len(),
                done.opencode.len(),
                done.logs,
                done.skipped.len(),
            );
            self.clean_up_plan(&plan, log, home, runner, trash, &mut done);
            let after = (
                done.trashed.len(),
                done.opencode.len(),
                done.logs,
                done.skipped.len(),
            );
            if after != before {
                done.plans.push(plan);
            }
        }
        done
    }

    fn clean_up_plan(
        &self,
        plan: &str,
        log: &RunLog,
        home: &Path,
        runner: &dyn CommandRunner,
        trash: &dyn Trash,
        done: &mut Cleanup,
    ) {
        // The plan's uid and its tickets', each with its Page.
        let mut owners: Vec<(String, String)> = Vec::new();
        let uid_of = |path: &str| self.read(path).ok().and_then(|p| p.uid());
        if let Some(uid) = uid_of(plan) {
            owners.push((uid, plan.to_string()));
        }
        for ticket in self.stack(plan).unwrap_or_default() {
            if let Some(uid) = uid_of(&ticket.path) {
                owners.push((uid, ticket.path));
            }
        }
        let uids: Vec<String> = owners.iter().map(|(u, _)| u.clone()).collect();
        // A run under way: the plan waits for another day.
        if uids.iter().any(|u| log.runs(u).iter().any(|r| r.running)) {
            return;
        }
        // A session another plan or Page still uses stays.
        let elsewhere = log.sessions_elsewhere(&uids);
        // Every session: each owner's current one, then each run's (in the
        // folder it ran in), once each.
        let mut sessions: Vec<(AgentSession, PathBuf)> = Vec::new();
        let mut add = |session: AgentSession, cwd: PathBuf| {
            if !elsewhere.contains(&session.id) && !sessions.iter().any(|(s, _)| s.id == session.id)
            {
                sessions.push((session, cwd));
            }
        };
        for (uid, page) in &owners {
            if let Some(current) = log.current(uid) {
                add(current, self.agent_cwd(page, home));
            }
            for run in log.runs(uid) {
                let Some(id) = run.session else { continue };
                let cwd = match &run.worktree {
                    Some(dir) => PathBuf::from(dir),
                    None => self.agent_cwd(&run.page, home),
                };
                add(
                    AgentSession {
                        agent: run.agent,
                        id,
                    },
                    cwd,
                );
            }
        }
        let skipped_before = done.skipped.len();
        for (session, cwd) in sessions {
            match session.agent {
                AgentKind::Claude => {
                    let Some(file) = find_claude_transcript(home, &cwd, &session.id) else {
                        continue;
                    };
                    let folder = file.with_extension("");
                    for f in [file, folder].into_iter().filter(|f| f.exists()) {
                        match trash.trash(&f) {
                            Ok(()) => done.trashed.push(f),
                            Err(e) => done
                                .skipped
                                .push(format!("{} not moved to the Trash: {e}", f.display())),
                        }
                    }
                }
                AgentKind::OpenCode => {
                    let ran = runner.run("opencode", &["session", "delete", &session.id], home);
                    match ran {
                        Ok(r) if r.ok() => done.opencode.push(session.id),
                        Ok(r) => done.skipped.push(format!(
                            "OpenCode session {} not removed: {}",
                            session.id,
                            r.stderr.trim()
                        )),
                        Err(e) => done
                            .skipped
                            .push(format!("OpenCode session {} not removed: {e}", session.id)),
                    }
                }
                // T3 Code's CLI can't delete a thread, so it stays there;
                // the plan's logs below are deleted all the same.
                AgentKind::T3 => {}
            }
        }
        // Something couldn't go: the logs stay, so the next cleanup retries.
        if done.skipped.len() > skipped_before {
            return;
        }
        for uid in &uids {
            match log.remove(uid) {
                Ok(n) => done.logs += n,
                Err(e) => done.skipped.push(format!("run log {uid} not deleted: {e}")),
            }
        }
    }
}
