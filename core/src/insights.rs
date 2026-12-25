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

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::process::Command;

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp};
use serde::Serialize;

use crate::cards::{CardError, CardFilter};
use crate::grill::{self, QuestionState};
use crate::history::By;
use crate::page_cards::{Column, PageCard};
use crate::pages::{Author, PageError, Written};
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EditGroup {
    pub label: String,
    pub claude: usize,
    pub you: usize,
}

/// Lines changed (added plus removed) in commits in the range, by who
/// made them (`slate (claude):` against `slate:`; outside commits are
/// left out).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Edits {
    pub claude: usize,
    pub you: usize,
    /// all Pages, plans (plans, specs, grill rounds), tickets, notes (the rest).
    pub groups: Vec<EditGroup>,
    /// The Pages, most changed first.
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
    pub edits: Edits,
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

/// A Card as INSIGHTS counts it: a Page card or a line Card.
#[derive(Debug, Clone)]
struct Work {
    space: String,
    path: String,
    line: Option<usize>,
    title: String,
    project: Option<String>,
    column: Column,
    done_date: Option<Date>,
    grill: bool,
}

impl Work {
    fn item(&self, detail: String) -> Item {
        Item {
            space: self.space.clone(),
            path: self.path.clone(),
            line: self.line,
            title: self.title.clone(),
            detail,
        }
    }

    fn done_in(&self, from: Date, to: Date) -> bool {
        self.column == Column::Done && self.done_date.is_some_and(|d| d >= from && d <= to)
    }
}

/// One commit in a Space's log.
#[derive(Debug, Clone)]
struct LogCommit {
    time: i64,
    by: By,
    /// Pages changed, with lines added plus removed.
    files: Vec<(String, usize)>,
    /// Pages it created.
    created: Vec<String>,
}

/// One Space's Cards and log, read once.
struct Gathered<'a> {
    space: &'a Space,
    cards: Vec<PageCard>,
    work: Vec<Work>,
    log: Vec<LogCommit>,
}

fn days(n: i64) -> Span {
    Span::new().days(n)
}

fn monday_of(day: Date) -> Date {
    day.saturating_sub(days(i64::from(day.weekday().to_monday_zero_offset())))
}

fn date_of(time: i64, tz: &TimeZone) -> Option<Date> {
    Some(tz.to_datetime(Timestamp::from_second(time).ok()?).date())
}

/// To one decimal.
fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

fn median(sorted: &[f64]) -> Option<f64> {
    let n = sorted.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(sorted[n / 2]),
        _ => Some((sorted[n / 2 - 1] + sorted[n / 2]) / 2.0),
    }
}

/// Nearest rank.
fn p90(sorted: &[f64]) -> Option<f64> {
    let n = sorted.len();
    (n > 0).then(|| sorted[((n as f64 * 0.9).ceil() as usize).max(1) - 1])
}

fn day_label(day: Date) -> String {
    day.strftime("%b %-d").to_string()
}

fn weekday_label(day: Date) -> String {
    day.strftime("%a %b %-d").to_string()
}

