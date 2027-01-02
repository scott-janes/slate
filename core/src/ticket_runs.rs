//! The **Ticket Run Plan**: how a plan's Run builds its tickets. Its best
//! defaults ([`Space::ticket_run_plan`]: a parallel run of the plan's open
//! tickets when two or more are ready, else a continuous run of them in
//! blocker order, else one ticket, as Settings → Agents allows), which to
//! start given the ones started ([`Space::tickets_to_start`]) and when a
//! continuous run stops ([`Space::run_stopped`]: a ticket Blocked or
//! Awaiting you). Pure: no processes; the app starts what it says, each
//! parallel ticket in its own worktree, each continuous one in the main
//! checkout.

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
    /// The open tickets one after another in blocker order, in the main
    /// checkout: the next starts at the last one's Done; a ticket going to
    /// Blocked or Awaiting you stops the run.
    Continuous,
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

/// Blocker order: each ticket after what it waits on (depth), then by id.
fn by_blockers(stack: &mut [StackTicket]) {
    stack.sort_by(|a, b| (a.depth, id_key(&a.id)).cmp(&(b.depth, id_key(&b.id))));
}

/// Run with options…: the plan's best run (its defaults) and its open
/// tickets to pick from, in id order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunOptions {
    pub best: TicketRunPlan,
    pub tickets: Vec<RunChoice>,
}

/// An open ticket in Run with options…: ready now, waiting on the open
/// tickets in `waits_on` (it starts once they are Done), or in Blocked or
/// Awaiting you (not pickable).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunChoice {
    pub path: String,
    pub id: String,
    pub title: String,
    pub column: Column,
    pub ready: bool,
    pub waits_on: Vec<String>,
}

/// Where a continuous run stopped, at ticket `id`. Displays as its toast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunStop {
    pub id: String,
    pub why: StopWhy,
}

/// Why a continuous run stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopWhy {
    /// A ticket it started went to this column (Blocked or Awaiting you).
    Column(Column),
    /// A ticket it started is built and waits for the user's code review.
    CodeReview,
    /// Nothing it started is open and its next ticket waits on this one
    /// (outside the run, or one that failed to start).
    WaitsOn(String),
}

impl std::fmt::Display for RunStop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let column = match &self.why {
            StopWhy::WaitsOn(id) => return write!(f, "Run stopped: {} waits on {id}", self.id),
            StopWhy::CodeReview => {
                return write!(
                    f,
                    "Run stopped: {} is built and waits for your code review",
                    self.id
                );
            }
            StopWhy::Column(Column::Blocked) => "Blocked",
            StopWhy::Column(Column::AwaitingYou) => "Awaiting you",
            StopWhy::Column(Column::Doing) => "Doing",
            StopWhy::Column(Column::Todo) => "To do",
            StopWhy::Column(Column::Done) => "Done",
        };
        write!(f, "Run stopped: {} is {column}", self.id)
    }
}

