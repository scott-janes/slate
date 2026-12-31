//! Agent activity: whether an agent session is mid-turn (**working**) or
//! has finished its turn with the session still open (**waiting**), and on
//! which Page, so a card can say "Claude · working" instead of guessing
//! from its last write (`crate::presence`).
//!
//! Each session's activity is one small file, `<session>.activity`, in the
//! presence folder (never in a Space); presence's own files there are
//! `.json`, so neither touches the other's. Claude Code's hooks set it
//! through `slate hook <event>` ([`hook`]): `UserPromptSubmit` → working,
//! `Stop` → waiting, `SessionEnd` → gone. The app sets it for its headless
//! runs from the live process. A file older than
//! [`FORGET_SECONDS`](crate::presence::FORGET_SECONDS) is dropped when read,
//! as presence's are.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::agents::AgentKind;
use crate::presence::FORGET_SECONDS;
use crate::runs::RunLog;

/// What a session is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActivityState {
    /// Mid-turn.
    Working,
    /// Its turn ended; the session is still open.
    Waiting,
}

/// One session's activity: the Page its run is for, and since when (Unix
/// seconds).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activity {
    pub session: String,
    pub agent: AgentKind,
    pub space: String,
    pub page: String,
    pub state: ActivityState,
    pub at: i64,
}

/// The Claude Code hooks `slate hook` takes, by their Claude Code names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookEvent {
    /// `UserPromptSubmit`: a turn starts.
    PromptSubmit,
    /// `Stop`: the turn ended.
    Stop,
    /// `SessionEnd`: the session closed.
    SessionEnd,
}

impl HookEvent {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "UserPromptSubmit" => Some(Self::PromptSubmit),
            "Stop" => Some(Self::Stop),
            "SessionEnd" => Some(Self::SessionEnd),
            _ => None,
        }
    }
}

const EXTENSION: &str = "activity";

fn file(dir: &Path, session: &str) -> PathBuf {
    dir.join(format!("{}.{EXTENSION}", file_name(session)))
}

/// Writes `activity` as its session's file in `dir` (created if missing),
/// replacing it atomically.
pub fn record(dir: &Path, activity: &Activity) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let name = file_name(&activity.session);
    let tmp = dir.join(format!(".{name}.{EXTENSION}.partial"));
    std::fs::write(
        &tmp,
        serde_json::to_vec(activity).map_err(io::Error::other)?,
    )?;
    crate::platform::replace_file(&tmp, &file(dir, &activity.session))
}

/// Drops `session`'s activity (none is fine).
pub fn clear(dir: &Path, session: &str) -> io::Result<()> {
    match std::fs::remove_file(file(dir, session)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The activity in `dir` as of `now`, latest first. Files older than
/// [`FORGET_SECONDS`] (and unreadable ones) are removed.
pub fn read(dir: &Path, now: i64) -> Vec<Activity> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut all = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != EXTENSION) {
            continue;
        }
        let activity: Option<Activity> = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        match activity {
            Some(a) if now - a.at < FORGET_SECONDS => all.push(a),
            _ => {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    all.sort_by(|a, b| b.at.cmp(&a.at).then(a.session.cmp(&b.session)));
    all
}

/// The fields of Claude Code's hook payload `slate hook` reads.
#[derive(Deserialize)]
struct Payload {
    session_id: Option<String>,
}

/// One Claude Code hook: `payload` is the JSON Claude Code sends on stdin.
/// Its session is mapped to a Page through the run log (the Page of the
/// session's latest run); a session slate never ran, or a payload without
/// one, does nothing and gives `None`. Gives the activity set, if any.
pub fn hook(
    event: HookEvent,
    payload: &str,
    runs: &RunLog,
    dir: &Path,
    now: i64,
) -> io::Result<Option<Activity>> {
    let Some(session) = serde_json::from_str::<Payload>(payload)
        .ok()
        .and_then(|p| p.session_id)
        .filter(|s| !s.is_empty())
    else {
        return Ok(None);
    };
    let Some(run) = runs
        .all()
        .into_iter()
        .filter(|r| r.session.as_deref() == Some(session.as_str()))
        .max_by_key(|r| (r.started, r.id))
    else {
        return Ok(None);
    };
    let state = match event {
        HookEvent::PromptSubmit => ActivityState::Working,
        HookEvent::Stop => ActivityState::Waiting,
        HookEvent::SessionEnd => {
            clear(dir, &session)?;
            return Ok(None);
        }
    };
    let activity = Activity {
        session,
        agent: run.agent,
        space: run.space,
        page: run.page,
        state,
        at: now,
    };
    record(dir, &activity)?;
    Ok(Some(activity))
}

/// A session id safe as a file name.
fn file_name(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}
