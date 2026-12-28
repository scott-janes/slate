//! Active Ticket Run Plans (`slate_core::ticket_runs`): a plan's parallel
//! or continuous run, kept in app state (lost on quit; Run picks up from
//! the Board). It starts what core says to start (a parallel run's tickets
//! as Build in a worktree; a continuous run's in the main checkout, in a
//! session of each ticket's own or the plan's), and again whenever the
//! Space changes (`advance`, from the watcher), so a ticket's Done starts
//! the next. A continuous run stops at a ticket Blocked or Awaiting you; a
//! run ends once none of its tickets is open.

use slate_core::page_cards::Column;
use slate_core::sync::Locked;
use slate_core::ticket_runs::{SessionChoice, TicketRunMode, TicketRunPlan};
use std::sync::Mutex;

use super::{AgentEnv, CommandResult, RunFor, WindowSpace, message};
use crate::agent::{RunRecord, RunRequest};

/// One run under way: its Space, its plan and the tickets it started.
struct Active {
    space: String,
    run: TicketRunPlan,
    started: Vec<String>,
}

/// The active Ticket Run Plans of every Space.
#[derive(Default)]
pub struct TicketRuns {
    active: Mutex<Vec<Active>>,
}

/// What `advance` did for a run: started a ticket, failed to, or stopped
/// the run (its toast: "Run stopped: TICK-004 is Awaiting you").
#[derive(Debug, Clone, PartialEq)]
pub enum Advanced {
    Started(Box<RunRecord>),
    Failed(String),
    Stopped(String),
}

impl Advanced {
    /// The run it started, if it did.
    #[cfg(test)]
    pub fn started(&self) -> Option<&RunRecord> {
        match self {
            Advanced::Started(run) => Some(run),
            _ => None,
        }
    }
}

/// Starts one run request (the app's `AgentRuns::run`).
pub type StartRun<'a> = dyn Fn(RunRequest) -> Result<RunRecord, String> + 'a;

impl TicketRuns {
    /// Starts `run` on `space` (replacing an active run of the same plan):
    /// every ticket it can start now, each start's record or why it
    /// failed (a ticket that failed leaves the run: Build it from its
    /// row). Nothing started → no run is kept.
    pub fn start(
        &self,
        space: &WindowSpace,
        run: TicketRunPlan,
        env: &AgentEnv,
        start: &StartRun,
    ) -> CommandResult<Vec<CommandResult<RunRecord>>> {
        let mut one = Active {
            space: space.space.to_string(),
            run,
            started: Vec::new(),
        };
        let results = start_due(&mut one, space, env, start)?;
        let mut active = self.active.locked();
        active.retain(|a| !(a.space == space.space && a.run.plan == one.run.plan));
        if !one.started.is_empty() {
            active.push(one);
        }
        Ok(results)
    }

    /// After a change in `space`: each of its active runs starts what is
    /// due now (a Done ticket freed a slot or unblocked one); a continuous
    /// run whose ticket went to Blocked or Awaiting you stops; a run with
    /// no open ticket left ends. What each did, for its toasts.
    pub fn advance(&self, space: &WindowSpace, env: &AgentEnv, start: &StartRun) -> Vec<Advanced> {
        let mut active = self.active.locked();
        let mut out = Vec::new();
        active.retain_mut(|a| {
            if a.space != space.space {
                return true;
            }
            let stop = space.with(|s| s.run_stopped(&a.run, &a.started).map_err(message));
            if let Ok(Some(stop)) = stop {
                out.push(Advanced::Stopped(stop.to_string()));
                return false;
            }
            match start_due(a, space, env, start) {
                Ok(results) => out.extend(results.into_iter().map(|r| match r {
                    Ok(run) => Advanced::Started(Box::new(run)),
                    Err(e) => Advanced::Failed(e),
                })),
                Err(e) => out.push(Advanced::Failed(e)),
            }
            space
                .with(|s| {
                    Ok(s.stack(&a.run.plan)
                        .map_err(message)?
                        .iter()
                        .any(|t| a.run.tickets.contains(&t.path) && t.column != Column::Done))
                })
                .unwrap_or(false)
        });
        out
    }

    /// How many runs are active on `space`.
    pub fn active(&self, space: &str) -> usize {
        self.active
            .locked()
            .iter()
            .filter(|a| a.space == space)
            .count()
    }
}

/// Starts each ticket core says is due for `a`: a parallel run's as Build
/// in a worktree, a continuous run's in the main checkout (its own session,
/// or the plan's as Build always used). One that failed leaves the run (so it holds no slot and isn't retried
/// on every change: Build it from its row).
fn start_due(
    a: &mut Active,
    space: &WindowSpace,
    env: &AgentEnv,
    start: &StartRun,
) -> CommandResult<Vec<CommandResult<RunRecord>>> {
    let due = space.with(|s| s.tickets_to_start(&a.run, &a.started).map_err(message))?;
    let purpose = match (a.run.mode, a.run.session) {
        (TicketRunMode::Continuous, SessionChoice::NewPerTicket) => RunFor::TicketSession,
        (TicketRunMode::Continuous, SessionChoice::Plan) => RunFor::NextStep,
        _ => RunFor::Worktree,
    };
    Ok(due
        .into_iter()
        .map(|ticket| {
            let result = space
                .prepare_run(&ticket, Some(a.run.agent), None, purpose, env)
                .and_then(start);
            match &result {
                Ok(_) => a.started.push(ticket),
                Err(_) => a.run.tickets.retain(|t| *t != ticket),
            }
            result
        })
        .collect())
}
