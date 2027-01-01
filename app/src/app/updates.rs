//! Updating the app, with Tauri's updater: a quiet look for a newer release
//! at start and once a day, one asked for in Settings, and installing it
//! when the user says so, never before. What can't replace itself (a `.deb`,
//! a build from source: `slate_core::update::AppInstall`) is only told of a
//! new release. The rules and the words are slate-core's.
//!
//! Installing goes: what a restart closes is said first (`Closing`); the
//! download, whose signature the updater checks; every window saves its Page
//! ([`save_pages`]); then the app is replaced. On macOS and Linux slate then
//! restarts the way it quits (`setup.rs`' `RunEvent::Exit` ends the agent
//! runs and commits what waits). On Windows the updater starts the installer
//! and ends slate itself, so that is done just before ([`before_quit`]).

use std::sync::Condvar;
use std::time::{Duration, Instant};

use slate_core::runner::CommandRunner;
use slate_core::update::{AppBuild, AppInstall, Closing, Package, Source, Version, due};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use super::*;

/// Sent to every window when a newer slate is found: an [`UpdateView`]
/// (`UPDATE_EVENT` in `ui/src/lib/api.ts`).
const UPDATE_EVENT: &str = "update-found";
/// Asks every window to save its Page and answer with `pages_saved`: the
/// number of the asking (`SAVE_PAGES_EVENT` in `ui/src/lib/api.ts`).
const SAVE_PAGES_EVENT: &str = "save-pages";

/// How often the clock is looked at: a day is counted by it, so one slept
/// through counts too.
const TICK: Duration = Duration::from_secs(10 * 60);
/// How long the windows have to save.
const SAVING: Duration = Duration::from_secs(10);

/// A newer slate.
struct Found {
    version: Version,
    /// `None` when this release has no file for this computer.
    update: Option<Update>,
    /// Its download, kept if a restart had to be asked about after it.
    package: Option<Arc<Vec<u8>>>,
}

/// What the app knows about updates.
#[derive(Default)]
pub struct Updates {
    found: Mutex<Option<Found>>,
    installing: AtomicBool,
    saving: Mutex<Saving>,
    saved: Condvar,
}

/// The windows asked to save, still to answer, and what couldn't be saved.
#[derive(Default)]
struct Saving {
    asking: u64,
    waiting: BTreeSet<String>,
    unsaved: Vec<String>,
}

/// Updates as the UI shows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpdateView {
    /// The version that is running.
    pub current: String,
    /// A newer one, if one was found.
    pub newer: Option<String>,
    /// slate can install it (else [`Self::page`] is where to get it).
    pub installs: bool,
    /// How this slate is updated.
    pub how: &'static str,
    /// The newer release's page: what's new, and the downloads.
    pub page: String,
}

/// How this app gets its next version.
pub fn app_install() -> AppInstall {
    use tauri::utils::config::BundleType;
    let appimage = std::env::var_os("APPIMAGE")
        .filter(|i| !i.is_empty())
        .map(PathBuf::from);
    let exe = std::env::current_exe().unwrap_or_default();
    let place = appimage.as_deref().unwrap_or(&exe).parent();
    AppInstall::of(&AppBuild {
        // Set by the release workflow, for a tag's builds only.
        released: option_env!("SLATE_RELEASE") == Some("1"),
        os: slate_core::platform::Os::HERE,
        package: match tauri::utils::platform::bundle_type() {
            Some(BundleType::Deb) => Package::Deb,
            Some(BundleType::AppImage) => Package::AppImage,
            Some(BundleType::Nsis) => Package::Nsis,
            Some(BundleType::App) => Package::App,
            _ => Package::Other,
        },
        exe: &exe,
        appimage: appimage.as_deref(),
        writable: place.is_some_and(slate_core::update::writable),
    })
}

fn view(newer: Option<Version>, install: AppInstall, has_file: bool) -> UpdateView {
    UpdateView {
        current: Version::here().to_string(),
        newer: newer.map(|v| v.to_string()),
        installs: install == AppInstall::Itself && has_file,
        how: install.how(),
        page: newer.map_or_else(|| slate_core::update::RELEASES.to_string(), |v| v.page()),
    }
}

impl Updates {
    pub(super) fn view(&self) -> UpdateView {
        let (newer, has_file) = match &*self.found.locked() {
            Some(found) => (Some(found.version), found.update.is_some()),
            None => (None, false),
        };
        view(newer, app_install(), has_file)
    }

    /// Starts asking `windows` to save; the number to ask with.
    fn ask(&self, windows: impl IntoIterator<Item = String>) -> u64 {
        let mut saving = self.saving.locked();
        saving.asking += 1;
        saving.waiting = windows.into_iter().collect();
        saving.unsaved.clear();
        saving.asking
    }

