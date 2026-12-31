//! Presence: which agent sessions (`slate mcp` clients) wrote which Pages
//! lately, so the app can show "Claude · edited 2m ago" where it has no
//! agent activity (`crate::activity`).
//!
//! Each `slate mcp` process is one session. It keeps its [`SessionPresence`]
//! in memory and, after each write, publishes it as one small file in the
//! presence folder beside the Spaces' caches (never in a Space): the app is
//! another process, so it reads them from there ([`read_active`]). A
//! session fades once it has written nothing for [`FADE_SECONDS`]; its file
//! is removed once it is older than [`FORGET_SECONDS`].

use std::path::Path;

use serde::{Deserialize, Serialize};

/// A Page counts as being edited this long after a session's last write
/// to it; a session with no such Page isn't listed.
pub const FADE_SECONDS: i64 = 5 * 60;

/// A presence file this old is deleted when read.
pub const FORGET_SECONDS: i64 = 60 * 60;

/// One Page a session wrote, and when (Unix seconds).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Touched {
    pub space: String,
    pub path: String,
    pub at: i64,
}

/// One session: its id, the client's name from `initialize`, and the Pages
/// it wrote, latest write first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionPresence {
    pub id: String,
    pub client: String,
    pub last_seen: i64,
    pub pages: Vec<Touched>,
}

impl SessionPresence {
    pub fn new(id: &str, client: &str) -> Self {
        Self {
            id: id.to_string(),
            client: client.to_string(),
            last_seen: 0,
            pages: Vec::new(),
        }
    }

    /// Notes a write to `path` in `space` at `now`.
    pub fn wrote(&mut self, space: &str, path: &str, now: i64) {
        self.pages.retain(|t| !(t.space == space && t.path == path));
        self.pages.insert(
            0,
            Touched {
                space: space.to_string(),
                path: path.to_string(),
                at: now,
            },
        );
        self.last_seen = now;
    }

    /// This session as of `now`: only the Pages written in the last
    /// [`FADE_SECONDS`], or `None` when there are none.
    pub fn active(&self, now: i64) -> Option<SessionPresence> {
        let pages: Vec<Touched> = self
            .pages
            .iter()
            .filter(|t| now - t.at < FADE_SECONDS)
            .cloned()
            .collect();
        (!pages.is_empty()).then(|| SessionPresence {
            pages,
            ..self.clone()
        })
    }

    /// Writes this session's file in `dir` (created if missing), replacing
    /// it atomically.
    pub fn publish(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let file = dir.join(format!("{}.json", file_name(&self.id)));
        let tmp = dir.join(format!(".{}.json.partial", file_name(&self.id)));
        std::fs::write(&tmp, serde_json::to_vec(self).expect("presence serialises"))?;
        crate::platform::replace_file(&tmp, &file)
    }
}

/// The active sessions in `dir` as of `now`, most recent first. Files
/// older than [`FORGET_SECONDS`] (and unreadable ones) are removed.
pub fn read_active(dir: &Path, now: i64) -> Vec<SessionPresence> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut active = Vec::new();
    for entry in entries.flatten() {
        let file = entry.path();
        if file.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let session: Option<SessionPresence> = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        match session {
            Some(s) if now - s.last_seen < FORGET_SECONDS => active.extend(s.active(now)),
            _ => {
                let _ = std::fs::remove_file(&file);
            }
        }
    }
    active.sort_by(|a, b| b.last_seen.cmp(&a.last_seen).then(a.id.cmp(&b.id)));
    active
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

/// Now, in Unix seconds.
pub fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
