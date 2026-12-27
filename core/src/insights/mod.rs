//! INSIGHTS: the numbers behind INSIGHTS mode's tiles and the weekly review
//! page, all computed here from frontmatter (Page cards, line Cards, Done
//! dates, grill rounds) and the Space's git History (who changed what,
//! when a Page went in progress and Done). The UI only draws them.
//!
//! "Cards" here are agent work: every Page card and every line Card that
//! isn't a personal todo (a grill round's line Card is its Page card). A
//! grill round has its own tile, so it isn't counted as a Card done, in
//! cycle time or per project; an open one can still be stale.
//!
//! The day a commit falls on is read in the time zone given (the app passes
//! the computer's, tests UTC); `today` is the injected clock's.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde::Serialize;

use crate::cards::CardError;
use crate::pages::{PageError, Written};
use crate::spaces::{Space, Spaces, SpacesError};

/// The ranges INSIGHTS offers, in days back from today (today included).
pub const RANGES: [u32; 4] = [7, 14, 30, 90];

/// A Card is stale after this many days without a change to its Page.
pub const DEFAULT_STALE_DAYS: u32 = 7;

/// The cycle-time trend's weeks, this one last.
const TREND_WEEKS: i64 = 6;

/// What to compute: the range, one Space (else every Space) and when a
/// Card counts as stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsightsQuery {
    /// One of [`RANGES`].
    pub days: u32,
    pub space: Option<String>,
    pub stale_days: u32,
}

/// One Card or Page behind a tile, to open from it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub space: String,
    pub path: String,
    /// A line Card's 1-based line; `None` for a Page.
    pub line: Option<usize>,
    pub title: String,
    /// The number this item adds, in words: `19d`, `6.0d`, `1 open`.
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DayCount {
    /// `YYYY-MM-DD`.
    pub date: String,
    pub count: usize,
}

/// Cards done per day.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Throughput {
    /// Every day of the range, oldest first.
    pub days: Vec<DayCount>,
    pub total: usize,
    /// Per day over the range, to one decimal.
    pub per_day: f64,
    /// The day with the most (the earliest of a tie); none when nothing was done.
    pub best: Option<DayCount>,
    /// The Cards, newest first.
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WeekCycle {
    /// `w52`: the ISO week.
    pub label: String,
    /// Its Monday, `YYYY-MM-DD`.
    pub start: String,
    pub median: Option<f64>,
    pub count: usize,
}

/// Cycle time: days from a Page card's first commit in progress to its
/// last commit into Done, for Page cards Done in the range.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cycle {
    pub count: usize,
    pub median: Option<f64>,
    pub p90: Option<f64>,
    /// The last six weeks' medians (by `done:`), this week last.
    pub weeks: Vec<WeekCycle>,
    /// The first of those weeks' median, to compare with.
    pub earlier: Option<f64>,
    /// The median against `earlier`, in percent (negative is faster).
    pub change_pct: Option<i64>,
    /// The Page cards, slowest first.
    pub items: Vec<Item>,
}

/// Grill rounds open now or answered in the range.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Grill {
    pub rounds: usize,
    /// Answered (Done) in the range.
    pub closed: usize,
    pub open_rounds: usize,
    pub questions: usize,
    /// Ticked questions (own answer or the suggestion accepted).
    pub answered: usize,
    /// Of those, the suggestion accepted.
    pub accepted: usize,
    /// Hours from a closed round's first commit to its answered commit, on average.
    pub avg_hours: Option<f64>,
    /// Open rounds first, then closed ones, newest first.
    pub items: Vec<Item>,
}

/// One reason Blocked cards give, and how many give it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BlockedGroup {
    /// Their `blocked_reason:`, or `no reason` for the cards without one.
    pub reason: String,
    pub count: usize,
    /// The cards without a reason (always the last group).
    pub none: bool,
}

/// The cards Blocked now, by why (`blocked_reason:`; see "Moving a card"
/// in `docs/space-format/cards.md`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Blocked {
    /// Most cards first, then by reason; `no reason` last.
    pub groups: Vec<BlockedGroup>,
    /// The cards, by Space and path; each one's detail is its reason.
    pub items: Vec<Item>,
}

/// Open Cards whose Page hasn't changed for `days` days or more.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stale {
    pub days: u32,
    /// Oldest first.
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectRow {
    pub project: String,
    /// Awaiting you and To do.
    pub open: usize,
    pub in_progress: usize,
    pub blocked: usize,
    /// Done in the range.
    pub done: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Projects {
    /// By project name; Cards without one last, as `no project`.
    pub rows: Vec<ProjectRow>,
    pub total: ProjectRow,
    /// The Cards counted.
    pub items: Vec<Item>,
}

/// Every INSIGHTS tile's numbers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Insights {
    /// The range's first and last day, `YYYY-MM-DD`.
    pub from: String,
    pub to: String,
    pub days: u32,
    /// The Spaces counted, in config order.
    pub spaces: Vec<String>,
    pub throughput: Throughput,
    pub cycle: Cycle,
    pub grill: Grill,
    pub blocked: Blocked,
    pub stale: Stale,
    pub projects: Projects,
}

/// The weekly review page: where it is, and whether this run wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WeeklyReview {
    pub path: String,
    /// False when it was there already (it is never written over).
    pub created: bool,
    /// The write, when this run made it (for the watcher).
    #[serde(skip)]
    pub written: Option<Written>,
}

#[derive(Debug, thiserror::Error)]
pub enum InsightsError {
    #[error("the range is 7, 14, 30 or 90 days, not {days}")]
    BadRange { days: u32 },
    #[error(transparent)]
    Spaces(#[from] SpacesError),
    #[error(transparent)]
    Card(#[from] CardError),
    #[error(transparent)]
    Page(#[from] PageError),
}

mod compute;
mod gather;
mod weekly;

use compute::compute;

impl Space {
    /// INSIGHTS for this Space alone.
    pub fn insights(
        &self,
        query: &InsightsQuery,
        today: Date,
        tz: &TimeZone,
    ) -> Result<Insights, InsightsError> {
        compute(&[self], query, today, tz)
    }
}

impl Spaces {
    /// INSIGHTS over every Space (in config order), or the one the query names.
    pub fn insights(
        &self,
        query: &InsightsQuery,
        today: Date,
        tz: &TimeZone,
    ) -> Result<Insights, InsightsError> {
        let spaces: Vec<&Space> = match &query.space {
            Some(name) => vec![self.get(Some(name))?],
            None => self.list().iter().filter(|s| s.path().is_dir()).collect(),
        };
        compute(&spaces, query, today, tz)
    }
}
