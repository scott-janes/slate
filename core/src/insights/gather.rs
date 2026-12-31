//! What INSIGHTS reads from a Space: its Cards as `Work`, its git log, and
//! when each Page moved between columns.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp};

use crate::cards::CardFilter;
use crate::grill::{self, QuestionState};
use crate::history::By;
use crate::page_cards::{Column, PageCard};
use crate::spaces::Space;

use super::*;

/// A Card as INSIGHTS counts it: a Page card or a line Card.
#[derive(Debug, Clone)]
pub(super) struct Work {
    pub(super) space: String,
    pub(super) path: String,
    pub(super) line: Option<usize>,
    pub(super) title: String,
    pub(super) project: Option<String>,
    pub(super) column: Column,
    pub(super) done_date: Option<Date>,
    pub(super) grill: bool,
}

impl Work {
    pub(super) fn item(&self, detail: String) -> Item {
        Item {
            space: self.space.clone(),
            path: self.path.clone(),
            line: self.line,
            title: self.title.clone(),
            detail,
        }
    }

    pub(super) fn done_in(&self, from: Date, to: Date) -> bool {
        self.column == Column::Done && self.done_date.is_some_and(|d| d >= from && d <= to)
    }
}

/// One commit in a Space's log.
#[derive(Debug, Clone)]
pub(super) struct LogCommit {
    pub(super) time: i64,
    pub(super) by: By,
    /// Pages changed, with lines added plus removed.
    pub(super) files: Vec<(String, usize)>,
    /// Pages it created.
    pub(super) created: Vec<String>,
}

/// One Space's Cards and log, read once.
pub(super) struct Gathered<'a> {
    pub(super) space: &'a Space,
    pub(super) cards: Vec<PageCard>,
    pub(super) work: Vec<Work>,
    pub(super) log: Vec<LogCommit>,
}

pub(super) fn days(n: i64) -> Span {
    Span::new().days(n)
}

pub(super) fn monday_of(day: Date) -> Date {
    day.saturating_sub(days(i64::from(day.weekday().to_monday_zero_offset())))
}

pub(super) use crate::clock::date_of;

/// To one decimal.
pub(super) fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

pub(super) fn median(sorted: &[f64]) -> Option<f64> {
    let n = sorted.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(sorted[n / 2]),
        _ => Some((sorted[n / 2 - 1] + sorted[n / 2]) / 2.0),
    }
}

/// Nearest rank.
pub(super) fn p90(sorted: &[f64]) -> Option<f64> {
    let n = sorted.len();
    (n > 0).then(|| sorted[((n as f64 * 0.9).ceil() as usize).max(1) - 1])
}

pub(super) fn day_label(day: Date) -> String {
    day.strftime("%b %-d").to_string()
}

pub(super) fn weekday_label(day: Date) -> String {
    day.strftime("%a %b %-d").to_string()
}

/// `git` in `dir`, without optional locks or fsmonitor; its output, or
/// `None` when it fails.
pub(super) fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = crate::platform::command("git")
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

pub(super) fn is_page(path: &str) -> bool {
    path.to_lowercase().ends_with(".md")
}

/// The Space's commits since `since` (a day early, for time zones), newest
/// first, with the Pages each changed and created.
pub(super) fn space_log(space: &Space, since: Date) -> Vec<LogCommit> {
    let mut log = own_log(space, since);
    for repo in space.private_repos() {
        log.extend(own_log(&repo.space, since).into_iter().map(|mut c| {
            let files = c.files.iter_mut().map(|(path, _)| path);
            for path in files.chain(&mut c.created) {
                path.insert_str(0, &repo.prefix);
            }
            c
        }));
    }
    log.sort_by_key(|c| std::cmp::Reverse(c.time));
    log
}

/// [`space_log`] of `space`'s own repository.
fn own_log(space: &Space, since: Date) -> Vec<LogCommit> {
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
/// lines mean. The `slate: migrate status` commit is left out.
pub(super) fn transitions(space: &Space, path: &str) -> Vec<(i64, Vec<Column>)> {
    let mut changes = match space.private_repo(path) {
        Some((repo, inside)) => own_transitions(&repo.space, inside),
        None => Vec::new(),
    };
    changes.extend(own_transitions(space, path));
    changes
}

/// [`transitions`] in `space`'s own repository.
fn own_transitions(space: &Space, path: &str) -> Vec<(i64, Vec<Column>)> {
    let Some(out) = git(
        space.path(),
        &[
            "log",
            "--follow",
            "--no-color",
            "--unified=0",
            "-p",
            "--format=%x1e%ct",
            // `slate migrate-status` rewrote words, not columns.
            "--invert-grep",
            &format!("--grep=^{}$", crate::status::MIGRATE_SUBJECT),
            crate::history::NOT_MOVES[0],
            crate::history::NOT_MOVES[1],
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
                        .then(|| crate::status::column_of_status(value.trim()))
                        .flatten()
                })
                .collect();
            Some((time, columns))
        })
        .collect()
}

/// Days from the first commit in progress to the last into Done.
pub(super) fn cycle_days(space: &Space, path: &str) -> Option<f64> {
    let history = transitions(space, path);
    let start = history
        .iter()
        .filter(|(_, c)| c.contains(&Column::Doing))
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
pub(super) fn hours_to_answer(space: &Space, path: &str) -> Option<f64> {
    let history = transitions(space, path);
    let created = history.last()?.0;
    let answered = history
        .iter()
        .filter(|(_, c)| c.contains(&Column::Done))
        .map(|(t, _)| *t)
        .max()?;
    (answered >= created).then(|| (answered - created) as f64 / 3_600.0)
}

pub(super) fn line_column(done: bool, status: &str) -> Column {
    match status {
        _ if done => Column::Done,
        "in-progress" => Column::Doing,
        "blocked" => Column::Blocked,
        "awaiting-you" => Column::AwaitingYou,
        _ => Column::Todo,
    }
}

impl Space {
    pub(super) fn gather(&self, since: Date, today: Date) -> Result<Gathered<'_>, InsightsError> {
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

    /// A grill round's questions and accepted suggestions.
    pub(super) fn round_counts(&self, path: &str) -> (usize, usize) {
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
    pub(super) fn last_change(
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
        let private = self.private_repo(path);
        let (dir, inside) = match &private {
            Some((repo, inside)) => (repo.space.path(), *inside),
            None => (self.path(), path),
        };
        if self.is_repo()
            && let Some(out) = git(dir, &["log", "-1", "--format=%ct", "--", inside])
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