    /// Window `label` answers asking `asking`: its Page is saved, or
    /// `unsaved` isn't.
    pub(super) fn answer(&self, label: &str, asking: u64, unsaved: Option<String>) {
        let mut saving = self.saving.locked();
        if saving.asking == asking && saving.waiting.remove(label) {
            saving.unsaved.extend(unsaved);
            self.saved.notify_all();
        }
    }

    /// Waits for the windows' answers. An error names what isn't saved.
    fn wait(&self, patience: Duration) -> CommandResult<()> {
        let until = Instant::now() + patience;
        let mut saving = self.saving.locked();
        while !saving.waiting.is_empty() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("a window didn't say its Page is saved".to_string());
            }
            saving = self
                .saved
                .wait_timeout(saving, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        match saving.unsaved.as_slice() {
            [] => Ok(()),
            pages => Err(format!(
                "{} has edits that aren't saved: see to those first",
                pages.join(", ")
            )),
        }
    }
}

/// Has every window save its Page.
fn save_pages(app: &AppHandle) -> CommandResult<()> {
    let state = app.state::<State>();
    let asking = state.updates.ask(app.webview_windows().into_keys());
    app.emit(SAVE_PAGES_EVENT, asking).map_err(message)?;
    state.updates.wait(SAVING)
}

/// Asks for the newest release: the version if it is newer than this one.
async fn look(app: &AppHandle) -> CommandResult<Option<Version>> {
    let source = Source::from_env();
    let endpoint = source.latest.parse().map_err(message)?;
    // A release with no file for this computer is an error of the updater's,
    // which doesn't say its version: noted here on the way.
    let listed = Arc::new(Mutex::new(None));
    let seen = listed.clone();
    let checked = app
        .updater_builder()
        .endpoints(vec![endpoint])
        .map_err(message)?
        .pubkey(source.key)
        .configure_client(|c| {
            c.connect_timeout(Duration::from_secs(20))
                .read_timeout(Duration::from_secs(60))
        })
        .version_comparator(move |_, release| {
            let version = Version::parse(&release.version.to_string());
            *seen.locked() = version;
            version.is_some_and(|v| v > Version::here())
        })
        .on_before_exit({
            let app = app.clone();
            move || before_quit(&app)
        })
        .build()
        .map_err(message)?
        .check()
        .await;
    let newer = listed.locked().filter(|v| *v > Version::here());
    let update = match checked {
        Ok(update) => update,
        Err(tauri_plugin_updater::Error::TargetsNotFound(_)) => None,
        Err(e) => return Err(message(e)),
    };
    let state = app.state::<State>();
    let mut found = state.updates.found.locked();
    let same = found.as_ref().map(|f| f.version) == newer;
    if !same || newer.is_none() {
        *found = newer.map(|version| Found {
            version,
            update,
            package: None,
        });
    }
    Ok(newer)
}

/// Looks at start and once a day while `[updates] check` is on. Only a newer
/// slate is ever said, once; not reaching GitHub goes to the log.
pub(super) fn look_forever(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let (mut last, mut told) = (None, None);
        loop {
            let state = app.state::<State>();
            let on = state.config.load_settings().is_ok_and(|s| s.updates.check);
            let now = slate_core::presence::now_seconds();
            if on && due(last, now) {
                last = Some(now);
                match tauri::async_runtime::block_on(look(&app)) {
                    Ok(newer) if newer.is_some() && newer != told => {
                        told = newer;
                        let _ = app.emit(UPDATE_EVENT, state.updates.view());
                    }
                    Ok(_) => {}
                    Err(e) => eprintln!("slate: couldn't look for an update: {e}"),
                }
            }
            std::thread::sleep(TICK);
        }
    });
}

/// Settings' Check for updates: errors are said.
pub(super) async fn check(app: &AppHandle) -> CommandResult<UpdateView> {
    look(app)
        .await
        .map_err(|e| format!("couldn't look for an update: {e}"))?;
    Ok(app.state::<State>().updates.view())
}

/// What restarting would close now.
fn closing(state: &State) -> Closing {
    let (runs, followed) = state.agents.under_way();
    Closing {
        runs,
        followed,
        others: if cfg!(windows) {
            other_slates()
        } else {
            // A program that is running keeps its old file.
            Some(0)
        },
    }
}

/// The other processes of this program, as Windows lists them. Its
/// installer closes them, since it can't replace a program in use.
fn other_slates() -> Option<usize> {
    let exe = std::env::current_exe().ok()?;
    let named = format!("IMAGENAME eq {}", exe.file_name()?.to_string_lossy());
    let ran = slate_core::runner::SystemRunner::default()
        .run(
            "tasklist",
            &["/FI", &named, "/FO", "CSV", "/NH"],
            &std::env::temp_dir(),
        )
        .ok()?;
    ran.ok()
        .then(|| slate_core::update::other_slates(&ran.stdout, std::process::id()))
}