/// `git` in `dir`, without optional locks or fsmonitor; its output, or
/// `None` when it fails.
fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(["-c", "core.fsmonitor=false", "-c", "core.quotepath=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn is_page(path: &str) -> bool {
    path.to_lowercase().ends_with(".md")
}

/// The Space's commits since `since` (a day early, for time zones), newest
/// first, with the Pages each changed and created.
fn space_log(space: &Space, since: Date) -> Vec<LogCommit> {
    if !space.is_repo() {
        return Vec::new();
    }
    let since = format!("--since={}", since.saturating_sub(days(2)));
    let Some(out) = git(
        space.path(),
        &[
            "log",
            &since,
            "--no-renames",
            "--relative",
            "--numstat",
            "--summary",
            "--format=%x1e%ct%x1f%s",
            "--",
            ".",
        ],
    ) else {
        return Vec::new();
    };
    out.split('\x1e')
        .filter_map(|record| {
            let mut lines = record.lines();
            let (time, subject) = lines.next()?.split_once('\x1f')?;
            let mut commit = LogCommit {
                time: time.parse().ok()?,
                by: By::of_subject(subject),
                files: Vec::new(),
                created: Vec::new(),
            };
            for line in lines {
                let parts: Vec<&str> = line.splitn(3, '\t').collect();
                if let [added, removed, path] = parts[..] {
                    if is_page(path) {
                        let n = added.parse().unwrap_or(0) + removed.parse().unwrap_or(0);
                        commit.files.push((path.to_string(), n));
                    }
                } else if let Some(rest) = line.trim_start().strip_prefix("create mode ")
                    && let Some((_, path)) = rest.split_once(' ')
                    && is_page(path)
                {
                    commit.created.push(path.to_string());
                }
            }
            Some(commit)
        })
        .collect()
}

/// The commits that changed the Page at `path` (following renames), newest
/// first: each one's time and the columns its added `status:`/`state:`
/// lines mean.
fn transitions(space: &Space, path: &str) -> Vec<(i64, Vec<Column>)> {
    let Some(out) = git(
        space.path(),
        &[
            "log",
            "--follow",
            "--no-color",
            "--unified=0",
            "-p",
            "--format=%x1e%ct",
            "--",
            path,
        ],
    ) else {
        return Vec::new();
    };
    out.split('\x1e')
        .filter_map(|record| {
            let mut lines = record.lines();
            let time = lines.next()?.trim().parse().ok()?;
            let columns = lines
                .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
                .filter_map(|l| {
                    let (key, value) = l[1..].split_once(':')?;
                    matches!(key.trim(), "status" | "state")
                        .then(|| Column::of_word(value.trim()))
                        .flatten()
                })
                .collect();
            Some((time, columns))
        })
        .collect()
}

/// Days from the first commit in progress to the last into Done.
fn cycle_days(space: &Space, path: &str) -> Option<f64> {
    let history = transitions(space, path);
    let start = history
        .iter()
        .filter(|(_, c)| c.contains(&Column::InProgress))
        .map(|(t, _)| *t)
        .min()?;
    let end = history
        .iter()
        .filter(|(_, c)| c.contains(&Column::Done))
        .map(|(t, _)| *t)
        .max()?;
    (end > start).then(|| (end - start) as f64 / 86_400.0)
}

/// Hours from the Page's first commit to its last into Done.
fn hours_to_answer(space: &Space, path: &str) -> Option<f64> {
    let history = transitions(space, path);
    let created = history.last()?.0;
    let answered = history
        .iter()
        .filter(|(_, c)| c.contains(&Column::Done))
        .map(|(t, _)| *t)
        .max()?;
    (answered >= created).then(|| (answered - created) as f64 / 3_600.0)
}

fn line_column(done: bool, status: &str) -> Column {
    match status {
        _ if done => Column::Done,
        "in-progress" => Column::InProgress,
        "blocked" => Column::Blocked,
        "awaiting-you" => Column::AwaitingYou,
        _ => Column::Todo,
    }
}

impl Space {
    fn gather(&self, since: Date, today: Date) -> Result<Gathered<'_>, InsightsError> {
        let cards = self.linked_page_cards()?;
        let mut work: Vec<Work> = cards
            .iter()
            .map(|c| Work {
                space: c.space.clone(),
                path: c.path.clone(),
                line: None,
                title: c.title.clone(),
                project: c.project.clone(),
                column: c.column,
                done_date: c.done_date,
                grill: c.kind.as_deref() == Some("grill"),
            })
            .collect();
        let filter = CardFilter {
            personal: Some(false),
            ..CardFilter::default()
        };
        // The Board rule: a line Card on a Page that is a Page card counts
        // as that Page card, once.
        let mut lines: Vec<_> = self
            .cards(&filter, today)?
            .into_iter()
            .filter(|c| c.round.is_none() && !cards.iter().any(|p| p.path == c.path))
            .collect();
        lines.sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));
        work.extend(lines.into_iter().map(|c| Work {
            column: line_column(c.done, &c.status),
            space: c.space,
            path: c.path,
            line: Some(c.line),
            title: c.title,
            project: c.project,
            done_date: c.done_date,
            grill: false,
        }));
        Ok(Gathered {
            space: self,
            cards,
            work,
            log: space_log(self, since),
        })
    }

    /// INSIGHTS for this Space alone.
    pub fn insights(
        &self,
        query: &InsightsQuery,
        today: Date,
        tz: &TimeZone,
    ) -> Result<Insights, InsightsError> {
        compute(&[self], query, today, tz)
    }

    /// Where this week's review page goes (`reviews/weekly/<YYYY>-W<NN>.md`,
    /// the ISO week holding `today`) and what slate writes there: the
    /// week's Cards done, grill rounds answered, Pages created and Claude's
    /// and your changes.
    pub fn weekly_review_page(
        &self,
        today: Date,
        tz: &TimeZone,
    ) -> Result<(String, String), InsightsError> {
        let monday = monday_of(today);
        let sunday = monday.saturating_add(days(6));
        let week = today.iso_week_date();
        let name = format!("{:04}-W{:02}", week.year(), week.week());
        let path = format!("reviews/weekly/{name}.md");
        let g = self.gather(monday, today)?;
        let link = |path: &str, title: Option<&str>| {
            let target = path.strip_suffix(".md").unwrap_or(path);
            match title {
                Some(t) => format!("[[{target}|{t}]]"),
                None => format!("[[{target}]]"),
            }
        };
        let list = |rows: Vec<String>| {
            if rows.is_empty() {
                "- None.\n".to_string()
            } else {
                rows.iter().map(|r| format!("- {r}\n")).collect()
            }
        };

        let mut done: Vec<&Work> = g
            .work
            .iter()
            .filter(|w| !w.grill && w.done_in(monday, sunday))
            .collect();
        done.sort_by_key(|w| std::cmp::Reverse(w.done_date));
        let done_rows: Vec<String> = done
            .iter()
            .map(|w| {
                let day = w.done_date.map(weekday_label).unwrap_or_default();
                format!("{} · {day}", link(&w.path, Some(&w.title)))
            })
            .collect();

        let mut rounds: Vec<&PageCard> = g
            .cards
            .iter()
            .filter(|c| {
                c.kind.as_deref() == Some("grill")
                    && c.done()
                    && c.done_date.is_some_and(|d| d >= monday && d <= sunday)
            })
            .collect();
        rounds.sort_by_key(|c| std::cmp::Reverse(c.done_date));
        let round_rows: Vec<String> = rounds
            .iter()
            .map(|c| {
                let (questions, accepted) = self.round_counts(&c.path);
                let s = if questions == 1 { "" } else { "s" };
                let a = if accepted == 1 { "" } else { "s" };
                format!(
                    "{} · {questions} question{s}, {accepted} suggestion{a} accepted",
                    link(&c.path, Some(&c.title))
                )
            })
            .collect();

        let in_week =
            |c: &&LogCommit| date_of(c.time, tz).is_some_and(|d| d >= monday && d <= sunday);
        let mut created: Vec<String> = g
            .log
            .iter()
            .filter(in_week)
            .flat_map(|c| c.created.iter().cloned())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        created.sort();
        let created_rows: Vec<String> = created.iter().map(|p| link(p, None)).collect();

        let tally = |by: By| {
            let commits: Vec<&LogCommit> = g
                .log
                .iter()
                .filter(in_week)
                .filter(|c| c.by == by)
                .collect();
            let lines: usize = commits.iter().flat_map(|c| &c.files).map(|(_, n)| n).sum();
            let n = commits.len();
            let ls = if lines == 1 { "" } else { "s" };
            let cs = if n == 1 { "" } else { "s" };
            format!("{lines} line{ls} in {n} commit{cs}")
        };

        let range = format!(
            "{} – {}, {}",
            weekday_label(monday),
            weekday_label(sunday),
            sunday.year()
        );
        let text = format!(
            "---\ntype: review\nreview: weekly\nweek: {name}\ncreated: {today}\n---\n\
             # Weekly review: {name}\n\n\
             {range} in `{space}`. slate wrote this from Done dates, grill rounds and History; \
             edit it as you like. `/sw:retro` reads it.\n\n\
             ## Done ({nd})\n\n{done}\n\
             ## Grill rounds answered ({nr})\n\n{rounds}\n\
             ## Pages created ({nc})\n\n{created}\n\
             ## Claude vs you\n\n- Claude: {claude}\n- You: {you}\n\n\
             ## Notes\n\n- \n",
            space = self.name(),
            nd = done_rows.len(),
            done = list(done_rows),
            nr = round_rows.len(),
            rounds = list(round_rows),
            nc = created_rows.len(),
            created = list(created_rows),
            claude = tally(By::Claude),
            you = tally(By::You),
        );
        Ok((path, text))
    }

    /// Writes this week's review page ([`Space::weekly_review_page`]) unless
    /// it is there already: it is never written over, so what you added
    /// stays. Either way, says where it is.
    pub fn write_weekly_review(
        &self,
        today: Date,
        tz: &TimeZone,
    ) -> Result<WeeklyReview, InsightsError> {
        let (path, text) = self.weekly_review_page(today, tz)?;
        if self.path().join(&path).exists() {
            return Ok(WeeklyReview {
                path,
                created: false,
                written: None,
            });
        }
        match self.create_page(&path, &text, Author::User) {
            Ok(written) => Ok(WeeklyReview {
                path,
                created: true,
                written: Some(written),
            }),
            Err(PageError::PageExists { .. }) => Ok(WeeklyReview {
                path,
                created: false,
                written: None,
            }),
            Err(e) => Err(e.into()),
        }
    }

    /// A grill round's questions and accepted suggestions.
    fn round_counts(&self, path: &str) -> (usize, usize) {
        let text = std::fs::read_to_string(self.path().join(path)).unwrap_or_default();
        grill::parse_round(&text).map_or((0, 0), |r| {
            let accepted = r
                .questions
                .iter()
                .filter(|q| q.state == QuestionState::Accepted)
                .count();
            (r.questions.len(), accepted)
        })
    }

    /// When the Page at `path` last changed: now if it has uncommitted
    /// changes, else its last commit, else (outside git) its file's time.
    fn last_change(
        &self,
        path: &str,
        uncommitted: &HashSet<String>,
        recent: &HashMap<String, i64>,
        today: Date,
        tz: &TimeZone,
    ) -> Option<Date> {
        if uncommitted.contains(path) {
            return Some(today);
        }
        if let Some(t) = recent.get(path) {
            return date_of(*t, tz);
        }
        if self.is_repo()
            && let Some(out) = git(self.path(), &["log", "-1", "--format=%ct", "--", path])
            && let Ok(t) = out.trim().parse()
        {
            return date_of(t, tz);
        }
        let modified = std::fs::metadata(self.path().join(path))
            .ok()?
            .modified()
            .ok()?;
        Some(tz.to_datetime(Timestamp::try_from(modified).ok()?).date())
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

fn compute(
    spaces: &[&Space],
    query: &InsightsQuery,
    today: Date,
    tz: &TimeZone,
) -> Result<Insights, InsightsError> {
    if !RANGES.contains(&query.days) {
        return Err(InsightsError::BadRange { days: query.days });
    }
    let from = today.saturating_sub(days(i64::from(query.days) - 1));
    let first_week = monday_of(today).saturating_sub(days(7 * (TREND_WEEKS - 1)));
    let since = from.min(first_week);
    let gathered = spaces
        .iter()
        .map(|s| s.gather(since, today))
        .collect::<Result<Vec<_>, _>>()?;
    let in_range = |t: i64| date_of(t, tz).is_some_and(|d| d >= from && d <= today);

    // Cards done per day.
    let mut done: Vec<&Work> = gathered
        .iter()
        .flat_map(|g| &g.work)
        .filter(|w| !w.grill && w.done_in(from, today))
        .collect();
    done.sort_by_key(|w| std::cmp::Reverse(w.done_date));
    let mut day_counts = Vec::new();
    let mut day = from;
    while day <= today {
        let count = done.iter().filter(|w| w.done_date == Some(day)).count();
        day_counts.push(DayCount {
            date: day.to_string(),
            count,
        });
        day = day.saturating_add(days(1));
    }
    let best = day_counts
        .iter()
        .filter(|d| d.count > 0)
        .fold(None::<&DayCount>, |best, d| match best {
            Some(b) if b.count >= d.count => Some(b),
            _ => Some(d),
        })
        .cloned();
    let throughput = Throughput {
        total: done.len(),
        per_day: r1(done.len() as f64 / f64::from(query.days)),
        best,
        items: done
            .iter()
            .map(|w| w.item(w.done_date.map(day_label).unwrap_or_default()))
            .collect(),
        days: day_counts,
    };

    // Cycle time.
    let mut cycles: Vec<(&Work, Date, f64)> = Vec::new();
    for g in &gathered {
        for w in g.work.iter().filter(|w| w.line.is_none() && !w.grill) {
            if w.done_in(since, today)
                && let Some(d) = cycle_days(g.space, &w.path)
            {
                cycles.push((w, w.done_date.unwrap_or(today), d));
            }
        }
    }
    let sorted = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v
    };
    let mut in_range_cycles: Vec<&(&Work, Date, f64)> =
        cycles.iter().filter(|(_, d, _)| *d >= from).collect();
    in_range_cycles.sort_by(|a, b| b.2.total_cmp(&a.2));
    let values = sorted(in_range_cycles.iter().map(|c| c.2).collect());
    let range_median = median(&values).map(r1);
    let weeks: Vec<WeekCycle> = (0..TREND_WEEKS)
        .map(|i| {
            let start = first_week.saturating_add(days(7 * i));
            let end = start.saturating_add(days(6));
            let v = sorted(
                cycles
                    .iter()
                    .filter(|(_, d, _)| *d >= start && *d <= end)
                    .map(|c| c.2)
                    .collect(),
            );
            WeekCycle {
                label: format!("w{}", start.iso_week_date().week()),
                start: start.to_string(),
                median: median(&v).map(r1),
                count: v.len(),
            }
        })
        .collect();
    let earlier = weeks[0].median;
    let cycle = Cycle {
        count: values.len(),
        median: range_median,
        p90: p90(&values).map(r1),
        earlier,
        change_pct: match (range_median, earlier) {
            (Some(now), Some(then)) if then > 0.0 => {
                Some(((now - then) / then * 100.0).round() as i64)
            }
            _ => None,
        },
        weeks,
        items: in_range_cycles
            .iter()
            .map(|(w, _, d)| w.item(format!("{d:.1}d")))
            .collect(),
    };

    // Grill rounds.
    let mut open_rounds = Vec::new();
    let mut closed_rounds = Vec::new();
    let (mut questions, mut answered, mut accepted) = (0, 0, 0);
    let mut hours = Vec::new();
    for g in &gathered {
        for c in g
            .cards
            .iter()
            .filter(|c| c.kind.as_deref() == Some("grill"))
        {
            let closed = c.done() && c.done_date.is_some_and(|d| d >= from && d <= today);
            if c.done() && !closed {
                continue;
            }
            let (total, acc) = g.space.round_counts(&c.path);
            let open = c.round.map_or(0, |r| r.open);
            questions += total;
            answered += total.saturating_sub(open);
            accepted += acc;
            let item = |detail: String| Item {
                space: c.space.clone(),
                path: c.path.clone(),
                line: None,
                title: c.title.clone(),
                detail,
            };
            if closed {
                if let Some(h) = hours_to_answer(g.space, &c.path) {
                    hours.push(h);
                }
                let day = c.done_date.map(|d| d.to_string()).unwrap_or_default();
                closed_rounds.push((c.done_date, item(format!("answered {day}"))));
            } else {
                open_rounds.push(item(format!("{open} open")));
            }
        }
    }
    closed_rounds.sort_by_key(|(d, _)| std::cmp::Reverse(*d));
    let grill = Grill {
        rounds: open_rounds.len() + closed_rounds.len(),
        closed: closed_rounds.len(),
        open_rounds: open_rounds.len(),
        questions,
        answered,
        accepted,
        avg_hours: (!hours.is_empty()).then(|| r1(hours.iter().sum::<f64>() / hours.len() as f64)),
        items: open_rounds
            .into_iter()
            .chain(closed_rounds.into_iter().map(|(_, i)| i))
            .collect(),
    };

    // Claude vs you.
    let mut per_page: BTreeMap<(String, String), (usize, usize)> = BTreeMap::new();
    let mut groups = [
        EditGroup {
            label: "all Pages".into(),
            claude: 0,
            you: 0,
        },
        EditGroup {
            label: "plans".into(),
            claude: 0,
            you: 0,
        },
        EditGroup {
            label: "tickets".into(),
            claude: 0,
            you: 0,
        },
        EditGroup {
            label: "notes".into(),
            claude: 0,
            you: 0,
        },
    ];
    for g in &gathered {
        let kinds: HashMap<&str, usize> = g
            .cards
            .iter()
            .map(|c| {
                let group = match c.kind.as_deref() {
                    Some("plan" | "spec" | "grill") => 1,
                    Some("ticket") => 2,
                    _ => 3,
                };
                (c.path.as_str(), group)
            })
            .collect();
        for commit in g
            .log
            .iter()
            .filter(|c| c.by != By::Outside && in_range(c.time))
        {
            for (path, n) in &commit.files {
                let group = kinds.get(path.as_str()).copied().unwrap_or(3);
                let entry = per_page
                    .entry((g.space.name().to_string(), path.clone()))
                    .or_default();
                for i in [0, group] {
                    if commit.by == By::Claude {
                        groups[i].claude += n;
                    } else {
                        groups[i].you += n;
                    }
                }
                if commit.by == By::Claude {
                    entry.0 += n;
                } else {
                    entry.1 += n;
                }
            }
        }
    }
    let mut pages: Vec<_> = per_page.into_iter().collect();
    pages.sort_by_key(|(_, (c, y))| std::cmp::Reverse(c + y));
    let edits = Edits {
        claude: groups[0].claude,
        you: groups[0].you,
        groups: groups.to_vec(),
        items: pages
            .into_iter()
            .map(|((space, path), (c, y))| Item {
                title: path.rsplit('/').next().unwrap_or(&path).to_string(),
                space,
                path,
                line: None,
                detail: format!("Claude {c} · you {y}"),
            })
            .collect(),
    };

    // Stale Cards.
    let mut stale: Vec<(i64, Item)> = Vec::new();
    for g in &gathered {
        let uncommitted: HashSet<String> = g
            .space
            .git_state()
            .map(|s| s.pages.into_iter().map(|p| p.path).collect())
            .unwrap_or_default();
        let mut recent: HashMap<String, i64> = HashMap::new();
        for c in &g.log {
            for (path, _) in &c.files {
                let t = recent.entry(path.clone()).or_insert(c.time);
                *t = (*t).max(c.time);
            }
        }
        let mut ages: HashMap<&str, Option<i64>> = HashMap::new();
        for w in g.work.iter().filter(|w| w.column != Column::Done) {
            let age = *ages.entry(w.path.as_str()).or_insert_with(|| {
                g.space
                    .last_change(&w.path, &uncommitted, &recent, today, tz)
                    .map(|d| i64::from((today - d).get_days()))
            });
            if let Some(age) = age.filter(|a| *a >= i64::from(query.stale_days)) {
                stale.push((age, w.item(format!("{age}d"))));
            }
        }
    }
    stale.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.space.cmp(&b.1.space))
            .then_with(|| a.1.path.cmp(&b.1.path))
            .then_with(|| a.1.line.cmp(&b.1.line))
    });
    let stale = Stale {
        days: query.stale_days,
        items: stale.into_iter().map(|(_, i)| i).collect(),
    };

    // Per project.
    const NONE: &str = "no project";
    let mut rows: BTreeMap<(bool, String), ProjectRow> = BTreeMap::new();
    let mut project_items = Vec::new();
    let row = |project: &str| ProjectRow {
        project: project.to_string(),
        open: 0,
        in_progress: 0,
        blocked: 0,
        done: 0,
    };
    let mut total = row("total");
    for w in gathered.iter().flat_map(|g| &g.work).filter(|w| !w.grill) {
        if w.column == Column::Done && !w.done_in(from, today) {
            continue;
        }
        let name = w.project.as_deref().unwrap_or(NONE);
        let r = rows
            .entry((w.project.is_none(), name.to_string()))
            .or_insert_with(|| row(name));
        let (field, word): (fn(&mut ProjectRow) -> &mut usize, &str) = match w.column {
            Column::AwaitingYou | Column::Todo => (|r| &mut r.open, "open"),
            Column::InProgress => (|r| &mut r.in_progress, "in progress"),
            Column::Blocked => (|r| &mut r.blocked, "blocked"),
            Column::Done => (|r| &mut r.done, "done"),
        };
        *field(r) += 1;
        *field(&mut total) += 1;
        project_items.push(w.item(format!("{name} · {word}")));
    }
    let projects = Projects {
        rows: rows.into_values().collect(),
        total,
        items: project_items,
    };

    Ok(Insights {
        from: from.to_string(),
        to: today.to_string(),
        days: query.days,
        spaces: spaces.iter().map(|s| s.name().to_string()).collect(),
        throughput,
        cycle,
        grill,
        edits,
        stale,
        projects,
    })
}
