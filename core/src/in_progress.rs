//! The in-progress guard: a ticket is **in progress** while it is Doing or
//! its agent is working or waiting (`crate::activity`). While a plan has one,
//! nothing else of it starts in the same checkout: each other open ticket
//! either **waits for** it (it depends on it, directly or through other open
//! tickets) or is free of it but finds the checkout **busy**. The Board, the
//! plan card's ticket rows, `R` and the Run button ask it before offering
//! Build; a ticket stuck in Doing with no activity offers Build anyway.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::activity::{Activity, ActivityState};
use crate::page_cards::{Column, PageCard};
use crate::rollup::id_key;
use crate::spaces::Space;

/// What a ticket (or a plan) may do while one of its plan's tickets is in
/// progress. Serialized as `{kind, activity?, id?, computer?, reason}` (`kind`:
/// `in-progress`, `waits-for`, `busy`; `reason`: [`Guard::reason`]), and
/// `computer` where the ticket in progress is built on another one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Guard {
    /// It is in progress (`id`: its own id): its agent's activity, or none
    /// (Doing, nothing heard: Build anyway is offered). `on`: the other
    /// computer that builds it (`crate::claim`).
    InProgress {
        id: String,
        activity: Option<ActivityState>,
        on: Option<String>,
    },
    /// It depends on ticket `id`, which is in progress.
    WaitsFor { id: String },
    /// Free of ticket `id`, but `id` is building in this checkout, or `on`
    /// another computer.
    Busy { id: String, on: Option<String> },
}

impl Guard {
    /// Why it can't build now, in words (none for the one in progress: it
    /// shows its activity).
    pub fn reason(&self) -> Option<String> {
        match self {
            Guard::InProgress { .. } => None,
            Guard::WaitsFor { id } => Some(format!("waits for {id} (building)")),
            Guard::Busy { id, on: None } => Some(format!("{id} is building in this checkout")),
            Guard::Busy { id, on: Some(on) } => Some(format!("{id} is being built on {on}")),
        }
    }

    /// Why a run is refused: the reason, or (in progress) that Build
    /// anyway runs it again.
    pub fn refusal(&self) -> String {
        match self {
            Guard::InProgress {
                id, on: Some(on), ..
            } => {
                format!("{id} is already being built on {on}: Build anyway builds it here instead")
            }
            Guard::InProgress { id, .. } => {
                format!("{id} is in progress: Build anyway runs it again")
            }
            _ => self.reason().unwrap_or_default(),
        }
    }
}

impl Serialize for Guard {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Out<'a> {
            kind: &'static str,
            #[serde(skip_serializing_if = "Option::is_none")]
            activity: Option<ActivityState>,
            #[serde(skip_serializing_if = "Option::is_none")]
            id: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            computer: Option<&'a str>,
            reason: Option<String>,
        }
        let (kind, activity, id, on) = match self {
            Guard::InProgress { id, activity, on } => ("in-progress", *activity, id, on.as_deref()),
            Guard::WaitsFor { id } => ("waits-for", None, id, None),
            Guard::Busy { id, on } => ("busy", None, id, on.as_deref()),
        };
        Out {
            kind,
            activity,
            id: Some(id),
            computer: on,
            reason: self.reason(),
        }
        .serialize(serializer)
    }
}

/// Whether a ticket is in progress: Doing, or its agent working or waiting.
pub fn in_progress(column: Column, activity: Option<ActivityState>) -> bool {
    column == Column::Doing || activity.is_some()
}

/// One ticket of a plan, as [`guards`] reads it.
#[derive(Debug, Clone)]
pub struct GuardTicket<'a> {
    pub path: &'a str,
    pub id: &'a str,
    pub column: Column,
    pub blocked_by: &'a [String],
    /// Its agent's activity, if any.
    pub activity: Option<ActivityState>,
    /// The other computer that builds it, if one does.
    pub on: Option<&'a str>,
}

