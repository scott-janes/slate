//! Active Ticket Run Plans (`slate_core::ticket_runs`): a plan's parallel
//! run, kept in app state (lost on quit; Run picks up from the Board). It
//! starts what core says to start, each ticket as Build in a worktree (its
//! own worktree, titled terminal and session), and again whenever the
//! Space changes (`advance`, from the watcher), so a ticket's Done starts
//! what it unblocks. A run ends once none of its tickets is open.

use slate_core::page_cards::Column;
use slate_core::sync::Locked;
use slate_core::ticket_runs::TicketRunPlan;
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

/// Starts one run request (the app's `AgentRuns::run`).
pub type StartRun<'a> = dyn Fn(RunRequest) -> Result<RunRecord, String> + 'a;

impl TicketRuns {
    /// Starts `run` on `space` (replacing an active run of the same plan):
    /// every ticket it can start now. The first failure is returned once
    /// nothing started; later ones go on for `advance` to retry.
    pub fn start(
        &self,
        space: &WindowSpace,
        run: TicketRunPlan,
        env: &AgentEnv,
        start: &StartRun,
    ) -> CommandResult<Vec<RunRecord>> {
        let mut active = self.active.locked();
        active.retain(|a| !(a.space == space.space && a.run.plan == run.plan));
        let mut one = Active {
            space: space.space.to_string(),
            run,
            started: Vec::new(),
        };
        let results = start_due(&mut one, space, env, start)?;
        active.push(one);
        let mut started = Vec::new();
        let mut failed = None;
        for r in results {
            match r {
                Ok(record) => started.push(record),
                Err(e) => failed = failed.or(Some(e)),
            }
        }
        match failed {
            Some(e) if started.is_empty() => Err(e),
            _ => Ok(started),
        }
    }

    /// After a change in `space`: each of its active runs starts what is
    /// due now (a Done ticket freed a slot or unblocked one); a run with no
    /// open ticket left ends. Each start's record, or why it failed.
    pub fn advance(
        &self,
        space: &WindowSpace,
        env: &AgentEnv,
        start: &StartRun,
    ) -> Vec<CommandResult<RunRecord>> {
        let mut active = self.active.locked();
        let mut out = Vec::new();
        active.retain_mut(|a| {
            if a.space != space.space {
                return true;
            }
            match start_due(a, space, env, start) {
                Ok(results) => out.extend(results),
                Err(e) => out.push(Err(e)),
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

/// Starts each ticket core says is due for `a`, as Build in a worktree;
/// each is noted as started, even one that failed (so it isn't retried
/// on every change: Build it from its row).
fn start_due(
    a: &mut Active,
    space: &WindowSpace,
    env: &AgentEnv,
    start: &StartRun,
) -> CommandResult<Vec<CommandResult<RunRecord>>> {
    let due = space.with(|s| s.tickets_to_start(&a.run, &a.started).map_err(message))?;
    Ok(due
        .into_iter()
        .map(|ticket| {
            a.started.push(ticket.clone());
            let request =
                space.prepare_run(&ticket, Some(a.run.agent), None, RunFor::Worktree, env)?;
            start(request)
        })
        .collect())
}