/// `first` and every open ticket after it (waiting on it, or on one that
/// does), in blocker order.
fn downstream(first: &StackTicket, stack: &[StackTicket]) -> Vec<String> {
    let mut ids = vec![first.id.clone()];
    let mut chain = stack.to_vec();
    by_blockers(&mut chain);
    // Blocker order puts each ticket after what it waits on: one pass.
    for t in &chain {
        if t.column != Column::Done && t.blocked_by.iter().any(|b| ids.contains(b)) {
            ids.push(t.id.clone());
        }
    }
    chain
        .iter()
        .filter(|t| ids.contains(&t.id))
        .map(|t| t.path.clone())
        .collect()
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
            TicketRunMode::Continuous => format!("Run {} in order", self.tickets.len()),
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
    /// What a Build of the Page at `path` builds: a plan's first ready
    /// ticket (by id; None when none is), else the Page itself.
    pub fn built_from(&self, path: &str) -> Option<String> {
        let mut stack = match self.plan_of(path).as_deref() == Some(path) {
            true => self.stack(path).unwrap_or_default(),
            false => Vec::new(),
        };
        if stack.is_empty() {
            return Some(path.to_string());
        }
        by_id(&mut stack);
        let next = stack.iter().find(|t| ready(t, &stack))?;
        Some(next.path.clone())
    }

    /// The plan at `plan`'s best Ticket Run Plan: two or more ready
    /// tickets (and the Run mode `auto`) → a parallel run of all its open
    /// tickets, new sessions, Settings' max at once; one ready ticket with
    /// more after it → an in-order run of that chain, in Settings' in-order
    /// session; else its first ready ticket alone, in the plan's session.
    /// `agent`, when the run was asked for one: it wins over the build
    /// step's own choice ([`AgentsSettings::agent_for_step`], else the
    /// default agent).
    pub fn ticket_run_plan(
        &self,
        plan: &str,
        settings: &AgentsSettings,
        agent: Option<AgentKind>,
    ) -> Result<TicketRunPlan, PipelineError> {
        let mut stack = self.stack(plan)?;
        by_id(&mut stack);
        let ready: Vec<&StackTicket> = stack.iter().filter(|t| ready(t, &stack)).collect();
        let auto = settings.run_mode == RunModeDefault::Auto;
        let open = |stack: &[StackTicket]| -> Vec<String> {
            stack
                .iter()
                .filter(|t| t.column != Column::Done)
                .map(|t| t.path.clone())
                .collect()
        };
        let (mode, tickets, session, max) = if auto && ready.len() >= 2 {
            let max = settings.max_at_once.max(1);
            (
                TicketRunMode::Parallel,
                open(&stack),
                SessionChoice::NewPerTicket,
                max,
            )
        } else if let Some(chain) = ready
            .first()
            .map(|first| downstream(first, &stack))
            // Not beside a ticket in Doing: the main checkout is its.
            .filter(|c| auto && c.len() >= 2)
            .filter(|_| !stack.iter().any(|t| t.column == Column::Doing))
        {
            (
                TicketRunMode::Continuous,
                chain,
                settings.in_order_session,
                1,
            )
        } else {
            let first = ready.first().map(|t| t.path.clone()).into_iter().collect();
            (TicketRunMode::One, first, SessionChoice::Plan, 1)
        };
        Ok(TicketRunPlan {
            plan: plan.to_string(),
            mode,
            tickets,
            max_at_once: max,
            agent: agent.unwrap_or_else(|| settings.agent_for_step("build")),
            session,
        })
    }

    /// The tickets of `run` to start now, in id order (blocker order for a
    /// continuous run): ready (To do, its blockers Done: one in Awaiting
    /// you unblocks nothing), not `started` already, as many as
    /// `max_at_once` leaves room for beside the `started` ones not yet Done
    /// (each holds its slot until then). None once a continuous run has
    /// stopped (`run_stopped`).
    pub fn tickets_to_start(
        &self,
        run: &TicketRunPlan,
        started: &[String],
    ) -> Result<Vec<String>, PipelineError> {
        let mut stack = self.stack(&run.plan)?;
        match run.mode {
            TicketRunMode::Continuous => by_blockers(&mut stack),
            _ => by_id(&mut stack),
        }
        if self.stopped_in(run, started, &stack).is_some() {
            return Ok(Vec::new());
        }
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

    /// Where a continuous run of `run` stopped (none for other modes): the
    /// first ticket it `started` now in Blocked or Awaiting you; else, with
    /// nothing it started still open and nothing ready, its next ticket and
    /// the first open ticket that one waits on.
    pub fn run_stopped(
        &self,
        run: &TicketRunPlan,
        started: &[String],
    ) -> Result<Option<RunStop>, PipelineError> {
        let stack = self.stack(&run.plan)?;
        Ok(self.stopped_in(run, started, &stack))
    }

    fn stopped_in(
        &self,
        run: &TicketRunPlan,
        started: &[String],
        stack: &[StackTicket],
    ) -> Option<RunStop> {
        if run.mode != TicketRunMode::Continuous {
            return None;
        }
        let at = |p: &String| stack.iter().find(|t| &t.path == p);
        let hit = started.iter().filter_map(at).find_map(|t| {
            matches!(t.column, Column::Blocked | Column::AwaitingYou).then(|| RunStop {
                id: t.id.clone(),
                why: if self.awaits_code_review(&t.path) {
                    StopWhy::CodeReview
                } else {
                    StopWhy::Column(t.column)
                },
            })
        });
        if hit.is_some() {
            return hit;
        }
        let running = started
            .iter()
            .filter_map(at)
            .any(|t| t.column != Column::Done);
        let rest: Vec<&StackTicket> = run
            .tickets
            .iter()
            .filter(|p| !started.contains(p))
            .filter_map(at)
            .filter(|t| t.column != Column::Done)
            .collect();
        if running || rest.iter().any(|t| ready(t, stack)) {
            return None;
        }
        let next = rest.first()?;
        let waits = next.blocked_by.iter().find(|id| {
            stack
                .iter()
                .any(|b| &b.id == *id && b.column != Column::Done)
        });
        Some(RunStop {
            id: next.id.clone(),
            why: match waits {
                Some(id) => StopWhy::WaitsOn(id.clone()),
                // Its blockers are Done: it is Blocked or Awaiting you itself.
                None => StopWhy::Column(next.column),
            },
        })
    }

    /// Run with options… on `plan`: its best Ticket Run Plan and its open
    /// tickets to pick from.
    pub fn run_options(
        &self,
        plan: &str,
        settings: &AgentsSettings,
    ) -> Result<RunOptions, PipelineError> {
        let best = self.ticket_run_plan(plan, settings, None)?;
        let mut stack = self.stack(plan)?;
        by_id(&mut stack);
        let open = |id: &String| {
            stack
                .iter()
                .any(|b| &b.id == id && b.column != Column::Done)
        };
        let tickets = stack
            .iter()
            .filter(|t| t.column != Column::Done)
            .map(|t| RunChoice {
                path: t.path.clone(),
                id: t.id.clone(),
                title: t.title.clone(),
                column: t.column,
                ready: ready(t, &stack),
                waits_on: t.blocked_by.iter().filter(|id| open(id)).cloned().collect(),
            })
            .collect();
        Ok(RunOptions { best, tickets })
    }

    /// The run picked in Run with options…, checked: its tickets To do
    /// tickets of its plan, none in Doing, Blocked or Awaiting you; the plan's
    /// session only for a run in order. Put in order (blocker order and one
    /// at a time in order, else id order with 1–10 at once), or why not.
    pub fn checked_run(&self, mut run: TicketRunPlan) -> Result<TicketRunPlan, String> {
        if run.tickets.is_empty() {
            return Err("Pick at least one ticket".to_string());
        }
        if run.mode == TicketRunMode::Parallel && run.session == SessionChoice::Plan {
            return Err(
                "A parallel run gives each ticket a new session: the plan's session is for a run in order"
                    .to_string(),
            );
        }
        let mut stack = self.stack(&run.plan).map_err(|e| e.to_string())?;
        for path in &run.tickets {
            let t = stack
                .iter()
                .find(|t| &t.path == path)
                .ok_or_else(|| format!("{path} is not a ticket of this plan"))?;
            match t.column {
                Column::Done => return Err(format!("{} is Done already", t.id)),
                Column::Blocked => return Err(format!("{} is Blocked: unblock it first", t.id)),
                Column::AwaitingYou if self.awaits_code_review(&t.path) => {
                    return Err(format!("{} waits for your code review", t.id));
                }
                Column::AwaitingYou => {
                    return Err(format!("{} is Awaiting you: answer it first", t.id));
                }
                // A run starts tickets To do; one building is its own run.
                Column::Doing => return Err(format!("{} is building already", t.id)),
                Column::Todo => {}
            }
        }
        match run.mode {
            TicketRunMode::Continuous | TicketRunMode::One => {
                by_blockers(&mut stack);
                run.max_at_once = 1;
            }
            TicketRunMode::Parallel => {
                by_id(&mut stack);
                run.max_at_once = run.max_at_once.clamp(1, 10);
            }
        }
        run.tickets = stack
            .iter()
            .filter(|t| run.tickets.contains(&t.path))
            .map(|t| t.path.clone())
            .collect();
        Ok(run)
    }
}