/// Each guarded ticket of one plan's `tickets`, by path: empty while none is
/// in progress; done tickets are never guarded; every other open ticket
/// (Blocked and Awaiting you too) waits for one in progress or is busy. A ticket depending on more
/// than one in progress waits for the first by id; a free one names the first
/// in progress.
pub fn guards(tickets: &[GuardTicket]) -> BTreeMap<String, Guard> {
    let building = building(tickets);
    let Some(first) = building.first() else {
        return BTreeMap::new();
    };
    let by_id: HashMap<&str, &GuardTicket> = tickets.iter().map(|t| (t.id, t)).collect();
    let open = |id: &str| by_id.get(id).is_some_and(|t| t.column != Column::Done);
    // The in-progress ticket `t` reaches through open blockers, first by id.
    let waits_for = |t: &GuardTicket| -> Option<String> {
        let mut seen = std::collections::HashSet::new();
        let mut stack: Vec<&str> = t.blocked_by.iter().map(String::as_str).collect();
        let mut reached: Vec<&str> = Vec::new();
        while let Some(id) = stack.pop() {
            if !open(id) || !seen.insert(id) {
                continue;
            }
            let blocker = by_id[id];
            if building.iter().any(|b| b.id == id) {
                reached.push(id);
            }
            stack.extend(blocker.blocked_by.iter().map(String::as_str));
        }
        reached
            .into_iter()
            .min_by(|a, b| id_key(a).cmp(&id_key(b)))
            .map(str::to_string)
    };
    tickets
        .iter()
        .filter(|t| t.column != Column::Done)
        .map(|t| {
            let guard = if building.iter().any(|b| b.path == t.path) {
                Guard::InProgress {
                    id: t.id.to_string(),
                    activity: t.activity,
                    on: t.on.map(str::to_string),
                }
            } else if let Some(id) = waits_for(t) {
                Guard::WaitsFor { id }
            } else {
                Guard::Busy {
                    id: first.id.to_string(),
                    on: first.on.map(str::to_string),
                }
            };
            (t.path.to_string(), guard)
        })
        .collect()
}

/// `tickets` with an agent working on the plan itself (`on_plan`: a build
/// started from the plan card, its session on `plan.md`): while no ticket is
/// in progress, the one a build picks (the first open To do ticket, by id,
/// whose blockers are all done) is.
pub fn with_plan_activity<'a>(
    mut tickets: Vec<GuardTicket<'a>>,
    on_plan: Option<ActivityState>,
) -> Vec<GuardTicket<'a>> {
    let Some(state) = on_plan else { return tickets };
    if !building(&tickets).is_empty() {
        return tickets;
    }
    let done: std::collections::HashSet<&str> = tickets
        .iter()
        .filter(|t| t.column == Column::Done)
        .map(|t| t.id)
        .collect();
    let ids: HashMap<&str, ()> = tickets.iter().map(|t| (t.id, ())).collect();
    let next = tickets
        .iter()
        .enumerate()
        .filter(|(_, t)| t.column == Column::Todo)
        .filter(|(_, t)| {
            t.blocked_by
                .iter()
                .all(|b| done.contains(b.as_str()) || !ids.contains_key(b.as_str()))
        })
        .min_by(|(_, a), (_, b)| id_key(a.id).cmp(&id_key(b.id)))
        .map(|(i, _)| i);
    if let Some(i) = next {
        tickets[i].activity = Some(state);
    }
    tickets
}

/// The tickets in progress, first by id.
fn building<'t, 'a>(tickets: &'t [GuardTicket<'a>]) -> Vec<&'t GuardTicket<'a>> {
    let mut building: Vec<&GuardTicket> = tickets
        .iter()
        .filter(|t| t.column != Column::Done && in_progress(t.column, t.activity))
        .collect();
    building.sort_by(|a, b| id_key(a.id).cmp(&id_key(b.id)));
    building
}

/// A plan's guard: busy with its first ticket in progress, if any.
fn plan_guard(tickets: &[GuardTicket]) -> Option<Guard> {
    building(tickets).first().map(|t| Guard::Busy {
        id: t.id.to_string(),
        on: t.on.map(str::to_string),
    })
}

/// The activity on `path` in `space`: working wins over waiting.
fn activity_on(activity: &[Activity], space: &str, path: &str) -> Option<ActivityState> {
    let on = activity
        .iter()
        .filter(|a| a.space == space && a.page == path);
    on.map(|a| a.state)
        .min_by_key(|s| matches!(s, ActivityState::Waiting))
}

impl Space {
    /// The guards of the tickets of the plan holding `path` ([`guards`]),
    /// with `activity` (any Space's; only this one's counts).
    pub fn plan_guards(
        &self,
        path: &str,
        activity: &[Activity],
    ) -> Result<BTreeMap<String, Guard>, crate::pipeline::PipelineError> {
        let stack = self.stack(path)?;
        let plan = self.plan_of(path);
        Ok(guards(&self.guard_tickets(
            &stack,
            plan.as_deref(),
            activity,
        )))
    }

