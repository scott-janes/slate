//! The session: which windows were open, each on a Space and maybe a Page,
//! kept in `session.toml` beside `config.toml` (state, not config: slate
//! rewrites it whenever a window opens, closes or opens another Page), and
//! which windows open when slate starts.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::settings::Startup;
use crate::spaces::{Spaces, SpacesConfig};

const FILE_NAME: &str = "session.toml";

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Session {
    #[serde(default, rename = "window")]
    pub windows: Vec<SessionWindow>,
}

/// One window: its Space, the Page open in it (Space-relative), its
/// app mode (left out: WRITE) and its Board's density (left out:
/// comfortable).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionWindow {
    pub space: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<AppMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<Density>,
}

/// How tall the Board's cards are: comfortable (every detail) or compact
/// (one line each). `z` on the Board switches them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

/// What a window shows: the editor (WRITE), plans and the Board (BOARD),
/// reviews (REVIEW), dashboards (INSIGHTS) or the start screen (TODAY).
/// Switched with the leader bindings `mode-*`; the open Page stays open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppMode {
    #[default]
    Write,
    Plan,
    Review,
    Insights,
    Today,
}

/// The windows to open on start. With `restore_session`, the last
/// session's windows on Spaces still configured (one per Space, the first
/// kept); otherwise, or when none is left, one window on the startup Space
/// (the default Space unless `startup.space` names a configured one), in
/// the start mode `startup.mode`.
pub fn startup_windows(spaces: &Spaces, startup: &Startup, last: &Session) -> Vec<SessionWindow> {
    if startup.restore_session {
        let mut windows: Vec<SessionWindow> = Vec::new();
        for window in &last.windows {
            let known = spaces.get(Some(&window.space)).is_ok();
            if known && !windows.iter().any(|w| w.space == window.space) {
                windows.push(window.clone());
            }
        }
        if !windows.is_empty() {
            return windows;
        }
    }
    let space = startup
        .space
        .as_deref()
        .and_then(|name| spaces.get(Some(name)).ok())
        .unwrap_or_else(|| spaces.default_space());
    vec![SessionWindow {
        space: space.name().to_string(),
        page: None,
        mode: Some(startup.mode),
        density: None,
    }]
}

impl SpacesConfig {
    /// The last saved session; empty if there is none.
    pub fn load_session(&self) -> Result<Session, SessionError> {
        let file = self.file_named(FILE_NAME);
        let text = match std::fs::read_to_string(&file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Session::default()),
            Err(source) => return Err(SessionError::Read { file, source }),
        };
        toml::from_str(&text).map_err(|source| SessionError::Parse { file, source })
    }

    pub fn save_session(&self, session: &Session) -> Result<(), SessionError> {
        let text = toml::to_string(session).expect("a session always serialises");
        // Written at every Page opened, from the main thread, and made again
        // as you go (a broken one starts a new session): never synced.
        std::fs::create_dir_all(self.dir())
            .and_then(|()| crate::spaces::write_unsynced(self.dir(), FILE_NAME, &text))
            .map_err(|source| SessionError::Write {
                file: self.file_named(FILE_NAME),
                source,
            })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("can't read the session {}: {source}", file.display())]
    Read {
        file: PathBuf,
        source: std::io::Error,
    },
    #[error("the session {} isn't valid: {source}", file.display())]
    Parse {
        file: PathBuf,
        source: toml::de::Error,
    },
    #[error("can't write the session {}: {source}", file.display())]
    Write {
        file: PathBuf,
        source: std::io::Error,
    },
}
