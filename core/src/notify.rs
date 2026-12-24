//! When slate notifies (macOS notifications; the app shows them): a Card
//! new to Awaiting you in any Space, or an agent run that finished, each
//! once, as `[notifications]` allows. Knows no clock: the time of day is
//! an argument.

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use jiff::civil::Time;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::board::SpaceToday;

/// `[notifications]` in config.toml.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationSettings {
    /// Notifications at all.
    pub enabled: bool,
    /// Spaces that never notify (every other Space does, new ones too).
    pub muted_spaces: Vec<String>,
    /// Stay quiet from `quiet_from` up to `quiet_to` (crossing midnight
    /// when `quiet_from` is later).
    pub quiet_hours: bool,
    pub quiet_from: HourMinute,
    pub quiet_to: HourMinute,
    /// Only Cards with priority 1 notify (agent runs still do).
    pub priority_one_only: bool,
    /// A finished agent run notifies.
    pub agent_runs: bool,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            muted_spaces: Vec::new(),
            quiet_hours: false,
            quiet_from: HourMinute(22, 0),
            quiet_to: HourMinute(8, 0),
            priority_one_only: false,
            agent_runs: true,
        }
    }
}

impl NotificationSettings {
    /// Whether `now` falls in the quiet hours (when they are on).
    pub fn quiet_at(&self, now: Time) -> bool {
        if !self.quiet_hours {
            return false;
        }
        let now = HourMinute(now.hour() as u8, now.minute() as u8);
        let (from, to) = (self.quiet_from, self.quiet_to);
        if from <= to {
            from <= now && now < to
        } else {
            now >= from || now < to
        }
    }

    /// Whether anything from `space` may notify at `now`.
    fn allows(&self, space: &str, now: Time) -> bool {
        self.enabled && !self.muted_spaces.iter().any(|s| s == space) && !self.quiet_at(now)
    }
}

/// A time of day as `HH:MM`, 00:00 to 23:59.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HourMinute(u8, u8);

impl FromStr for HourMinute {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let bad = || format!("`{s}` isn't a time of day: use HH:MM, 00:00 to 23:59");
        let (h, m) = s.trim().split_once(':').ok_or_else(bad)?;
        let (h, m): (u8, u8) = (h.parse().map_err(|_| bad())?, m.parse().map_err(|_| bad())?);
        if h > 23 || m > 59 {
            return Err(bad());
        }
        Ok(Self(h, m))
    }
}

impl fmt::Display for HourMinute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0, self.1)
    }
}

impl Serialize for HourMinute {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for HourMinute {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// One macOS notification: clicking it opens `path` (at `line`) in `space`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notification {
    pub space: String,
    pub path: String,
    /// The line of a line Card.
    pub line: Option<usize>,
    pub title: String,
    pub body: String,
}

/// An agent run that ended, as the app knows it.
#[derive(Debug, Clone)]
pub struct FinishedRun {
    pub id: u64,
    pub space: String,
    /// The Page it ran for.
    pub page: String,
    /// The agent's label ("Claude Code").
    pub agent: String,
    /// `None` when it was stopped.
    pub exit_code: Option<i32>,
}

/// What has been seen in Awaiting you, and which runs were told about.
#[derive(Debug, Default)]
pub struct Notifier {
    seen: BTreeSet<String>,
    runs: BTreeSet<u64>,
}

impl Notifier {
    /// Starts with everything in `today` seen: what was waiting when slate
    /// started doesn't notify.
    pub fn new(today: &[SpaceToday]) -> Self {
        Self {
            seen: waiting(today).map(|(key, _, _)| key).collect(),
            runs: BTreeSet::new(),
        }
    }

    /// The Cards in `today`'s Awaiting you that weren't there last time,
    /// as `settings` allows at `now`. Everything in it counts as seen, told
    /// or not (nothing is kept for later); a Card that left and came back
    /// is new again.
    pub fn awaiting(
        &mut self,
        today: &[SpaceToday],
        settings: &NotificationSettings,
        now: Time,
    ) -> Vec<Notification> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for (key, priority, note) in waiting(today) {
            let new = !self.seen.contains(&key);
            seen.insert(key);
            if new
                && settings.allows(&note.space, now)
                && (!settings.priority_one_only || priority == Some(1))
            {
                out.push(note);
            }
        }
        self.seen = seen;
        out
    }

    /// The notification for `run` ending, once per run, as `settings` allows.
    pub fn run_finished(
        &mut self,
        run: &FinishedRun,
        settings: &NotificationSettings,
        now: Time,
    ) -> Option<Notification> {
        if !self.runs.insert(run.id) {
            return None;
        }
        if !settings.agent_runs || !settings.allows(&run.space, now) {
            return None;
        }
        let how = match run.exit_code {
            Some(0) => "finished".to_string(),
            Some(code) => format!("stopped (exit {code})"),
            None => "stopped".to_string(),
        };
        Some(Notification {
            space: run.space.clone(),
            path: run.page.clone(),
            line: None,
            title: format!("{} {how} · {}", run.agent, run.space),
            body: run.page.clone(),
        })
    }
}

/// Each Awaiting-you Card in `today`: its key, priority and notification.
fn waiting(today: &[SpaceToday]) -> impl Iterator<Item = (String, Option<u8>, Notification)> + '_ {
    today.iter().flat_map(|t| {
        let title = format!("Awaiting you · {}", t.space);
        let pages = t.pages.iter().map(move |p| {
            (
                format!("{}\0{}", t.space, p.path),
                p.priority,
                (p.path.clone(), None, p.title.clone()),
            )
        });
        let cards = t.awaiting.iter().map(move |c| {
            (
                format!("{}\0{}\0{}", t.space, c.path, c.title),
                c.priority,
                (c.path.clone(), Some(c.line), c.title.clone()),
            )
        });
        pages
            .chain(cards)
            .map(move |(key, priority, (path, line, body))| {
                (
                    key,
                    priority,
                    Notification {
                        space: t.space.clone(),
                        path,
                        line,
                        title: title.clone(),
                        body,
                    },
                )
            })
    })
}