    fn guard_tickets<'a>(
        &self,
        stack: &'a [crate::pipeline::StackTicket],
        plan: Option<&str>,
        activity: &[Activity],
    ) -> Vec<GuardTicket<'a>> {
        let tickets = stack
            .iter()
            .map(|t| GuardTicket {
                path: &t.path,
                id: &t.id,
                column: t.column,
                blocked_by: &t.blocked_by,
                activity: activity_on(activity, self.name(), &t.path),
                on: t.building.as_deref().filter(|on| *on != self.computer()),
            })
            .collect();
        let on_plan = plan.and_then(|p| activity_on(activity, self.name(), p));
        with_plan_activity(tickets, on_plan)
    }

    /// The guard on the Page at `path`: a ticket's own; for a plan, busy
    /// while one of its tickets is in progress; none outside a plan.
    pub fn guard_of(&self, path: &str, activity: &[Activity]) -> Option<Guard> {
        let stack = self.stack(path).unwrap_or_default();
        let plan = self.plan_of(path);
        let tickets = self.guard_tickets(&stack, plan.as_deref(), activity);
        if let Some(own) = guards(&tickets).remove(path) {
            return Some(own);
        }
        (plan.as_deref() == Some(path))
            .then(|| plan_guard(&tickets))
            .flatten()
            .or_else(|| {
                let page = self.read(path).ok()?;
                self.elsewhere(&PageCard::read(self.name(), path, page.text())?)
            })
    }

    /// The guard of a card no ticket of a plan holds (a plan with no
    /// tickets, a ticket in no plan) while another computer builds it.
    pub(crate) fn elsewhere(&self, card: &PageCard) -> Option<Guard> {
        let on = self.other_computer(card.building.as_deref()?)?;
        Some(Guard::InProgress {
            id: card.ticket_id.as_ref().unwrap_or(&card.title).clone(),
            activity: None,
            on: Some(on),
        })
    }

    /// Guards linked `cards` (the Board's): a guarded ticket's card, and a
    /// plan card while one of its tickets is in progress, lose their step and
    /// carry the guard; a plan card's ticket rows carry theirs.
    pub fn guard_cards(&self, cards: &mut [PageCard], activity: &[Activity]) {
        let mut plans: BTreeMap<String, Vec<GuardTicket>> = BTreeMap::new();
        type Ticket = (
            String,
            String,
            Column,
            Vec<String>,
            String,
            Option<Box<str>>,
        );
        let tickets: Vec<Ticket> = cards
            .iter()
            .filter(|c| c.kind.as_deref() == Some("ticket"))
            .filter_map(|c| {
                Some((
                    c.plan.clone()?,
                    c.path.clone(),
                    c.column,
                    c.blocked_by.to_vec(),
                    c.ticket_id.clone().unwrap_or_else(|| c.title.clone()),
                    c.builder()
                        .filter(|on| *on != self.computer())
                        .map(Box::from),
                ))
            })
            .collect();
        for (plan, path, column, blocked_by, id, on) in &tickets {
            plans.entry(plan.clone()).or_default().push(GuardTicket {
                path,
                id,
                column: *column,
                blocked_by,
                activity: activity_on(activity, self.name(), path),
                on: on.as_deref(),
            });
        }
        // Each plan with a ticket in progress: its tickets' guards and its own.
        let found: BTreeMap<String, (BTreeMap<String, Guard>, Option<Guard>)> = plans
            .into_iter()
            .map(|(plan, tickets)| {
                let on_plan = activity_on(activity, self.name(), &plan);
                let tickets = with_plan_activity(tickets, on_plan);
                (plan, (guards(&tickets), plan_guard(&tickets)))
            })
            .filter(|(_, (g, _))| !g.is_empty())
            .collect();
        for card in cards.iter_mut() {
            let guard = match card.kind.as_deref() {
                Some("ticket") => card
                    .plan
                    .as_ref()
                    .and_then(|p| found.get(p))
                    .and_then(|(g, _)| g.get(&card.path))
                    .cloned(),
                Some("plan") => found.get(&card.path).and_then(|(_, p)| p.clone()),
                _ => None,
            }
            .or_else(|| self.elsewhere(card));
            if let (Some("plan"), Some((g, _)), Some(rollup)) = (
                card.kind.as_deref(),
                found.get(&card.path),
                card.tickets.as_mut(),
            ) {
                for t in &mut rollup.tickets {
                    t.guard = g.get(&t.path).cloned();
                }
            }
            if let Some(guard) = guard {
                card.run = None;
                card.guard = Some(Box::new(guard));
            }
        }
    }
}
