//! Harpoon-style pins: up to four Pages per Space to jump straight to
//! (`SPC h 1`–`4`). Kept in `pins.toml` beside `config.toml`, by Space name,
//! never in the Space itself (and not in the cache, which may be deleted
//! without losing anything).

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::pages::{Author, PageError, PagePath, Written};
use crate::spaces::{Space, SpacesConfig, SpacesError};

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
    #[error(transparent)]
    Page(#[from] PageError),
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

/// What [`SpacesConfig::move_page`] did.
#[derive(Debug)]
pub struct Moved {
    /// The Page's path before the move.
    pub from: PagePath,
    /// The Page as written at its new path.
    pub written: Written,
}

impl SpacesConfig {
    /// The Pages pinned in `space`, in order (none if never pinned). A pin
    /// whose Page is gone (moved or deleted outside slate) isn't listed.
    pub fn pins(&self, space: &Space) -> Result<Vec<String>, PinsError> {
        let mut pins = self
            .read_pins()?
            .pins
            .remove(space.name())
            .unwrap_or_default();
        pins.retain(|p| space.path().join(p).is_file());
        Ok(pins)
    }

    /// Pins the Page at `address` (a path, with or without `.md`, a UID or
    /// a link: see `Space::locate`) in `space` after the others; a Page
    /// already pinned stays where it is. Refused for anything but a Page of
    /// `space`, and once the Space has `MAX_PINS`. Returns the pins now.
    pub fn pin(&self, space: &Space, address: &str) -> Result<Vec<String>, PinsError> {
        let path = page_in(space, address)?;
        self.change_pins(space, |pins| {
            if pins.contains(&path) {
                return Ok(());
            }
            if pins.len() >= MAX_PINS {
                return Err(PinsError::Full {
                    space: space.name().to_string(),
                });
            }
            pins.push(path);
            Ok(())
        })
    }

    /// Replaces `space`'s pins (reordered, or some removed). Refused with
    /// more than `MAX_PINS`, a Page twice, or anything but a Page of
    /// `space`. Returns the pins now.
    pub fn set_pins(&self, space: &Space, new: &[String]) -> Result<Vec<String>, PinsError> {
        if new.len() > MAX_PINS {
            return Err(PinsError::Full {
                space: space.name().to_string(),
            });
        }
        let new = new
            .iter()
            .map(|address| page_in(space, address))
            .collect::<Result<Vec<_>, _>>()?;
        for (i, path) in new.iter().enumerate() {
            if new[..i].contains(path) {
                return Err(PinsError::Twice { path: path.clone() });
            }
        }
        self.change_pins(space, |pins| {
            *pins = new;
            Ok(())
        })
    }

    /// Moves the Page at `from` to `to` (`Space::move_page`); its pin, if
    /// it has one, follows it.
    pub fn move_page(
        &self,
        space: &Space,
        from: &str,
        to: &str,
        by: Author,
    ) -> Result<Moved, SpacesError> {
        let rejected = |e: PageError| SpacesError::Rejected {
            problem: e.to_string(),
        };
        let from = space.locate(from).map_err(rejected)?;
        let written = space.move_page(from.as_str(), to, by).map_err(rejected)?;
        // The move is done; a pin left behind is only not listed (`pins`).
        let _ = self.repin(space, from.as_str(), Some(written.path()));
        Ok(Moved { from, written })
    }

    /// Points `space`'s pin on `from` at `to`, or (`None`) removes it.
    pub(crate) fn repin(
        &self,
        space: &Space,
        from: &str,
        to: Option<&str>,
    ) -> Result<(), PinsError> {
        if !self
            .read_pins()?
            .pins
            .get(space.name())
            .is_some_and(|p| p.contains(&from.to_string()))
        {
            return Ok(());
        }
        self.change_pins(space, |pins| {
            match to {
                Some(to) => pins
                    .iter_mut()
                    .filter(|p| *p == from)
                    .for_each(|p| *p = to.to_string()),
                None => pins.retain(|p| p != from),
            }
            Ok(())
        })
        .map(drop)
    }

    fn change_pins(
        &self,
        space: &Space,
        change: impl FnOnce(&mut Vec<String>) -> Result<(), PinsError>,
    ) -> Result<Vec<String>, PinsError> {
        let file = self.file_named(FILE_NAME);
        let _lock = self.lock().map_err(|source| PinsError::Write {
            file: file.clone(),
            source,
        })?;
        let mut all = self.read_pins()?;
        let pins = all.pins.entry(space.name().to_string()).or_default();
        change(pins)?;
        let now = pins.clone();
        if now.is_empty() {
            all.pins.remove(space.name());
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

/// The path of the Page at `address` in `space`; an error unless it is one.
fn page_in(space: &Space, address: &str) -> Result<String, PinsError> {
    let path = space.locate(address)?;
    if !space.path().join(path.as_str()).is_file() {
        return Err(PageError::NotFound {
            space: space.name().to_string(),
            page: path.as_str().to_string(),
        }
        .into());
    }
    Ok(path.as_str().to_string())
}