/// Restart to update. `Ok(Some(…))`: nothing was done, since the restart
/// would close what it says; `anyway` goes on. When it works slate is gone
/// before this returns.
pub(super) async fn install(app: &AppHandle, anyway: bool) -> CommandResult<Option<String>> {
    let updates = &app.state::<State>().updates;
    if updates.installing.swap(true, Ordering::SeqCst) {
        return Err("slate is updating already".to_string());
    }
    let done = install_found(app, anyway).await;
    updates.installing.store(false, Ordering::SeqCst);
    done
}

async fn install_found(app: &AppHandle, anyway: bool) -> CommandResult<Option<String>> {
    let state = app.state::<State>();
    let warning = || match anyway {
        true => None,
        false => closing(&state).warning(),
    };
    if app_install() != AppInstall::Itself {
        return Err(app_install().how().to_string());
    }
    let (update, package) = match &*state.updates.found.locked() {
        Some(Found {
            update: Some(update),
            package,
            ..
        }) => (update.clone(), package.clone()),
        _ => return Err("there is no newer slate to install".to_string()),
    };
    if let Some(warning) = warning() {
        return Ok(Some(warning));
    }
    let package = match package {
        Some(package) => package,
        None => {
            let bytes = update
                .download(|_, _| {}, || {})
                .await
                .map_err(|e| format!("couldn't download slate {}: {e}", update.version))?;
            let bytes = Arc::new(bytes);
            if let Some(found) = &mut *state.updates.found.locked() {
                found.package = Some(bytes.clone());
            }
            bytes
        }
    };
    // A run may have started during the download.
    if let Some(warning) = warning() {
        return Ok(Some(warning));
    }
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        save_pages(&handle)?;
        // On Windows slate ends in here, after `before_quit`.
        let installed = update.install(&*package);
        if let Err(e) = installed {
            handle
                .state::<State>()
                .quitting
                .store(false, Ordering::Relaxed);
            return Err(format!("couldn't install slate {}: {e}", update.version));
        }
        // What was typed meanwhile.
        save_pages(&handle).map_err(|e| {
            format!(
                "slate {} is installed and starts the next time you open slate: {e}",
                update.version
            )
        })?;
        handle.restart()
    })
    .await
    .map_err(message)?
}

/// Everything quitting does (`setup.rs`), for the updater on Windows, which
/// ends slate without it.
fn before_quit(app: &AppHandle) {
    let state = app.state::<State>();
    state.quitting.store(true, Ordering::Relaxed);
    super::writes::finish_writing(&state);
    state.agents.stop_all();
    commit_due(app, true);
    app.cleanup_before_exit();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_offers_to_install_only_what_slate_can() {
        let newer = Version::parse("99.0.0");

        let offered = view(newer, AppInstall::Itself, true);
        assert_eq!(offered.newer.as_deref(), Some("99.0.0"));
        assert_eq!(offered.current, env!("CARGO_PKG_VERSION"));
        assert!(offered.installs);
        assert_eq!(
            offered.page,
            "https://github.com/scott-janes/slate/releases/tag/v99.0.0"
        );
        assert!(!view(newer, AppInstall::Itself, false).installs);
        assert!(!view(newer, AppInstall::Deb, true).installs);
        assert_eq!(
            view(None, AppInstall::Itself, false).page,
            "https://github.com/scott-janes/slate/releases"
        );
    }

    #[test]
    fn a_test_build_never_replaces_itself() {
        assert_eq!(app_install(), AppInstall::Built);
    }

    #[test]
    fn every_window_answers_before_the_update_goes_on() {
        let updates = Arc::new(Updates::default());
        let windows = || ["main".to_string(), "space-1".to_string()];
        let asking = updates.ask(windows());
        let answers = updates.clone();
        let other = std::thread::spawn(move || {
            // An answer to an earlier asking doesn't count.
            answers.answer("main", asking - 1, Some("old.md".to_string()));
            answers.answer("main", asking, None);
            answers.answer("space-1", asking, None);
        });
        assert_eq!(updates.wait(Duration::from_secs(10)), Ok(()));
        other.join().unwrap();

        let asking = updates.ask(windows());
        updates.answer("main", asking, Some("a.md".to_string()));
        updates.answer("space-1", asking, None);
        assert_eq!(
            updates.wait(Duration::ZERO).unwrap_err(),
            "a.md has edits that aren't saved: see to those first"
        );

        updates.ask(windows());
        assert!(updates.wait(Duration::from_millis(10)).is_err());
    }
}
