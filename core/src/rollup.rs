//! A plan card's tickets ("The Board rule" in `docs/space-format/cards.md`):
//! counted, each with the blockers it still waits on, and listed open work
//! first in groups (Doing, Awaiting you, Next, Blocked, Done), so the app's
//! expanded plan card and MCP's `page_cards` read the same order.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::page_cards::{Column, PageCard};
use crate::waves::{Wave, WaveIssue, WaveTicket, waves};

/// A plan card's tickets: how many are open (not in Done) of all of them,
/// and each, grouped ([`TicketGroup`] order, then priority, then id).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Rollup {
    pub open: usize,
    pub total: usize,
    pub tickets: Vec<RolledTicket>,
}

/// One ticket listed on its plan's card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RolledTicket {
    pub path: String,
    pub id: String,
    pub title: String,
    /// Its stage (frontmatter `stage:`, else its old `state:`'s).
    pub stage: Option<String>,
    pub column: Column,
    /// Where the plan card lists it.
    pub group: TicketGroup,
    /// Frontmatter `priority:` (1 to 3).
    pub priority: Option<u8>,
    /// The ids in its `blocked_by` that are tickets of the plan not yet in
    /// Done: what it still waits on.
    pub blocked_by: Vec<String>,
    /// Its wave (1 first) while open ([`crate::waves`]).
    pub wave: Option<u32>,
    /// Why an open ticket has no wave.
    pub wave_issue: Option<WaveIssue>,
    /// Its in-progress guard, while one of the plan's tickets is in
    /// progress (`crate::in_progress`).
    pub guard: Option<crate::in_progress::Guard>,
}

/// A plan card's ticket groups, in the order they are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TicketGroup {
    /// In Doing.
    Doing,
    AwaitingYou,
    /// In To do, waiting on no open ticket.
    Next,
    /// In Blocked, or in To do waiting on a ticket not yet Done.
    Blocked,
    Done,
}

/// Each plan's rollup, by its `plan.md`, from linked `cards` (each ticket's
/// [`PageCard::plan`] set).
pub(crate) fn roll_up(cards: &[PageCard]) -> HashMap<String, Rollup> {
    let tickets: Vec<(&String, &PageCard)> = cards
        .iter()
        .filter(|c| c.kind.as_deref() == Some("ticket"))
        .filter_map(|c| Some((c.plan.as_ref()?, c)))
        .collect();
    let open: HashSet<(&str, &str)> = tickets
        .iter()
        .filter(|(_, c)| !c.done())
        .filter_map(|(plan, c)| Some((plan.as_str(), c.ticket_id.as_deref()?)))
        .collect();
    let mut rollups: HashMap<String, Rollup> = HashMap::new();
    // Each plan's ticket cards, for its waves.
    let mut plan_cards: HashMap<String, Vec<&PageCard>> = HashMap::new();
    for (plan, card) in tickets {
        let r = rollups.entry(plan.clone()).or_default();
        r.total += 1;
        if !card.done() {
            r.open += 1;
        }
        let blocked_by: Vec<String> = card
            .blocked_by
            .iter()
            .filter(|id| open.contains(&(plan.as_str(), id.as_str())))
            .cloned()
            .collect();
        let group = match card.column {
            Column::Doing => TicketGroup::Doing,
            Column::AwaitingYou => TicketGroup::AwaitingYou,
            Column::Todo if blocked_by.is_empty() => TicketGroup::Next,
            Column::Todo | Column::Blocked => TicketGroup::Blocked,
            Column::Done => TicketGroup::Done,
        };
        r.tickets.push(RolledTicket {
            path: card.path.clone(),
            id: card.ticket_id.clone().unwrap_or_else(|| card.title.clone()),
            title: card.title.clone(),
            stage: card.stage.clone(),
            column: card.column,
            group,
            priority: card.priority,
            blocked_by,
            wave: None,
            wave_issue: None,
            guard: None,
        });
        plan_cards.entry(plan.clone()).or_default().push(card);
    }
    for (plan, r) in rollups.iter_mut() {
        let cards = plan_cards.get(plan).map(Vec::as_slice).unwrap_or_default();
        let found = waves(
            &cards
                .iter()
                .map(|c| WaveTicket {
                    // The id its row is listed by (its title without an `id:`).
                    id: c.ticket_id.as_deref().unwrap_or(&c.title),
                    done: c.done(),
                    blocked_by: &c.blocked_by,
                })
                .collect::<Vec<_>>(),
        );
        for t in &mut r.tickets {
            (t.wave, t.wave_issue) = Wave::split(found.get(&t.id));
        }
        r.tickets.sort_by(listed_order);
    }
    rollups
}

/// Group, then priority (none last), then id (`TICK-9` before `TICK-10`).
fn listed_order(a: &RolledTicket, b: &RolledTicket) -> Ordering {
    let priority = |t: &RolledTicket| t.priority.unwrap_or(u8::MAX);
    a.group
        .cmp(&b.group)
        .then(priority(a).cmp(&priority(b)))
        .then_with(|| id_key(&a.id).cmp(&id_key(&b.id)))
}

/// An id as its text before the number, then the number.
pub(crate) fn id_key(id: &str) -> (&str, u64, &str) {
    let digits = id.trim_end_matches(|c: char| !c.is_ascii_digit());
    let start = digits
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |i| i + 1);
    let number = digits[start..].parse().unwrap_or(u64::MAX);
    (&id[..start], number, id)
}
