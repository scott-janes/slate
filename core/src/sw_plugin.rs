//! The sw plugin slate ships, and slate's own copy of it.
//!
//! The **bundle** is the plugin as built into slate: the repo's `plugin/`,
//! carried by the app as `Resources/plugin`. The **copy** is slate's copy of
//! it in the data root ([`crate::dirs::Dirs::sw_plugin_dir`]): the only path
//! ever registered with Claude Code or given to OpenCode, so a dev build and
//! an installed one name the same folder. [`SwPlugin::refresh`] keeps the
//! copy at the bundle's version, read from `.claude-plugin/plugin.json`.

use std::io;
use std::path::{Path, PathBuf};

/// The bundle (if slate found one) and where its copy lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwPlugin {
    bundle: Option<PathBuf>,
    copy: PathBuf,
}

/// What [`SwPlugin::refresh`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refreshed {
    /// There was no copy; it was made at the bundle's version.
    Made { version: String },
    /// The copy was already at the bundle's version.
    Kept { version: String },
    /// The copy was at another version (`from`, None when it had none) and
    /// was replaced whole.
    Replaced { from: Option<String>, to: String },
    /// slate has no bundle to copy from.
    NoBundle,
}

/// The `version` in `dir/.claude-plugin/plugin.json`, when there is one.
pub fn plugin_version(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(".claude-plugin/plugin.json")).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    json["version"].as_str().map(str::to_string)
}

impl SwPlugin {
    pub fn new(bundle: Option<PathBuf>, copy: PathBuf) -> Self {
        Self { bundle, copy }
    }

    /// The version slate carries: the bundle's, None without one.
    pub fn version(&self) -> Option<String> {
        self.bundle.as_deref().and_then(plugin_version)
    }

    /// The copy's folder (it may not exist yet).
    pub fn copy_dir(&self) -> &Path {
        &self.copy
    }

    /// The copy's `skills/` folder, when the copy has one.
    pub fn skills(&self) -> Option<PathBuf> {
        let skills = self.copy.join("skills");
        skills.is_dir().then_some(skills)
    }

    /// Makes the copy when it's missing and replaces it when its version
    /// differs from the bundle's; leaves it alone at the same version. A
    /// replacement is built beside the copy and swapped in, so a failed
    /// copy never leaves half a plugin where the copy was (a failed swap
    /// can leave none: the next refresh makes it again).
    pub fn refresh(&self) -> io::Result<Refreshed> {
        self.copy_bundle(false)
    }

    /// Replaces the copy with the bundle whatever their versions (Settings
    /// → Agents → Reinstall): skills edited without a version bump only
    /// reach Claude Code this way. Swapped in as [`SwPlugin::refresh`] does.
    pub fn reinstall(&self) -> io::Result<Refreshed> {
        self.copy_bundle(true)
    }

    /// Makes or replaces the copy from the bundle: at another version, or
    /// always when `always`.
    fn copy_bundle(&self, always: bool) -> io::Result<Refreshed> {
        let Some(bundle) = &self.bundle else {
            return Ok(Refreshed::NoBundle);
        };
        let to = plugin_version(bundle).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{} has no version in .claude-plugin/plugin.json",
                    bundle.display()
                ),
            )
        })?;
        let from = self.copy.exists().then(|| plugin_version(&self.copy));
        if !always && from.as_ref().and_then(Option::as_deref) == Some(to.as_str()) {
            return Ok(Refreshed::Kept { version: to });
        }
        let new = sibling(&self.copy, "new");
        let old = sibling(&self.copy, "old");
        remove_dir_if_there(&new)?;
        remove_dir_if_there(&old)?;
        copy_tree(bundle, &new)?;
        if self.copy.exists() {
            std::fs::rename(&self.copy, &old)?;
        }
        std::fs::rename(&new, &self.copy)?;
        remove_dir_if_there(&old)?;
        Ok(match from {
            None => Refreshed::Made { version: to },
            Some(from) => Refreshed::Replaced { from, to },
        })
    }
}

/// `<dir>.<suffix>`, beside `dir`.
fn sibling(dir: &Path, suffix: &str) -> PathBuf {
    let mut name = dir.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{suffix}"));
    dir.with_file_name(name)
}

fn remove_dir_if_there(dir: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Copies the folder `from` to `to` (made, with any parents), files and
/// folders alike, hidden ones included.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}
