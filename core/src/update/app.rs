//! How the desktop app is updated, by how it was installed, and what a
//! restart for an update closes.

use std::path::Path;

use crate::platform::Os;

/// What this build of the app came in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Package {
    Deb,
    AppImage,
    /// The Windows installer.
    Nsis,
    /// A macOS `.app`.
    App,
    /// Nothing slate's releases have.
    Other,
}

/// What is known about the app that is running.
#[derive(Debug, Clone, Copy)]
pub struct AppBuild<'a> {
    /// Built by the release workflow, so the next release replaces it.
    pub released: bool,
    pub os: Os,
    pub package: Package,
    pub exe: &'a Path,
    /// An AppImage's own file.
    pub appimage: Option<&'a Path>,
    /// slate may write in the folder it is in. (macOS asks for a password
    /// when it may not.)
    pub writable: bool,
}

/// Whether slate may put a file in `dir`.
pub fn writable(dir: &Path) -> bool {
    tempfile::tempfile_in(dir).is_ok()
}

/// How the app gets its next version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppInstall {
    /// It installs it, when told to.
    Itself,
    /// The `.deb`: the system's package manager owns its files.
    Deb,
    /// Built from source.
    Built,
    /// It could, but not where it is.
    Stuck,
}

impl AppInstall {
    pub fn of(app: &AppBuild) -> Self {
        if !app.released {
            return Self::Built;
        }
        let movable = crate::launcher::target(app.os, app.exe, app.appimage).is_some();
        match (app.os, app.package) {
            (Os::Linux, Package::Deb) => Self::Deb,
            (Os::Linux, Package::AppImage) | (Os::Windows, Package::Nsis)
                if movable && app.writable =>
            {
                Self::Itself
            }
            (Os::Mac, _) if movable => Self::Itself,
            _ => Self::Stuck,
        }
    }

    /// How to update, for Settings and `slate update`.
    pub fn how(self) -> &'static str {
        match self {
            Self::Itself => {
                "slate installs a new version when you choose Restart to update, in its notice or in Settings → Updates. It never does so by itself."
            }
            Self::Deb => {
                "This slate came as a .deb, which belongs to your system: download the new one and install it the same way."
            }
            Self::Built => {
                "This slate was built from its source: get the new source and build it the same way, or download slate."
            }
            Self::Stuck => {
                "slate can't replace itself where it is. Put it in Applications (macOS) or in a folder of your own, or download the new version."
            }
        }
    }
}

/// What restarting for an update closes, for the user to agree to first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Closing {
    /// Agent runs that end with slate.
    pub runs: usize,
    /// Runs T3 Code goes on with, which slate stops following.
    pub followed: usize,
    /// Other slates the installer closes (Windows): agents' `slate mcp`.
    /// `None`: slate couldn't tell.
    pub others: Option<usize>,
}

impl Closing {
    /// What to say before restarting; `None`: nothing is lost.
    pub fn warning(&self) -> Option<String> {
        let some = |n: usize, one: &str, many: &str| match n {
            0 => None,
            1 => Some(one.to_string()),
            n => Some(many.replace("{n}", &n.to_string())),
        };
        let lines: Vec<String> = [
            some(
                self.runs,
                "An agent run is under way. Restarting stops it; Run goes on in the same session.",
                "{n} agent runs are under way. Restarting stops them; Run goes on in the same sessions.",
            ),
            some(
                self.followed,
                "A run in T3 Code goes on there, but slate stops following it.",
                "{n} runs in T3 Code go on there, but slate stops following them.",
            ),
            match self.others {
                None => Some("The installer closes every slate, also those agents use (slate mcp): an agent has no slate until you restart its session. slate couldn't see if there are any.".to_string()),
                Some(n) => some(
                    n,
                    "An agent is using slate (slate mcp), which the installer closes: it has no slate until you restart its session.",
                    "Agents have {n} slates in use (slate mcp), which the installer closes: they have no slate until you restart their sessions.",
                ),
            },
        ]
        .into_iter()
        .flatten()
        .collect();
        (!lines.is_empty()).then(|| lines.join(" "))
    }
}

/// How many slates run beside this one (`me`), from Windows' `tasklist /FI
/// "IMAGENAME eq slate.exe" /FO CSV /NH`. With none it prints a sentence in
/// the system's language, which has no quotes.
pub fn other_slates(tasklist: &str, me: u32) -> usize {
    tasklist
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"')?.split("\",\"").nth(1))
        .filter_map(|pid| pid.parse::<u32>().ok())
        .filter(|pid| *pid != me)
        .count()
}
