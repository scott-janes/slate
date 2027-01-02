//! Syncing Spaces with their remotes (`Space::sync`): the one at a time rule
//! for each Space, the app's auto-sync for the Spaces in `[history]
//! auto_sync_spaces` (after a commit, at start, every [`AUTO_SYNC_EVERY`]),
//! what auto-sync says when it can't, and cloning a Space. Remotes are slow
//! or gone, so nothing here runs on the main thread or holds the windows'
//! or watchers' locks.

use super::*;
use slate_core::history::{HistoryError, ProjectPrivacy, SyncOutcome};

/// How often auto-sync looks at the remotes, besides at start and after
/// each commit.
const AUTO_SYNC_EVERY: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// The syncs under way and what auto-sync last said, by Space.
#[derive(Default)]
pub struct Syncs {
    /// Held while a Space syncs: a timer, a commit and `SPC g s` can ask at once.
    running: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    /// The problem each Space's auto-sync last reported.
    said: Mutex<HashMap<String, String>>,
}

impl Syncs {
    fn slot(&self, space: &str) -> Arc<Mutex<()>> {
        self.running
            .locked()
            .entry(space.to_string())
            .or_default()
            .clone()
    }

    /// Syncs `space` now, after any sync of it under way.
    pub fn sync(&self, config: &SpacesConfig, space: &str) -> CommandResult<SyncOutcome> {
        let slot = self.slot(space);
        let _one = slot.locked();
        let synced = with_space(config, space, |s| s.sync().map_err(message));
        if synced.is_ok() {
            self.said.locked().remove(space);
        }
        synced
    }

    /// Runs `work` while no sync of `space` does.
    pub(super) fn alone<T>(&self, space: &str, work: impl FnOnce() -> T) -> T {
        let slot = self.slot(space);
        let _one = slot.locked();
        work()
    }

    /// Auto-sync's turn for `space`: `None` when it has none (not asked for,
    /// no remote or upstream), else whether it worked and what to tell the
    /// user. An unreachable remote is normal and says nothing, as does a
    /// Page being edited that the remote changed too; any other
    /// problem is said once, until it changes or a sync works.
    pub fn auto(&self, config: &SpacesConfig, space: &str) -> Option<Result<(), Option<String>>> {
        let history = config.load_settings().ok()?.history;
        let spaces = config.load().ok()?;
        let at = spaces.get(Some(space)).ok()?;
        if !at.auto_syncs(&history) {
            return None;
        }
        let slot = self.slot(space);
        let _one = slot.locked();
        Some(match at.sync() {
            Ok(_) => {
                self.said.locked().remove(space);
                Ok(())
            }
            Err(e) => Err(self.news(space, &e)),
        })
    }

    /// `e` as a toast, unless it is one not to show (see [`Self::auto`]).
    fn news(&self, space: &str, e: &HistoryError) -> Option<String> {
        if e.is_unreachable() || e.is_passing() {
            return None;
        }
        let text = format!("Auto-sync {space}: {e}");
        let before = self.said.locked().insert(space.to_string(), text.clone());
        (before.as_ref() != Some(&text)).then_some(text)
    }
}

/// Commits what waits in `space` (`Space::commit_everything`), for a sync or
/// push the user asked for: now, whether auto-commit is on or not. Each Page
/// goes in as yours, Claude's or changed outside, as auto-commit has it; one
/// it hasn't heard of is yours when it is as `watcher` knows slate wrote it.
pub(super) fn commit_waiting(
    config: &SpacesConfig,
    history: &Mutex<AutoCommit>,
    watcher: Option<&Watcher>,
    space: &str,
) -> CommandResult<()> {
    let ready = with_space(config, space, |at| Ok(at.has_remote() && !at.is_merging()))?;
    if !ready {
        // The sync itself says why.
        return Ok(());
    }
    super::history::share_reviews(config, history, space)?;
    let presence = slate_core::presence::read_active(
        &config.presence_dir(),
        slate_core::presence::now_seconds(),
    );
    with_space(config, space, |at| {
        for flushed in history.locked().flush_space(at) {
            flushed.result.map_err(message)?;
        }
        at.commit_everything(|page| {
            if watcher.is_some_and(|w| w.is_own(page)) {
                By::You
            } else if super::history::claude_wrote(&presence, space, page) {
                By::Claude
            } else {
                By::Outside
            }
        })
        .map_err(message)?;
        Ok(())
    })
}

/// Auto-syncs `spaces` on a thread of its own.
pub(super) fn auto_sync_soon<R: tauri::Runtime>(app: &tauri::AppHandle<R>, spaces: Vec<String>) {
    if spaces.is_empty() {
        return;
    }
    let handle = app.clone();
    std::thread::spawn(move || auto_sync(&handle, &spaces));
}

/// Auto-syncs every Space now and then every [`AUTO_SYNC_EVERY`], on a
/// thread of its own, and has its reviews listed (`share_reviews`).
pub(super) fn auto_sync_forever<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;
    let handle = app.clone();
    std::thread::spawn(move || {
        loop {
            if let Ok(spaces) = handle.state::<State>().config.load() {
                let names: Vec<String> =
                    spaces.list().iter().map(|s| s.name().to_string()).collect();
                // What was reviewed before there was a remote, or by an
                // older slate, is listed too.
                let state = handle.state::<State>();
                state.reviewed.locked().extend(names.iter().cloned());
                auto_sync(&handle, &names);
            }
            std::thread::sleep(AUTO_SYNC_EVERY);
        }
    });
}

/// One round of auto-sync over `spaces`: the windows read a synced Space's
/// history again (its ahead/behind badge), and a problem is one toast.
fn auto_sync<R: tauri::Runtime>(handle: &tauri::AppHandle<R>, spaces: &[String]) {
    use tauri::{Emitter, Manager};
    let state = handle.state::<State>();
    for space in spaces {
        let Some(done) = state.syncs.auto(&state.config, space) else {
            continue;
        };
        let _ = handle.emit(HISTORY_EVENT, space);
        if let Err(Some(text)) = done {
            let event = crate::agent::AgentEvent::Notice { text, error: true };
            let _ = handle.emit(AGENT_EVENT, event);
        }
    }
}

/// Keeps `project` of the Space `name` on this computer (`on`), or shares it
/// again, while no sync of the Space runs; its projects after it.
pub fn set_project_private(
    config: &SpacesConfig,
    syncs: &Syncs,
    name: &str,
    project: &str,
    on: bool,
) -> CommandResult<Vec<ProjectPrivacy>> {
    with_space(config, name, |space| {
        syncs
            .alone(name, || match on {
                true => space.make_private(project),
                false => space.make_shared(project),
            })
            .and_then(|()| space.project_privacy())
            .map_err(message)
    })
}

/// Clones `url` into `folder` and adds it as the Space `name` (Settings'
/// "Clone a Space from a remote"). The name is checked first, so one that
/// can't be added doesn't leave a clone behind.
pub fn clone_space(
    config: &SpacesConfig,
    name: &str,
    folder: &std::path::Path,
    url: &str,
) -> CommandResult<Vec<SpaceInfo>> {
    config.check_new_space(name, folder).map_err(message)?;
    Space::clone_into(folder, url).map_err(message)?;
    add_space(config, name, &folder.display().to_string())
}
