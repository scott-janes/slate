//! Harpoon-style pins: up to four Pages per Space to jump straight to
//! (`SPC h 1`–`4`). Kept in `pins.toml` beside `config.toml`, by Space name,
//! never in the Space itself (and not in the cache, which may be deleted
//! without losing anything).

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::spaces::SpacesConfig;

const FILE_NAME: &str = "pins.toml";

/// How many Pages a Space can pin.
pub const MAX_PINS: usize = 4;

#[derive(Debug, Default, Serialize, Deserialize)]
struct PinsFile {
    /// Space name → pinned Space-relative paths, in order.
    #[serde(default)]
    pins: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, thiserror::Error)]
pub enum PinsError {
    #[error("Space `{space}` already has {MAX_PINS} pins; remove one first (SPC h h)")]
    Full { space: String },
    #[error("`{path}` is pinned twice; each Page is pinned once")]
    Twice { path: String },
    #[error("can't read the pins {}: {source}", file.display())]
    Read {
        file: PathBuf,
        source: std::io::Error,
    },
    #[error("the pins {} aren't valid: {source}", file.display())]
    Parse {
        file: PathBuf,
        source: toml::de::Error,
    },
    #[error("can't write the pins {}: {source}", file.display())]
    Write {
        file: PathBuf,
        source: std::io::Error,
    },
}

impl SpacesConfig {
    /// The Pages pinned in Space `space`, in order (none if never pinned).
    pub fn pins(&self, space: &str) -> Result<Vec<String>, PinsError> {
        Ok(self.read_pins()?.pins.remove(space).unwrap_or_default())
    }

    /// Pins the Page at `path` in `space` after the others; a Page already
    /// pinned stays where it is. Refused once the Space has `MAX_PINS`.
    /// Returns the pins now.
    pub fn pin(&self, space: &str, path: &str) -> Result<Vec<String>, PinsError> {
        self.change_pins(space, |pins| {
            if pins.iter().any(|p| p == path) {
                return Ok(());
            }
            if pins.len() >= MAX_PINS {
                return Err(PinsError::Full {
                    space: space.to_string(),
                });
            }
            pins.push(path.to_string());
            Ok(())
        })
    }

    /// Replaces `space`'s pins (reordered, or some removed). Refused with
    /// more than `MAX_PINS` or a Page twice. Returns the pins now.
    pub fn set_pins(&self, space: &str, new: &[String]) -> Result<Vec<String>, PinsError> {
        if new.len() > MAX_PINS {
            return Err(PinsError::Full {
                space: space.to_string(),
            });
        }
        for (i, path) in new.iter().enumerate() {
            if new[..i].contains(path) {
                return Err(PinsError::Twice { path: path.clone() });
            }
        }
        self.change_pins(space, |pins| {
            *pins = new.to_vec();
            Ok(())
        })
    }

    fn change_pins(
        &self,
        space: &str,
        change: impl FnOnce(&mut Vec<String>) -> Result<(), PinsError>,
    ) -> Result<Vec<String>, PinsError> {
        let file = self.file_named(FILE_NAME);
        let _lock = self.lock().map_err(|source| PinsError::Write {
            file: file.clone(),
            source,
        })?;
        let mut all = self.read_pins()?;
        let pins = all.pins.entry(space.to_string()).or_default();
        change(pins)?;
        let now = pins.clone();
        if now.is_empty() {
            all.pins.remove(space);
        }
        let text = toml::to_string(&all).expect("pins always serialise");
        self.write_file(FILE_NAME, &text)
            .map_err(|source| PinsError::Write { file, source })?;
        Ok(now)
    }

    fn read_pins(&self) -> Result<PinsFile, PinsError> {
        let file = self.file_named(FILE_NAME);
        match std::fs::read_to_string(&file) {
            Ok(text) => toml::from_str(&text).map_err(|source| PinsError::Parse { file, source }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(PinsFile::default()),
            Err(source) => Err(PinsError::Read { file, source }),
        }
    }
}
