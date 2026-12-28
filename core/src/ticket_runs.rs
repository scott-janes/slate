//! The **Ticket Run Plan**: how a plan's Run builds its tickets. Its best
//! defaults ([`Space::ticket_run_plan`]: a parallel run of the plan's open
//! tickets when two or more are ready, else one ticket, as Settings →
//! Agents allows) and, given the tickets now and the ones running, which
//! to start ([`Space::tickets_to_start`]). Pure: no processes; the app
//! starts what it says, each parallel ticket in its own worktree.

use serde::{Deserialize, Serialize};

use crate::agents::{AgentKind, AgentsSettings, RunModeDefault};
use crate::page_cards::Column;
use crate::pipeline::{PipelineError, StackTicket};
use crate::rollup::id_key;
use crate::spaces::Space;

/// How a Ticket Run Plan builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TicketRunMode {
    /// Every ready ticket at once (up to max), each in its own worktree,
    /// terminal and session; what one's Done unblocks starts next.
    Parallel,
    /// One ticket, in the main checkout with the plan's session (as Build
    /// always did).
    One,
}

/// Which session each ticket's run uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SessionChoice {
    /// A new session per ticket (kept by its uid).
    NewPerTicket,
    /// The plan's one session.
    Plan,
}

/// A plan's run: its mode, the tickets it builds (paths, in id order),
/// how many at once, the agent and the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketRunPlan {
    pub plan: String,
    pub mode: TicketRunMode,
    pub tickets: Vec<String>,
    pub max_at_once: u32,
    pub agent: AgentKind,
    pub session: SessionChoice,
}

/// To do, and every blocker of the plan Done (rollup's Next).
fn ready(t: &StackTicket, stack: &[StackTicket]) -> bool {
    t.column == Column::Todo
        && t.blocked_by.iter().all(|id| {
            stack
                .iter()
                .find(|b| &b.id == id)
                .is_none_or(|b| b.column == Column::Done)
        })
}

fn by_id(stack: &mut [StackTicket]) {
    stack.sort_by(|a, b| id_key(&a.id).cmp(&id_key(&b.id)));
}

impl TicketRunPlan {
    /// What Run says it will do: "Run 3 in parallel" (the tickets ready
    /// now; "Run 4 in parallel, 2 at once" past max at once), "Build
    /// TICK-021".
    pub fn label(&self, space: &Space) -> Result<String, PipelineError> {
        let stack = space.stack(&self.plan)?;
        Ok(match self.mode {
            TicketRunMode::Parallel => {
                let n = stack
                    .iter()
                    .filter(|t| self.tickets.contains(&t.path) && ready(t, &stack))
                    .count();
                let max = self.max_at_once as usize;
                if n > max {
                    format!("Run {n} in parallel, {max} at once")
                } else {
                    format!("Run {n} in parallel")
                }
            }
            TicketRunMode::One => {
                let id = self
                    .tickets
                    .first()
                    .and_then(|p| stack.iter().find(|t| &t.path == p))
                    .map_or("", |t| t.id.as_str());
                format!("Build {id}")
            }
        })
    }
}

impl Space {
    /// The plan at `plan`'s best Ticket Run Plan: two or more ready
    /// tickets (and the Run mode `auto`) → a parallel run of all its open
    /// tickets, new sessions, Settings' max at once; else its first ready
    /// ticket alone, in the plan's session.
    pub fn ticket_run_plan(
        &self,
        plan: &str,
        settings: &AgentsSettings,
    ) -> Result<TicketRunPlan, PipelineError> {
        let mut stack = self.stack(plan)?;
        by_id(&mut stack);
        let ready: Vec<&StackTicket> = stack.iter().filter(|t| ready(t, &stack)).collect();
        let parallel = settings.run_mode == RunModeDefault::Auto && ready.len() >= 2;
        let (mode, tickets, session) = if parallel {
            let open = stack
                .iter()
                .filter(|t| t.column != Column::Done)
                .map(|t| t.path.clone())
                .collect();
            (TicketRunMode::Parallel, open, SessionChoice::NewPerTicket)
        } else {
            let first = ready.first().map(|t| t.path.clone()).into_iter().collect();
            (TicketRunMode::One, first, SessionChoice::Plan)
        };
        Ok(TicketRunPlan {
            plan: plan.to_string(),
            mode,
            tickets,
            max_at_once: settings.max_at_once.max(1),
            agent: settings.default,
            session,
        })
    }

    /// The tickets of `run` to start now, in id order: ready (To do, its
    /// blockers Done: one in Awaiting you unblocks nothing), not `started`
    /// already, as many as `max_at_once` leaves room for beside the
    /// `started` ones not yet Done (each holds its slot until then).
    pub fn tickets_to_start(
        &self,
        run: &TicketRunPlan,
        started: &[String],
    ) -> Result<Vec<String>, PipelineError> {
        let mut stack = self.stack(&run.plan)?;
        by_id(&mut stack);
        let running = stack
            .iter()
            .filter(|t| started.contains(&t.path) && t.column != Column::Done)
            .count();
        let room = (run.max_at_once as usize).saturating_sub(running);
        Ok(stack
            .iter()
            .filter(|t| run.tickets.contains(&t.path) && !started.contains(&t.path))
            .filter(|t| ready(t, &stack))
            .take(room)
            .map(|t| t.path.clone())
            .collect())
    }
}
