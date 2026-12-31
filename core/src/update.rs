//! Updating slate: which release is the newest, whether it is newer than
//! this one, that a download is really slate's ([`verify`]), and how each
//! kind of slate is updated ([`AppInstall`], [`ServerInstall`]).
//!
//! A release lists its files in `latest.json`, the format of Tauri's
//! updater, which the app uses (`app/src/app/updates.rs`). The server's
//! builds are in the same list under names of their own
//! ([`server_platform`]). Every file is signed with one key, whose public
//! half is [`PUBLIC_KEY`]; the signature also says which version it is for,
//! so an old file can't be passed off as a new release.

mod app;
mod server;

pub use app::{AppBuild, AppInstall, Closing, Package, other_slates, writable};
pub use server::{AutoUpdate, Checked, ServerInstall, auto_due, check, server_platform};

use std::collections::BTreeMap;
use std::fmt;

use base64::Engine;
use serde::Deserialize;

/// The newest release's list of files.
pub const LATEST: &str =
    "https://github.com/scott-janes/slate/releases/latest/download/latest.json";
/// Where a person downloads slate.
pub const RELEASES: &str = "https://github.com/scott-janes/slate/releases";
/// The key updates are signed with, as Tauri writes it (also in
/// `app/tauri.conf.json`). Its private half is a secret of the repository
/// (`docs/releasing.md`).
pub const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDVEMjNGNTJCQjQyMTgzRkYKUldUL2d5RzBLL1VqWFNFdjdKeUdjb3pUQXY0RzhsRUNyWlFLS1dHeWx0T21rSmVnU20yM1BibksK";

/// How long after one look for an update the next one is due, in seconds.
pub const EVERY: i64 = 24 * 60 * 60;

/// Whether to look for an update at `now`, having last looked at `last`
/// (seconds since the epoch). A `last` still to come is a clock put right.
pub fn due(last: Option<i64>, now: i64) -> bool {
    last.is_none_or(|last| last > now || now - last >= EVERY)
}

/// A slate version, `X.Y.Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u64, u64, u64);

impl Version {
    /// `0.4.1` or `v0.4.1`.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
        let mut number = || {
            let part = parts.next()?;
            let digits = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
            digits.then(|| part.parse().ok()).flatten()
        };
        let version = Self(number()?, number()?, number()?);
        parts.next().is_none().then_some(version)
    }

    /// This slate's.
    pub fn here() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Self(0, 0, 0))
    }

    /// What's new in it: its release's page.
    pub fn page(self) -> String {
        format!("{RELEASES}/tag/v{self}")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// Offline, or GitHub isn't answering: no reason to bother anyone who
    /// didn't ask.
    #[error("couldn't download {url}: {why}")]
    Unreachable { url: String, why: String },
    #[error("the list of the newest release's files can't be read: {0}")]
    BadList(String),
    #[error("slate {version} has no build for this computer ({platform})")]
    NoBuild { version: Version, platform: String },
    #[error("the download isn't signed as slate {version}, so it was not installed: {why}")]
    NotSigned { version: Version, why: String },
    #[error("the downloaded slate {version} doesn't work here, so it was not installed: {why}")]
    Broken { version: Version, why: String },
    #[error("another update is under way")]
    UnderWay,
    #[error("{0}")]
    Io(String),
}

/// A file of a release: where it is and its signature (the text of its
/// `.sig`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ReleaseFile {
    pub url: String,
    #[serde(default)]
    pub signature: String,
}

/// A release, as its `latest.json` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    files: BTreeMap<String, ReleaseFile>,
}

impl Release {
    pub fn parse(json: &str) -> Result<Self, UpdateError> {
        #[derive(Deserialize)]
        struct Listed {
            version: String,
            platforms: BTreeMap<String, ReleaseFile>,
        }
        let listed: Listed =
            serde_json::from_str(json).map_err(|e| UpdateError::BadList(e.to_string()))?;
        let version = Version::parse(&listed.version)
            .ok_or_else(|| UpdateError::BadList(format!("no version `{}`", listed.version)))?;
        Ok(Self {
            version,
            files: listed.platforms,
        })
    }

    /// The file for `platform`.
    pub fn file(&self, platform: &str) -> Result<&ReleaseFile, UpdateError> {
        self.files
            .get(platform)
            .ok_or_else(|| UpdateError::NoBuild {
                version: self.version,
                platform: platform.to_string(),
            })
    }
}

/// Checks that `bytes` are signed by the private half of `key`, for
/// `version`: `signature` is what `tauri signer sign --app-version` wrote.
pub fn verify(
    bytes: &[u8],
    signature: &str,
    key: &str,
    version: Version,
) -> Result<(), UpdateError> {
    let refused = |why: String| UpdateError::NotSigned { version, why };
    if signature.trim().is_empty() {
        return Err(refused("it has no signature".to_string()));
    }
    let text = |what: &str, encoded: &str| {
        base64::engine::general_purpose::STANDARD
            .decode(encoded.trim())
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| refused(format!("its {what} can't be read")))
    };
    let key = minisign_verify::PublicKey::decode(&text("key", key)?)
        .map_err(|e| refused(e.to_string()))?;
    let signature = minisign_verify::Signature::decode(&text("signature", signature)?)
        .map_err(|e| refused(e.to_string()))?;
    key.verify(bytes, &signature, false)
        .map_err(|e| refused(e.to_string()))?;
    // Signed too, so only now to be trusted: `timestamp:…\tfile:…\tversion:…`.
    let signed = signature
        .trusted_comment()
        .split('\t')
        .find_map(|field| field.strip_prefix("version:"));
    match signed {
        Some(v) if Version::parse(v) == Some(version) => Ok(()),
        Some(v) => Err(refused(format!("it is signed as {v}"))),
        None => Err(refused("its signature names no version".to_string())),
    }
}

/// Where releases are looked for, and the key they must be signed with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub latest: String,
    pub key: String,
}

impl Source {
    /// slate's own releases. A build for the tests (the `fake-updates`
    /// feature) takes `SLATE_UPDATE_URL` and `SLATE_UPDATE_KEY` instead; any
    /// other ignores them, so nothing in the environment can stand in for
    /// the key.
    pub fn from_env() -> Self {
        let own = |name: &str, or: &str| match std::env::var(name) {
            Ok(value) if cfg!(feature = "fake-updates") => value,
            _ => or.to_string(),
        };
        Self {
            latest: own("SLATE_UPDATE_URL", LATEST),
            key: own("SLATE_UPDATE_KEY", PUBLIC_KEY),
        }
    }
}
