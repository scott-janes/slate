//! The desktop app: Tauri v2 windows, one Space each. Each command is a
//! thin call into slate-core on the calling window's Space; the UI
//! (`app/ui`) calls them by name through `invoke`. Each configured Space has
//! one watcher (`SpaceWatchers`), told of slate's own writes; its batches go
//! to every window as `space-changes` and, the outside ones only, to the
//! window showing that Space as `page-changes` (see `route`). The windows, their Spaces
//! and open Pages are saved as the session whenever they change, and
//! restored on start (see `slate_core::session`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use serde::Serialize;
use slate_core::agents::{AgentKind, AgentSession, AgentsSettings, RunMode, SessionUse};
use slate_core::board::{BoardFilter, PageBoard, Plan, RecentPage, SpaceToday};
use slate_core::capture::Capture;
use slate_core::cards::{Card, CardEdit, OpenCounts};
use slate_core::clock::Clock;
use slate_core::filing::{Project, Unfiled};
use slate_core::git::GitState;
use slate_core::grill::Question;
use slate_core::history::{AutoCommit, By, Commit, CommitDiff, LineBlame, LogEntry};
use slate_core::insights::{DEFAULT_STALE_DAYS, Insights, InsightsQuery, WeeklyReview};
use slate_core::links::{Link, RandomUids};
use slate_core::notify::{FinishedRun, Notification, Notifier};
use slate_core::page_cards::{PageCard, PageEdit};
use slate_core::pages::{Author, PageError};
use slate_core::pipeline::{Pipeline, StackTicket};
use slate_core::repo_status::RepoStatus;
use slate_core::review::{Review, ReviewDiff, ReviewEntry, Uncommitted};
use slate_core::search::{SearchIndex, SearchResults};
use slate_core::session::{AppMode, Session, SessionWindow};
use slate_core::settings::Settings;
use slate_core::spaces::{McpAccess, Space, Spaces, SpacesConfig};
use slate_core::templates::{NewPage, TemplateSource};
use slate_core::todos::TodoList;
use slate_core::watcher::{Change, Origin, Timing, Watcher};
use slate_core::wiki::{Backlink, LinksGraph};

/// The event each batch of outside changes is sent on (`PAGE_CHANGES_EVENT`
/// in `ui/src/lib/api.ts`).
const PAGE_CHANGES: &str = "page-changes";

/// The event every window gets each batch of changes in any Space on,
/// slate's own marked `own` (`SPACE_CHANGES_EVENT` in `ui/src/lib/api.ts`),
/// for Today across Spaces.
const SPACE_CHANGES: &str = "space-changes";

/// The event a window is told to open a Page on when a `slate://` link
/// for its Space is followed (`OPEN_LINK_EVENT` in `ui/src/lib/api.ts`).
const OPEN_LINK: &str = "open-link";

/// The event agent runs are reported on (`AGENT_EVENT` in `ui/src/lib/api.ts`).
const AGENT_EVENT: &str = "agent-event";

/// The event a window opens quick capture on (`QUICK_CAPTURE_EVENT` in
/// `ui/src/lib/api.ts`), when the system-wide shortcut is pressed.
const QUICK_CAPTURE: &str = "quick-capture";
/// The event every window gets when slate committed in a Space: the
/// Space's name (`HISTORY_EVENT` in `ui/src/lib/api.ts`).
const HISTORY_EVENT: &str = "history-changed";
/// Sent to every window while the semantic model downloads: `[bytes so far, of]`.
const SEMANTIC_PROGRESS_EVENT: &str = "semantic-progress";

/// The window `tauri.conf.json` opens.
const MAIN_WINDOW: &str = "main";

/// What the app keeps between commands.
struct State {
    config: SpacesConfig,
    clock: Arc<dyn Clock>,
    fonts: OnceLock<Vec<String>>,
    windows: Mutex<Windows>,
    /// One watcher per Space (see `SpaceWatchers`). Locks are always taken
    /// windows first, then watchers.
    watchers: Mutex<SpaceWatchers>,
    /// Each Space's links graph, for backlinks (see `SpaceLinks`).
    links: SpaceLinks,
    /// Each Space's full-text index (see `SpaceSearch`).
    search: SpaceSearch,
    /// Semantic search: the embedder and each Space's vectors.
    semantic: crate::semantic::SpaceSemantic,
    /// Set once the app is quitting: closing windows then leaves the session alone.
    quitting: AtomicBool,
    /// The agent runs (see `crate::agent`), shared by every window.
    agents: crate::agent::AgentRuns,
    agent_env: AgentEnv,
    /// What Awaiting you held last, and which runs were told about.
    notifier: Mutex<Notifier>,
    /// Each shown notification's id → the link its click opens.
    notified: Mutex<HashMap<i32, String>>,
    /// The system-wide quick-capture shortcut registered now.
    capture_shortcut: Mutex<Option<String>>,
    /// Pages waiting for their quiet period before slate commits them
    /// (see `slate_core::history::AutoCommit`), fed by the watchers.
    history: Mutex<AutoCommit>,
    /// Tickets' repo status, kept a short while (see `crate::repo`).
    repo_status: crate::repo::RepoStatusCache,
}

impl State {
    /// The installed font families, read from the OS once.
    fn fonts(&self) -> &[String] {
        self.fonts.get_or_init(installed_fonts)
    }

    /// The Space shown in window `label`.
    fn space_of(&self, label: &str) -> CommandResult<String> {
        self.windows
            .lock()
            .unwrap()
            .space_of(label)
            .map(str::to_string)
            .ok_or_else(|| format!("window `{label}` has no Space"))
    }

    /// Saves the windows as the session, holding the windows' lock from
    /// the snapshot to the write so an older snapshot can't land last.
    fn save_session(&self) {
        let windows = self.windows.lock().unwrap();
        if let Err(e) = self.config.save_session(&windows.session()) {
            eprintln!("slate: {e}");
        }
    }
}

/// The open windows: each one's Space and open Page, in the order they
/// opened. The session is this, saved.
#[derive(Debug, Default)]
pub struct Windows {
    open: Vec<(String, SessionWindow)>,
    opened: usize,
}

impl Windows {
    /// Records window `label` showing `space`, with `page` open.
    pub fn open(&mut self, label: &str, space: &str, page: Option<String>) {
        self.opened += 1;
        self.open.retain(|(l, _)| l != label);
        self.open.push((
            label.to_string(),
            SessionWindow {
                space: space.to_string(),
                page,
                mode: None,
            },
        ));
    }

    /// Window `label`'s app mode (WRITE unless set).
    pub fn mode_of(&self, label: &str) -> AppMode {
        self.get(label).and_then(|w| w.mode).unwrap_or_default()
    }

    /// Window `label` now shows `mode`; WRITE, the default, is left out of the session.
    pub fn set_mode(&mut self, label: &str, mode: AppMode) {
        if let Some(w) = self.get_mut(label) {
            w.mode = (mode != AppMode::Write).then_some(mode);
        }
    }

    /// A label no window has had yet.
    pub fn new_label(&self) -> String {
        let mut n = self.opened + 1;
        loop {
            let label = format!("space-{n}");
            if !self.open.iter().any(|(l, _)| *l == label) {
                return label;
            }
            n += 1;
        }
    }

    pub fn space_of(&self, label: &str) -> Option<&str> {
        self.get(label).map(|w| w.space.as_str())
    }

    pub fn page_of(&self, label: &str) -> Option<&str> {
        self.get(label).and_then(|w| w.page.as_deref())
    }

    /// The window that opened first, if any is open.
    pub fn first(&self) -> Option<&str> {
        self.open.first().map(|(l, _)| l.as_str())
    }

    /// The window showing `space`, if any.
    pub fn showing(&self, space: &str) -> Option<&str> {
        self.open
            .iter()
            .find(|(_, w)| w.space == space)
            .map(|(l, _)| l.as_str())
    }

    /// Window `label` now shows `space`, with no Page open, unless another
    /// window shows it already: then that window's label is returned and
    /// nothing changes.
    pub fn switch(&mut self, label: &str, space: &str) -> Option<String> {
        if let Some(other) = self.showing(space).filter(|l| *l != label) {
            return Some(other.to_string());
        }
        if let Some(w) = self.get_mut(label) {
            w.space = space.to_string();
            w.page = None;
        }
        None
    }

    /// Window `label`'s Space, which must be `space`: a command the UI sent
    /// for the Space it showed before a switch is refused.
    pub fn space_checked(&self, label: &str, space: &str) -> CommandResult<&str> {
        match self.space_of(label) {
            Some(shown) if shown == space => Ok(shown),
            Some(shown) => Err(format!(
                "this window shows Space `{shown}` now, not `{space}`"
            )),
            None => Err(format!("window `{label}` has no Space")),
        }
    }

    pub fn set_page(&mut self, label: &str, page: Option<String>) {
        if let Some(w) = self.get_mut(label) {
            w.page = page;
        }
    }

    /// Forgets a closed window, unless it is the last one: closing the
    /// last window ends the session, which reopens as it was.
    pub fn close(&mut self, label: &str) {
        if self.open.len() > 1 {
            self.open.retain(|(l, _)| l != label);
        }
    }

    pub fn session(&self) -> Session {
        Session {
            windows: self.open.iter().map(|(_, w)| w.clone()).collect(),
        }
    }

    fn get(&self, label: &str) -> Option<&SessionWindow> {
        self.open.iter().find(|(l, _)| l == label).map(|(_, w)| w)
    }

    fn get_mut(&mut self, label: &str) -> Option<&mut SessionWindow> {
        self.open
            .iter_mut()
            .find(|(l, _)| l == label)
            .map(|(_, w)| w)
    }
}

/// A window's Space as the file tree shows it.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct SpaceView {
    pub name: String,
    /// The Space's folder.
    pub path: PathBuf,
    /// Whether the folder is there; if not, the UI offers to create it.
    pub exists: bool,
    pub pages: Vec<String>,
    /// Every folder, empty ones included (the sidebar shows them).
    pub folders: Vec<String>,
    /// The Page to open: the one the window had open last session.
    pub page: Option<String>,
    /// The window's app mode (kept in the session).
    pub mode: AppMode,
}

/// A configured Space, for the switcher and Settings.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct SpaceInfo {
    pub name: String,
    pub path: PathBuf,
    pub default: bool,
    pub mcp: McpAccess,
    pub exists: bool,
}

/// The settings with what the Settings screen needs to show them.
#[derive(Debug, Serialize)]
pub struct SettingsView {
    pub settings: Settings,
    /// The installed font families, sorted.
    pub fonts: Vec<String>,
    /// The font in use: the chosen one if installed, else the default.
    pub font: String,
    /// The font used when none is chosen.
    pub default_font: String,
    /// The keybindings' defaults, for the Keybindings screen's resets.
    pub default_keys: slate_core::settings::Keys,
    /// Every setting as slate ships it, for Settings' "Reset to defaults".
    pub defaults: Settings,
    /// Every leader action, in order: its name, label and default keys.
    pub leader_actions: Vec<LeaderActionView>,
    /// Names for the first keys of multi-key leader bindings.
    pub leader_groups: Vec<LeaderGroupView>,
    /// The shortcuts no global shortcut may take, and what each does.
    pub reserved_shortcuts: Vec<ReservedShortcut>,
}

/// A leader action as the UI lists it (slate-core `LeaderAction`).
#[derive(Debug, Serialize)]
pub struct LeaderActionView {
    pub name: &'static str,
    pub label: &'static str,
    /// Its default keys after the leader.
    pub keys: &'static str,
}

#[derive(Debug, Serialize)]
pub struct LeaderGroupView {
    pub prefix: &'static str,
    pub label: &'static str,
}

#[derive(Debug, Serialize)]
pub struct ReservedShortcut {
    pub shortcut: &'static str,
    pub what: &'static str,
}

/// A task line after the preview ticked or unticked it.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ToggledTask {
    /// The box is now ticked.
    pub done: bool,
    /// The Page's whole text as written, for the editor to show.
    pub text: String,
}

/// A batch of outside changes in one Space, as sent to the UI.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PageChanges {
    pub space: String,
    pub changes: Vec<Change>,
}

type CommandResult<T> = Result<T, String>;

fn message<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn load(config: &SpacesConfig) -> CommandResult<Spaces> {
    config.load().map_err(message)
}

fn with_space<T>(
    config: &SpacesConfig,
    name: &str,
    f: impl FnOnce(&Space) -> CommandResult<T>,
) -> CommandResult<T> {
    let spaces = load(config)?;
    f(spaces.get(Some(name)).map_err(message)?)
}

/// The Space `name` and its Pages (none if its folder is missing), for a
/// window with `page` open in `mode`.
pub fn space(
    config: &SpacesConfig,
    name: &str,
    page: Option<&str>,
    mode: AppMode,
) -> CommandResult<SpaceView> {
    with_space(config, name, |space| {
        let exists = space.exists();
        Ok(SpaceView {
            name: space.name().to_string(),
            path: space.path().to_path_buf(),
            exists,
            pages: if exists {
                space.pages().map_err(message)?
            } else {
                Vec::new()
            },
            folders: if exists {
                space.folders().map_err(message)?
            } else {
                Vec::new()
            },
            page: page.map(str::to_string),
            mode,
        })
    })
}

pub fn spaces(config: &SpacesConfig) -> CommandResult<Vec<SpaceInfo>> {
    Ok(infos(&load(config)?))
}

fn infos(spaces: &Spaces) -> Vec<SpaceInfo> {
    spaces
        .list()
        .iter()
        .map(|s| SpaceInfo {
            name: s.name().to_string(),
            path: s.path().to_path_buf(),
            default: s.is_default(),
            mcp: s.mcp_access(),
            exists: s.exists(),
        })
        .collect()
}

/// Adds the folder `path` as the Space `name`, saved to the config.
pub fn add_space(config: &SpacesConfig, name: &str, path: &str) -> CommandResult<Vec<SpaceInfo>> {
    let spaces = config
        .add_space(name, std::path::Path::new(path))
        .map_err(message)?;
    Ok(infos(&spaces))
}

/// Creates the Space `name`'s folder and `git init`s it.
pub fn create_space(config: &SpacesConfig, name: &str) -> CommandResult<()> {
    with_space(config, name, |space| space.create().map_err(message))
}

pub fn set_mcp_access(
    config: &SpacesConfig,
    name: &str,
    access: McpAccess,
) -> CommandResult<Vec<SpaceInfo>> {
    Ok(infos(
        &config.set_mcp_access(name, access).map_err(message)?,
    ))
}

/// Watches the Space `name` (creating its cache folder), calling `send`
/// with each batch of changed Pages: slate's own writes (told to the
/// watcher through `WindowSpace`) marked `own`, the rest `outside`.
pub fn watch(
    config: &SpacesConfig,
    name: &str,
    timing: Arc<dyn Timing>,
    send: impl Fn(PageChanges) + Send + 'static,
) -> CommandResult<Watcher> {
    with_space(config, name, |space| {
        config.cache_dir(space).map_err(message)?;
        let name = space.name().to_string();
        Watcher::start(
            space,
            slate_core::watcher::DEBOUNCE,
            timing,
            move |changes| {
                send(PageChanges {
                    space: name.clone(),
                    changes,
                })
            },
        )
        .map_err(message)
    })
}

/// Where one Space's batch of changes goes.
#[derive(Debug, PartialEq, Eq)]
pub struct Routed {
    /// To every window as `space-changes` (TODAY spans Spaces): all of them.
    pub everyone: PageChanges,
    /// To the window showing the Space as `page-changes`: its outside
    /// changes only (slate's own writes are already on screen).
    pub showing: Option<(String, PageChanges)>,
}

/// Routes a batch of changes in one Space to the windows.
pub fn route(windows: &Windows, batch: PageChanges) -> Routed {
    let outside: Vec<Change> = batch
        .changes
        .iter()
        .filter(|c| c.origin == Origin::Outside)
        .cloned()
        .collect();
    let showing = windows
        .showing(&batch.space)
        .filter(|_| !outside.is_empty())
        .map(|label| {
            (
                label.to_string(),
                PageChanges {
                    space: batch.space.clone(),
                    changes: outside,
                },
            )
        });
    Routed {
        everyone: batch,
        showing,
    }
}

/// One watcher per Space, shared by every window: each window's commands
/// tell it of their writes, and its batches are [`route`]d to the windows.
/// Every configured Space whose folder exists is watched, whether or not a
/// window shows it, because TODAY in any window lists every Space; a
/// watcher goes when its Space leaves the config or its folder goes.
#[derive(Default)]
pub struct SpaceWatchers(HashMap<String, Watcher>);

impl SpaceWatchers {
    /// Starts a watcher (with `start`) for each of `spaces` whose folder
    /// exists and isn't watched yet, and drops the others. A Space whose
    /// watcher starts or goes has its links graph forgotten: changes made
    /// while it was unwatched were never followed, so it is built afresh.
    pub fn sync(
        &mut self,
        spaces: &Spaces,
        start: &mut impl FnMut(&str) -> CommandResult<Watcher>,
        links: &SpaceLinks,
    ) {
        let wanted: Vec<&str> = spaces
            .list()
            .iter()
            .filter(|s| s.exists())
            .map(|s| s.name())
            .collect();
        self.0.retain(|name, _| {
            let keep = wanted.contains(&name.as_str());
            if !keep {
                links.forget(name);
            }
            keep
        });
        for name in wanted {
            if self.0.contains_key(name) {
                continue;
            }
            links.forget(name);
            match start(name) {
                Ok(watcher) => {
                    self.0.insert(name.to_string(), watcher);
                }
                // The app still works; it just won't see changes there.
                Err(e) => eprintln!("slate: not watching `{name}` for changes: {e}"),
            }
        }
    }

    pub fn get(&self, space: &str) -> Option<&Watcher> {
        self.0.get(space)
    }

    /// The watched Spaces' names, sorted.
    pub fn watched(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.0.keys().map(String::as_str).collect();
        names.sort();
        names
    }
}

/// Each Space's links graph (slate-core `LinksGraph`), built the first
/// time its backlinks are asked for and then kept current from the Space
/// watcher's batches, slate's own writes included.
#[derive(Default)]
pub struct SpaceLinks(Mutex<HashMap<String, LinksGraph>>);

impl SpaceLinks {
    /// The Pages linking to the Page at `path` in Space `space`.
    pub fn backlinks(
        &self,
        config: &SpacesConfig,
        space: &str,
        path: &str,
    ) -> CommandResult<Vec<Backlink>> {
        let mut graphs = self.0.lock().unwrap();
        if !graphs.contains_key(space) {
            let graph = with_space(config, space, |s| LinksGraph::build(s).map_err(message))?;
            graphs.insert(space.to_string(), graph);
        }
        Ok(graphs[space].backlinks(path))
    }

    /// Drops Space `space`'s graph; the next backlinks call builds it again.
    pub fn forget(&self, space: &str) {
        self.0.lock().unwrap().remove(space);
    }

    /// Follows a batch of changes in one Space (nothing until its graph is built).
    pub fn follow(&self, config: &SpacesConfig, batch: &PageChanges) {
        let mut graphs = self.0.lock().unwrap();
        if let Some(graph) = graphs.get_mut(&batch.space) {
            let _ = with_space(config, &batch.space, |s| {
                graph.update(s, &batch.changes);
                Ok(())
            });
        }
    }
}

/// Each Space's full-text index (slate-core `SearchIndex`, in the Space's
/// cache folder), opened the first time it is searched or warmed (when its
/// watcher starts) and then kept current from the watcher's batches. Each
/// Space's index has its own lock, so building one (a first open over many
/// Pages) holds up only that Space, and a batch arriving meanwhile waits
/// for it rather than being lost.
#[derive(Default)]
pub struct SpaceSearch(Mutex<HashMap<String, Arc<Mutex<Option<SearchIndex>>>>>);

impl SpaceSearch {
    fn slot(&self, space: &str) -> Arc<Mutex<Option<SearchIndex>>> {
        self.0
            .lock()
            .unwrap()
            .entry(space.to_string())
            .or_default()
            .clone()
    }

    /// The Pages of Space `space` matching `query`, best first.
    pub fn search(
        &self,
        config: &SpacesConfig,
        space: &str,
        query: &str,
        limit: usize,
    ) -> CommandResult<SearchResults> {
        let slot = self.slot(space);
        let mut index = slot.lock().unwrap();
        if index.is_none() {
            *index = Some(with_space(config, space, |s| {
                SearchIndex::open(config, s).map_err(message)
            })?);
        }
        index
            .as_ref()
            .expect("opened above")
            .search(query, limit)
            .map_err(message)
    }

    /// Opens Space `space`'s index (building or catching it up) if it isn't open.
    pub fn warm(&self, config: &SpacesConfig, space: &str) -> CommandResult<()> {
        self.search(config, space, "", 1).map(|_| ())
    }

    /// Closes Space `space`'s index; the next search opens it again.
    pub fn forget(&self, space: &str) {
        self.0.lock().unwrap().remove(space);
    }

    /// Follows a batch of changes in one Space (nothing until its index is open).
    pub fn follow(&self, config: &SpacesConfig, batch: &PageChanges) {
        let Some(slot) = self.0.lock().unwrap().get(&batch.space).cloned() else {
            return;
        };
        let mut index = slot.lock().unwrap();
        if let Some(index) = index.as_mut() {
            let updated = with_space(config, &batch.space, |s| {
                index.update(s, &batch.changes).map_err(message)
            });
            if let Err(e) = updated {
                eprintln!("slate: search index of `{}` not updated: {e}", batch.space);
            }
        }
    }
}

/// A template as the "New from template" picker lists it.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct TemplateView {
    pub name: String,
    /// `built-in` or `space`.
    pub source: &'static str,
    /// A Space template's Page.
    pub path: Option<String>,
    pub text: String,
}

/// What became of a save.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Saved {
    Saved,
    /// The Page changed on disk since the text the save was based on, so
    /// nothing was written: `disk` is its text now.
    Changed {
        disk: String,
    },
}

/// A window's Space as its commands act on it: the config, the Space's
/// name, and the window's watcher (told of slate's own writes, so they
/// don't come back as outside changes).
pub struct WindowSpace<'a> {
    config: &'a SpacesConfig,
    space: &'a str,
    watcher: Option<&'a Watcher>,
}

impl<'a> WindowSpace<'a> {
    pub fn new(config: &'a SpacesConfig, space: &'a str, watcher: Option<&'a Watcher>) -> Self {
        Self {
            config,
            space,
            watcher,
        }
    }

    fn with<T>(&self, f: impl FnOnce(&Space) -> CommandResult<T>) -> CommandResult<T> {
        with_space(self.config, self.space, f)
    }

    fn wrote(&self, written: &slate_core::pages::Written) {
        if let Some(watcher) = self.watcher {
            watcher.wrote(written);
        }
    }

    pub fn read_page(&self, path: &str) -> CommandResult<String> {
        self.with(|space| Ok(space.read(path).map_err(message)?.text().to_string()))
    }

    /// Writes `text` as the Page at `path`, unless the disk no longer
    /// reads `base`, the text it was made from (see `Saved::Changed`).
    pub fn save_page(&self, path: &str, base: &str, text: &str) -> CommandResult<Saved> {
        self.with(
            |space| match space.write_over(path, base, text, Author::User) {
                Ok(written) => {
                    self.wrote(&written);
                    Ok(Saved::Saved)
                }
                Err(PageError::ChangedOnDisk { disk, .. }) => Ok(Saved::Changed { disk }),
                Err(e) => Err(e.to_string()),
            },
        )
    }

    /// Makes a new, empty Page at `path` (never over one that is there).
    pub fn create_page(&self, path: &str) -> CommandResult<()> {
        self.with(|space| {
            let written = space.create_page(path, "", Author::User).map_err(message)?;
            self.wrote(&written);
            Ok(())
        })
    }

    /// Renames or moves the Page at `from` to `to` (never over a Page); its
    /// pin follows it.
    pub fn move_page(&self, from: &str, to: &str) -> CommandResult<()> {
        self.with(|space| {
            let moved = self
                .config
                .move_page(space, from, to, Author::User)
                .map_err(message)?;
            self.wrote(&moved.written);
            if let Some(watcher) = self.watcher {
                // `from` may be a UID or link: the watcher knows the Page by its path.
                watcher.removed(moved.from.as_str());
            }
            Ok(())
        })
    }

    /// The Space's Harpoon pins, in order.
    pub fn pins(&self) -> CommandResult<Vec<String>> {
        self.with(|space| self.config.pins(space).map_err(message))
    }

    /// Pins the Page at `path` after the others (at most four).
    pub fn pin_page(&self, path: &str) -> CommandResult<Vec<String>> {
        self.with(|space| self.config.pin(space, path).map_err(message))
    }

    /// Replaces the Space's pins (reordered or some removed).
    pub fn set_pins(&self, pins: &[String]) -> CommandResult<Vec<String>> {
        self.with(|space| self.config.set_pins(space, pins).map_err(message))
    }

    /// Deletes the Page at `path`, keeping a copy in the Space's cache
    /// folder (`trash/`) first; returns where the copy is.
    pub fn delete_page(&self, path: &str, at: DateTime) -> CommandResult<PathBuf> {
        self.with(|space| {
            let trashed = self.config.trash_page(space, path, at).map_err(message)?;
            if let Some(watcher) = self.watcher {
                watcher.removed(trashed.path.as_str());
            }
            Ok(trashed.copy)
        })
    }

    pub fn create_folder(&self, path: &str) -> CommandResult<()> {
        self.with(|space| space.create_folder(path).map_err(message))
    }

    /// Ticks or unticks the task on 1-based `line` of the Page at `path`,
    /// which must still read `expected` (Cards get their Done date).
    pub fn toggle_task(
        &self,
        path: &str,
        line: usize,
        expected: &str,
        today: Date,
    ) -> CommandResult<ToggledTask> {
        self.with(|space| {
            let toggled = space
                .toggle_task(path, line, expected, Author::User, today)
                .map_err(message)?;
            self.wrote(&toggled.written);
            Ok(ToggledTask {
                done: toggled.done,
                text: toggled.text,
            })
        })
    }

    /// Keeps `text`, the side of a conflict on `path` about to be dropped,
    /// in the Space's cache folder; returns where.
    pub fn keep_conflict(&self, path: &str, text: &str, at: DateTime) -> CommandResult<PathBuf> {
        self.with(|space| {
            self.config
                .keep_conflict(space, path, text, at)
                .map_err(message)
        })
    }

    /// The Space's git branch and uncommitted Pages; `None` when it isn't
    /// a git repository.
    pub fn git_state(&self) -> CommandResult<Option<GitState>> {
        self.with(|space| Ok(space.git_state()))
    }
}

/// What REVIEW and History need to know of the Space's repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HistoryInfo {
    /// The Space's folder is in a git repository (else `git init` is offered).
    pub repo: bool,
    /// The repository has a remote (Push is shown only then).
    pub remote: bool,
    /// slate commits this Space (`[history] off` doesn't name it).
    pub auto_commit: bool,
}

/// History and REVIEW: thin calls into `slate_core::history` and
/// `slate_core::review`. `uncommitted` is the outside changes the app's
/// auto-commit holds for the Space (see `uncommitted`).
impl WindowSpace<'_> {
    pub fn history_info(&self) -> CommandResult<HistoryInfo> {
        let settings = self.config.load_settings().map_err(message)?;
        self.with(|space| {
            Ok(HistoryInfo {
                repo: space.is_repo(),
                remote: space.has_remote(),
                auto_commit: settings.history.auto_commit(space.name()),
            })
        })
    }

    /// `git init` in the Space's folder.
    pub fn git_init(&self) -> CommandResult<()> {
        self.with(|space| space.create().map_err(message))
    }

    pub fn page_history(&self, path: &str) -> CommandResult<Vec<Commit>> {
        self.with(|space| space.page_history(path, 100).map_err(message))
    }

    pub fn space_history(&self) -> CommandResult<Vec<LogEntry>> {
        self.with(|space| space.space_history(200).map_err(message))
    }

    pub fn commit_diff(&self, path: &str, hash: &str) -> CommandResult<CommitDiff> {
        self.with(|space| space.commit_diff(path, hash).map_err(message))
    }

    /// The Page's text at its last commit (null: not committed), for the
    /// editor's gutter marks.
    pub fn page_head(&self, path: &str) -> CommandResult<Option<String>> {
        self.with(|space| {
            if !space.is_repo() {
                return Ok(None);
            }
            space.page_at(path, "HEAD").map_err(message)
        })
    }

    pub fn page_blame(&self, path: &str) -> CommandResult<Vec<LineBlame>> {
        self.with(|space| {
            if !space.is_repo() {
                return Ok(Vec::new());
            }
            space.page_blame(path).map_err(message)
        })
    }

    /// Writes the Page back to its text at `hash`, committed at once.
    pub fn restore_page(&self, path: &str, hash: &str) -> CommandResult<Commit> {
        self.with(|space| {
            let (written, commit) = space.restore_page(path, hash).map_err(message)?;
            self.wrote(&written);
            Ok(commit)
        })
    }

    fn review<T>(&self, f: impl FnOnce(&Review) -> CommandResult<T>) -> CommandResult<T> {
        self.with(|space| {
            let cache = self.config.cache_dir(space).map_err(message)?;
            f(&Review::new(space, &cache))
        })
    }

    pub fn review_list(
        &self,
        now: i64,
        uncommitted: &[Uncommitted],
    ) -> CommandResult<Vec<ReviewEntry>> {
        self.review(|r| Ok(r.list(now, uncommitted)))
    }

    pub fn review_diff(
        &self,
        path: &str,
        now: i64,
        uncommitted: &[Uncommitted],
    ) -> CommandResult<ReviewDiff> {
        self.review(|r| r.diff(path, now, uncommitted).map_err(message))
    }

    /// `ga` (a hunk) or `gA` (the file, `hunk` null).
    pub fn review_accept(
        &self,
        path: &str,
        hunk: Option<usize>,
        now: i64,
        uncommitted: &[Uncommitted],
    ) -> CommandResult<ReviewDiff> {
        self.review(|r| {
            match hunk {
                Some(i) => r.accept_hunk(path, i, now, uncommitted),
                None => r.accept_file(path, now, uncommitted),
            }
            .map_err(message)
        })
    }

    /// `gr` (a hunk) or the whole file (`hunk` null): written as your
    /// change, only if the Page still reads `reviewed` (what REVIEW showed).
    pub fn review_revert(
        &self,
        path: &str,
        reviewed: &str,
        hunk: Option<usize>,
        now: i64,
        uncommitted: &[Uncommitted],
    ) -> CommandResult<ReviewDiff> {
        self.review(|r| {
            let (written, left) = match hunk {
                Some(i) => r.revert_hunk(path, reviewed, i, now, uncommitted),
                None => r.revert_file(path, reviewed, now, uncommitted),
            }
            .map_err(message)?;
            self.wrote(&written);
            Ok(left)
        })
    }

    /// The Board: the Space's Page cards (Agent view), todos (Personal) or
    /// both (All) matching `filter`, in columns.
    pub fn board(&self, filter: &BoardFilter, today: Date) -> CommandResult<PageBoard> {
        self.with(|space| space.page_board(filter, today).map_err(message))
    }

    /// Moves the Page card at `path`, sets its priority or ticks it, in its
    /// frontmatter; returns it as it is now.
    pub fn set_page(&self, path: &str, edit: &PageEdit, today: Date) -> CommandResult<PageCard> {
        self.with(|space| {
            let edited = space
                .set_page(path, edit, Author::User, today)
                .map_err(message)?;
            self.wrote(&edited.written);
            Ok(edited.card)
        })
    }

    /// Approves the spec at `path` (`state: ready`); returns it as it is now.
    pub fn approve_spec(&self, path: &str) -> CommandResult<PageCard> {
        self.with(|space| {
            let edited = space.approve_spec(path, Author::User).map_err(message)?;
            self.wrote(&edited.written);
            Ok(edited.card)
        })
    }

    /// The Board's `a` (Agent view): a new Page card in the Inbox; returns its path.
    pub fn add_page_card(&self, title: &str, today: Date) -> CommandResult<String> {
        self.with(|space| {
            let written = space
                .add_page_card(title, Author::User, today)
                .map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }

    /// The plans tree: every folder holding a `plan.md`.
    pub fn plans(&self) -> CommandResult<Vec<Plan>> {
        self.with(|space| space.plans().map_err(message))
    }

    /// The pipeline of the plan holding the Page at `path`.
    pub fn pipeline(&self, path: &str) -> CommandResult<Pipeline> {
        self.with(|space| space.pipeline(path).map_err(message))
    }

    /// The tickets of the plan holding the Page at `path`, in stack order.
    pub fn stack(&self, path: &str) -> CommandResult<Vec<StackTicket>> {
        self.with(|space| space.stack(path).map_err(message))
    }

    /// `SPC t w`: writes this week's review page unless it is there already.
    pub fn weekly_review(&self, today: Date) -> CommandResult<WeeklyReview> {
        self.with(|space| {
            let review = space
                .write_weekly_review(today, &TimeZone::system())
                .map_err(message)?;
            if let Some(written) = &review.written {
                self.wrote(written);
            }
            Ok(review)
        })
    }

    /// The Inbox's plans and notes, not filed to a project yet.
    pub fn unfiled(&self) -> CommandResult<Vec<Unfiled>> {
        self.with(|space| space.unfiled().map_err(message))
    }

    /// The folders in `projects/`, with their plan counts.
    pub fn projects(&self) -> CommandResult<Vec<Project>> {
        self.with(|space| space.projects().map_err(message))
    }

    /// Files the plan at `plan` to `project` (its folder moves to
    /// `projects/<project>/plans/<name>/`); returns its `plan.md`'s new path.
    pub fn file_plan(&self, plan: &str, project: &str, today: Date) -> CommandResult<String> {
        self.with(|space| {
            let filed = self
                .config
                .file_plan(space, plan, project, Author::User, today)
                .map_err(message)?;
            for written in &filed.written {
                self.wrote(written);
            }
            if let Some(watcher) = self.watcher {
                for moved in &filed.moved {
                    watcher.removed(&moved.from);
                }
            }
            Ok(filed.plan)
        })
    }

    /// The `limit` most recently modified Pages.
    pub fn recent_pages(&self, limit: usize) -> CommandResult<Vec<RecentPage>> {
        self.with(|space| space.recent_pages(limit).map_err(message))
    }

    /// Changes the Card `id` (its status, priority or box), rewriting only
    /// its line; returns the Card as it is now.
    pub fn set_card(&self, id: &str, edit: &CardEdit, today: Date) -> CommandResult<Card> {
        self.with(|space| {
            let edited = space
                .set_card(id, edit, Author::User, today)
                .map_err(message)?;
            self.wrote(&edited.written);
            Ok(edited.card)
        })
    }

    /// The questions of the grill round at `path`.
    pub fn grill_questions(&self, path: &str) -> CommandResult<Vec<Question>> {
        self.with(|space| {
            let page = space.read(path).map_err(message)?;
            if slate_core::grill::parse_round(page.text()).is_none() {
                return Err(format!(
                    "`{}` isn't a grill round (frontmatter `type: grill-round`)",
                    page.path()
                ));
            }
            Ok(slate_core::grill::questions(page.text()))
        })
    }

    /// Answers `question` of the grill round at `path` (no `answer`:
    /// accepts its suggestion); returns the round's questions as they are now.
    pub fn answer_grill(
        &self,
        path: &str,
        question: &str,
        answer: Option<&str>,
        today: Date,
    ) -> CommandResult<Vec<Question>> {
        self.with(|space| {
            let written = space
                .answer_grill(path, question, answer, Author::User, today)
                .map_err(message)?;
            self.wrote(&written);
            Ok(slate_core::grill::questions(written.text()))
        })
    }

    /// Reopens ticked `question` of the grill round at `path` (an answered
    /// round goes back to awaiting you); returns the round's questions.
    pub fn reopen_grill(&self, path: &str, question: &str) -> CommandResult<Vec<Question>> {
        self.with(|space| {
            let written = space
                .reopen_grill(path, question, Author::User)
                .map_err(message)?;
            self.wrote(&written);
            Ok(slate_core::grill::questions(written.text()))
        })
    }

    /// Asks Claude to reword open `question` of the grill round at `path`
    /// (a `rephrase: please` bullet); returns the round's questions.
    pub fn rephrase_grill(&self, path: &str, question: &str) -> CommandResult<Vec<Question>> {
        self.with(|space| {
            let written = space
                .request_rephrase(path, question, Author::User)
                .map_err(message)?;
            self.wrote(&written);
            Ok(slate_core::grill::questions(written.text()))
        })
    }

    /// Adds a Card titled `title`, awaiting you, to the Space's
    /// `<inbox>/cards.md`; returns that Page's path.
    pub fn add_card(&self, title: &str) -> CommandResult<String> {
        self.with(|space| {
            let written = space.add_inbox_card(title, Author::User).map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }
}

/// Links and Copy for Claude.
impl WindowSpace<'_> {
    /// "Copy link": gives the Page at `path` a UID if it has none (see
    /// "Page UIDs" in the format doc) and returns `slate://<space>/page/<uid>`.
    pub fn copy_link(&self, path: &str) -> CommandResult<String> {
        self.with(|space| {
            let ensured = space
                .ensure_uid(path, &mut RandomUids, Author::User)
                .map_err(message)?;
            if let Some(written) = &ensured.written {
                self.wrote(written);
            }
            Ok(ensured.link.to_string())
        })
    }

    /// "Copy for Claude": `/sw:<command> "<the Page's absolute path>"` (see
    /// `slate_core::claude`).
    pub fn for_claude(&self, path: &str) -> CommandResult<String> {
        self.with(|space| Ok(space.for_claude(path).map_err(message)?.to_string()))
    }

    /// Saves a pasted or dropped image (`data`, base64) of kind `ext` beside
    /// the Page at `path` (`slate_core::assets`); returns its link from the
    /// Page, `assets/<page-slug>-<n>.<ext>`.
    pub fn save_image(&self, path: &str, ext: &str, data: &str) -> CommandResult<String> {
        use base64::Engine as _;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data.trim())
            .map_err(|e| format!("the pasted image isn't readable: {e}"))?;
        self.with(|space| Ok(space.save_image(path, ext, &bytes).map_err(message)?.link))
    }

    /// The image `link` of the Page at `path` as a `data:` URL, for the
    /// preview (the core keeps it to image files inside the Space).
    pub fn page_image(&self, path: &str, link: &str) -> CommandResult<String> {
        use base64::Engine as _;
        self.with(|space| {
            let image = space.read_image(path, link).map_err(message)?;
            Ok(format!(
                "data:{};base64,{}",
                image.mime,
                base64::engine::general_purpose::STANDARD.encode(&image.bytes)
            ))
        })
    }
}

/// Where a `slate://` link opens: its Space and Page, in the window
/// showing that Space, or (`window: None`) a new one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkTarget {
    pub space: String,
    pub path: String,
    pub window: Option<String>,
}

/// Where `link` (any of the three `slate://` forms) opens. A link to a
/// Space that isn't configured, or to a Page that isn't there, is an error
/// saying so.
pub fn route_link(
    config: &SpacesConfig,
    windows: &Windows,
    link: &str,
) -> CommandResult<LinkTarget> {
    let parsed = Link::parse(link).map_err(message)?;
    let spaces = load(config)?;
    if let Some(name) = parsed.space()
        && !spaces.list().iter().any(|s| s.name() == name)
    {
        let names: Vec<&str> = spaces.list().iter().map(|s| s.name()).collect();
        return Err(format!(
            "`{link}` is a link to Space `{name}`, which isn't one of your Spaces ({}); \
             add it in Settings to open it",
            names.join(", ")
        ));
    }
    let (space, path) = spaces.locate(link, None).map_err(message)?;
    if !space.path().join(path.as_str()).is_file() {
        return Err(PageError::NotFound {
            space: space.name().to_string(),
            page: path.as_str().to_string(),
        }
        .to_string());
    }
    Ok(LinkTarget {
        space: space.name().to_string(),
        path: path.as_str().to_string(),
        window: windows.showing(space.name()).map(str::to_string),
    })
}

/// `url` if it may open in the default browser or mail app: `http(s)://`
/// and `mailto:` only.
pub fn external_url(url: &str) -> CommandResult<&str> {
    if ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
    {
        Ok(url)
    } else {
        Err(format!(
            "slate opens only http(s) and mailto links outside the app, not `{url}`"
        ))
    }
}

impl WindowSpace<'_> {
    /// The Space's templates: the built-ins (or their overrides), then its own.
    pub fn templates(&self) -> CommandResult<Vec<TemplateView>> {
        self.with(|space| {
            Ok(space
                .templates()
                .map_err(message)?
                .into_iter()
                .map(|t| TemplateView {
                    name: t.name().to_string(),
                    source: match t.source() {
                        TemplateSource::BuiltIn => "built-in",
                        TemplateSource::Space => "space",
                    },
                    path: t.path().map(str::to_string),
                    text: t.text().to_string(),
                })
                .collect())
        })
    }

    /// A Page titled `title` from template `template`, in the Inbox (or at
    /// `path`: a `.md` path or a folder); returns its path.
    pub fn create_from_template(
        &self,
        template: &str,
        title: &str,
        path: Option<String>,
        today: Date,
    ) -> CommandResult<String> {
        self.with(|space| {
            let new = NewPage {
                template: template.to_string(),
                title: title.to_string(),
                path,
                ..NewPage::default()
            };
            let written = space
                .create_from_template(&new, today, Author::User)
                .map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }

    /// A new Space template `templates/<name>.md`; returns its path.
    pub fn create_template(&self, name: &str) -> CommandResult<String> {
        self.with(|space| {
            let written = space.create_template(name, Author::User).map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }
}

impl WindowSpace<'_> {
    /// Appends a plain task titled `title` to the Space's `todo.md` (made
    /// if missing); returns `todo.md`.
    pub fn add_todo(&self, title: &str) -> CommandResult<String> {
        self.with(|space| {
            let written = space.add_todo(title, Author::User).map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }

    /// Sets the todo `id` due tomorrow; returns it as it is now.
    pub fn push_todo(&self, id: &str, today: Date) -> CommandResult<Card> {
        self.with(|space| {
            let edited = space
                .push_to_tomorrow(id, Author::User, today)
                .map_err(message)?;
            self.wrote(&edited.written);
            Ok(edited.card)
        })
    }

    /// Deletes the todo `id` (only its line).
    pub fn delete_todo(&self, id: &str) -> CommandResult<()> {
        self.with(|space| {
            let written = space.delete_todo(id, Author::User).map_err(message)?;
            self.wrote(&written);
            Ok(())
        })
    }

    /// Makes an Inbox plan from the todo `id` and ticks the todo, its text
    /// now a link to the plan; returns the plan's path.
    pub fn make_plan(&self, id: &str, today: Date) -> CommandResult<String> {
        self.with(|space| {
            let made = space.make_plan(id, Author::User, today).map_err(message)?;
            self.wrote(&made.plan_written);
            self.wrote(&made.todo_written);
            Ok(made.plan)
        })
    }
}

impl WindowSpace<'_> {
    /// PLAN's sidebar `a`: a ticket titled `title` in the plan in `plan`
    /// (its folder), from the Ticket template; returns its path.
    pub fn add_ticket(&self, plan: &str, title: &str, today: Date) -> CommandResult<String> {
        self.with(|space| {
            let written = space
                .add_ticket(plan, title, Author::User, today)
                .map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }

    /// PLAN's sidebar `g`: the plan's next grill round; returns its path.
    pub fn add_grill_round(&self, plan: &str, today: Date) -> CommandResult<String> {
        self.with(|space| {
            let written = space
                .add_grill_round(plan, Author::User, today)
                .map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }

    /// PLAN's sidebar `s`: the next state of the plan or ticket at `path`;
    /// returns the state.
    pub fn cycle_state(&self, path: &str) -> CommandResult<String> {
        self.with(|space| {
            let cycled = space.cycle_state(path, Author::User).map_err(message)?;
            self.wrote(&cycled.written);
            Ok(cycled.state)
        })
    }
}

/// Every Space's todos: today's, upcoming and done today.
pub fn todos(config: &SpacesConfig, today: Date) -> CommandResult<Vec<TodoList>> {
    load(config)?.todos(today).map_err(message)
}

/// INSIGHTS over every Space, or the one named, for the last `days` days.
pub fn insights(
    config: &SpacesConfig,
    days: u32,
    space: Option<String>,
    today: Date,
) -> CommandResult<Insights> {
    let query = InsightsQuery {
        days,
        space,
        stale_days: DEFAULT_STALE_DAYS,
    };
    load(config)?
        .insights(&query, today, &TimeZone::system())
        .map_err(message)
}

/// Today: every Space's open Cards waiting on someone, by Space.
pub fn today(config: &SpacesConfig, today: Date) -> CommandResult<Vec<SpaceToday>> {
    load(config)?.today(today).map_err(message)
}

/// The system clipboard's text (empty when it holds none), through `pbpaste`.
fn clipboard_text() -> CommandResult<String> {
    let out = std::process::Command::new("pbpaste")
        .env("LC_CTYPE", "UTF-8")
        .output()
        .map_err(|e| format!("can't read the clipboard: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Puts `text` on the system clipboard, through `pbcopy`.
fn set_clipboard_text(text: &str) -> CommandResult<()> {
    use std::io::Write;
    let mut child = std::process::Command::new("pbcopy")
        .env("LC_CTYPE", "UTF-8")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("can't write the clipboard: {e}"))?;
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(text.as_bytes())
        .map_err(|e| format!("can't write the clipboard: {e}"))?;
    child
        .wait()
        .map_err(|e| format!("can't write the clipboard: {e}"))?;
    Ok(())
}

pub fn settings(config: &SpacesConfig, fonts: &[String]) -> CommandResult<SettingsView> {
    let settings = config.load_settings().map_err(message)?;
    Ok(SettingsView {
        font: settings.appearance.font(fonts),
        default_font: slate_core::settings::default_font(fonts),
        default_keys: slate_core::settings::Keys::default(),
        defaults: Settings::default(),
        leader_actions: slate_core::settings::LeaderAction::ALL
            .iter()
            .map(|a| LeaderActionView {
                name: a.name(),
                label: a.label(),
                keys: a.default_keys(),
            })
            .collect(),
        leader_groups: slate_core::settings::LEADER_GROUPS
            .iter()
            .map(|(prefix, label)| LeaderGroupView { prefix, label })
            .collect(),
        reserved_shortcuts: slate_core::settings::RESERVED_SHORTCUTS
            .iter()
            .map(|(shortcut, what)| ReservedShortcut { shortcut, what })
            .collect(),
        fonts: fonts.to_vec(),
        settings,
    })
}

/// Saves the settings the UI sends, except `[semantic]`: that is turned
/// on and off only by `SpaceSemantic` (turning it on downloads the model).
pub fn save_settings(
    config: &SpacesConfig,
    fonts: &[String],
    mut new: Settings,
) -> CommandResult<SettingsView> {
    new.semantic = config.load_settings().map_err(message)?.semantic;
    config.save_settings(&new).map_err(message)?;
    settings(config, fonts)
}

/// Notes a batch of changes for auto-commit (unless it is off for the
/// Space): your own writes as yours, outside ones as Claude's when an MCP
/// session wrote that Page lately (presence), else as outside changes.
fn note_changes(state: &State, batch: &PageChanges) {
    let settings = state.config.load_settings().unwrap_or_default().history;
    if !settings.auto_commit(&batch.space) {
        return;
    }
    let Ok(spaces) = state.config.load() else {
        return;
    };
    let Ok(space) = spaces.get(Some(&batch.space)) else {
        return;
    };
    let presence = slate_core::presence::read_active(
        &state.config.presence_dir(),
        slate_core::presence::now_seconds(),
    );
    let now = slate_core::history::now();
    let mut history = state.history.lock().unwrap();
    history.set_quiet(settings.quiet());
    for change in &batch.changes {
        let by = match change.origin {
            Origin::Own => By::You,
            Origin::Outside if claude_wrote(&presence, &batch.space, &change.path) => By::Claude,
            Origin::Outside => By::Outside,
        };
        history.note(space, &change.path, by, now);
    }
}

/// Whether an MCP session wrote the Page lately.
fn claude_wrote(
    presence: &[slate_core::presence::SessionPresence],
    space: &str,
    path: &str,
) -> bool {
    presence
        .iter()
        .any(|s| s.pages.iter().any(|t| t.space == space && t.path == path))
}

/// The outside changes in `space` slate hasn't committed yet, for REVIEW.
fn uncommitted(state: &State, space: &str) -> Vec<Uncommitted> {
    let Ok(spaces) = state.config.load() else {
        return Vec::new();
    };
    let Ok(space) = spaces.get(Some(space)) else {
        return Vec::new();
    };
    let presence = slate_core::presence::read_active(
        &state.config.presence_dir(),
        slate_core::presence::now_seconds(),
    );
    state
        .history
        .lock()
        .unwrap()
        .outside(space)
        .into_iter()
        .map(|(path, at)| Uncommitted {
            by: if claude_wrote(&presence, space.name(), &path) {
                By::Claude
            } else {
                By::Outside
            },
            path,
            time: at.as_secs() as i64,
        })
        .collect()
}

/// Commits what auto-commit holds (all of it when `all`), telling every
/// window which Spaces changed (`history-changed`).
fn commit_due<R: tauri::Runtime>(app: &tauri::AppHandle<R>, all: bool) {
    use tauri::{Emitter, Manager};
    let state = app.state::<State>();
    let flushed = {
        let mut history = state.history.lock().unwrap();
        if all {
            history.flush()
        } else {
            history.due(slate_core::history::now())
        }
    };
    for f in flushed {
        match f.result {
            Ok(Some(_)) => {
                let _ = app.emit(HISTORY_EVENT, &f.space);
            }
            Ok(None) | Err(slate_core::history::HistoryError::NotARepo(_)) => {}
            Err(e) => eprintln!("slate: can't commit in `{}`: {e}", f.space),
        }
    }
}

/// Brings the Space watchers in line with the config (see
/// `SpaceWatchers::sync`); each sends its batches through [`route`].
fn sync_watchers<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;
    let state = app.state::<State>();
    let Ok(spaces) = state.config.load() else {
        return;
    };
    let mut watchers = state.watchers.lock().unwrap();
    let links = &state.links;
    watchers.sync(
        &spaces,
        &mut |name| {
            // Changes made while unwatched were never followed: the index
            // is opened again (catching up with the disk), off this thread.
            state.search.forget(name);
            state.semantic.forget(name);
            let warm = (app.clone(), name.to_string());
            std::thread::spawn(move || {
                let (handle, name) = warm;
                let state = handle.state::<State>();
                if let Err(e) = state.search.warm(&state.config, &name) {
                    eprintln!("slate: search index of `{name}` not built: {e}");
                }
                if let Err(e) = state.semantic.warm(&state.config, &name) {
                    eprintln!("slate: semantic index of `{name}` not built: {e}");
                }
            });
            let handle = app.clone();
            let timing = Arc::new(slate_core::watcher::RealTiming::default());
            watch(&state.config, name, timing, move |batch| {
                use tauri::{Emitter, EventTarget};
                let routed = {
                    let state = handle.state::<State>();
                    state.links.follow(&state.config, &batch);
                    state.search.follow(&state.config, &batch);
                    state
                        .semantic
                        .follow(&state.config, &batch.space, &batch.changes);
                    note_changes(&state, &batch);
                    let outside: Vec<String> = batch
                        .changes
                        .iter()
                        .filter(|c| c.origin == Origin::Outside)
                        .map(|c| c.path.clone())
                        .collect();
                    if !outside.is_empty() {
                        state.agents.touched(&batch.space, &outside);
                    }
                    // Something new in Awaiting you comes from outside slate.
                    if !outside.is_empty() {
                        notify_awaiting(&handle);
                    }
                    let windows = state.windows.lock().unwrap();
                    route(&windows, batch)
                };
                if let Some((label, changes)) = routed.showing {
                    let _ =
                        handle.emit_to(EventTarget::webview_window(label), PAGE_CHANGES, changes);
                }
                let _ = handle.emit(SPACE_CHANGES, routed.everyone);
            })
        },
        links,
    );
}

fn title(space: &str) -> String {
    format!("{space} — slate")
}

/// Records a new window on `space` with `page` open in `mode`, then has
/// `build` make it; if that fails, the record is taken back. Returns the
/// new label.
fn open_window_with(
    windows: &Mutex<Windows>,
    space: &str,
    page: Option<String>,
    mode: Option<AppMode>,
    build: impl FnOnce(&str) -> CommandResult<()>,
) -> CommandResult<String> {
    let label = {
        let mut windows = windows.lock().unwrap();
        let label = windows.new_label();
        windows.open(&label, space, page);
        windows.set_mode(&label, mode.unwrap_or_default());
        label
    };
    if let Err(e) = build(&label) {
        windows.lock().unwrap().close(&label);
        return Err(e);
    }
    Ok(label)
}

/// A window's macOS frame, as `tauri.conf.json` gives the first one: the
/// title bar overlaid on the page (the UI draws its own 38px bar, with the
/// traffic lights in its first 78px), no title, and the sidebar's vibrancy
/// behind a transparent webview.
fn mac_frame<'a, R: tauri::Runtime, M: tauri::Manager<R>>(
    builder: tauri::WebviewWindowBuilder<'a, R, M>,
) -> tauri::WebviewWindowBuilder<'a, R, M> {
    use tauri::utils::config::WindowEffectsConfig;
    use tauri::window::{Effect, EffectState};
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(tauri::LogicalPosition::new(16.0, 14.0));
    builder.transparent(true).effects(WindowEffectsConfig {
        effects: vec![Effect::Sidebar],
        state: Some(EffectState::FollowsWindowActiveState),
        radius: None,
        color: None,
        ..Default::default()
    })
}

/// Opens a new window on `space` with `page` open in `mode`.
fn open_window<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    space: &str,
    page: Option<String>,
    mode: Option<AppMode>,
) -> CommandResult<()> {
    use tauri::Manager;
    let state = app.state::<State>();
    open_window_with(&state.windows, space, page, mode, |label| {
        mac_frame(tauri::WebviewWindowBuilder::new(
            app,
            label,
            tauri::WebviewUrl::default(),
        ))
        .title(title(space))
        .inner_size(1200.0, 800.0)
        .min_inner_size(600.0, 400.0)
        .build()
        .map(drop)
        .map_err(message)
    })?;
    sync_watchers(app);
    Ok(())
}

/// Opens `link`: the window showing its Space comes forward and opens the
/// Page in WRITE, otherwise a new window opens on it. The Page and mode are
/// recorded for the window first, so a window whose UI hasn't loaded yet
/// still opens it.
fn open_link<R: tauri::Runtime>(app: &tauri::AppHandle<R>, link: &str) -> CommandResult<()> {
    use tauri::{Emitter, EventTarget, Manager};
    let state = app.state::<State>();
    let target = {
        let mut windows = state.windows.lock().unwrap();
        let target = route_link(&state.config, &windows, link)?;
        if let Some(label) = &target.window {
            windows.set_page(label, Some(target.path.clone()));
            windows.set_mode(label, AppMode::Write);
        }
        target
    };
    match target
        .window
        .as_deref()
        .and_then(|l| app.get_webview_window(l))
    {
        Some(window) => {
            let _ = window.unminimize();
            window.set_focus().map_err(message)?;
            app.emit_to(
                EventTarget::webview_window(window.label()),
                OPEN_LINK,
                &target.path,
            )
            .map_err(message)?;
        }
        None => open_window(
            app,
            &target.space,
            Some(target.path.clone()),
            Some(AppMode::Write),
        )?,
    }
    state.save_session();
    Ok(())
}

/// Opens each `slate://` link the OS (or a second `slate` launch) handed
/// over; one that can't open says why in a dialog, since no window may be
/// ready to show it.
fn open_links<R: tauri::Runtime>(app: &tauri::AppHandle<R>, links: &[String]) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
    for link in links.iter().filter(|l| l.starts_with("slate://")) {
        if let Err(e) = open_link(app, link) {
            eprintln!("slate: {e}");
            app.dialog()
                .message(e)
                .title("slate can't open this link")
                .kind(MessageDialogKind::Error)
                .show(|_| {});
        }
    }
}

/// What a second `slate` launch asks of the running app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Handoff {
    /// No links: bring the first window forward.
    Focus,
    /// Open these `slate://` links.
    Open(Vec<String>),
    /// The deep-link plugin already passed the one link on to `on_open_url`.
    Forwarded,
}

/// Whether the single-instance plugin's `deep-link` feature passes a
/// second launch's argv on to `on_open_url`: only on Windows and Linux, and
/// only for a lone argument. On macOS links arrive as Apple Events, so
/// `slate slate://…` from a shell would be dropped unless handed over here.
const DEEP_LINK_FORWARDS_ARGV: bool = cfg!(any(windows, target_os = "linux"));

/// What a second launch's `argv` (the binary first) asks for. `forwarded`:
/// the deep-link plugin forwards a lone argument (`DEEP_LINK_FORWARDS_ARGV`).
pub fn handoff(argv: &[String], forwarded: bool) -> Handoff {
    let args = argv.get(1..).unwrap_or_default();
    let links: Vec<String> = args
        .iter()
        .filter(|a| a.starts_with("slate://"))
        .cloned()
        .collect();
    if links.is_empty() {
        Handoff::Focus
    } else if forwarded && args.len() == 1 {
        Handoff::Forwarded
    } else {
        Handoff::Open(links)
    }
}

/// Brings the first window forward (a second launch with no link).
fn focus_first<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;
    let state = app.state::<State>();
    let first = state.windows.lock().unwrap().first().map(str::to_string);
    if let Some(window) = first.and_then(|l| app.get_webview_window(&l)) {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

// Quick capture and notifications.

/// Where quick capture saves: a Space and a Page in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CaptureTarget {
    pub space: String,
    pub path: String,
}

/// Where `capture` would be saved: the default Space's `todo.md`, or the
/// note's free name in its Inbox.
pub fn capture_target(config: &SpacesConfig, capture: &Capture) -> CommandResult<CaptureTarget> {
    let (space, path) = load(config)?.capture_target(capture).map_err(message)?;
    Ok(CaptureTarget { space, path })
}

/// Saves `capture` into the default Space, as slate's own write.
pub fn capture(
    config: &SpacesConfig,
    watchers: &SpaceWatchers,
    capture: &Capture,
    today: Date,
) -> CommandResult<CaptureTarget> {
    let space = load(config)?.default_space().name().to_string();
    let target = WindowSpace::new(config, &space, watchers.get(&space));
    let written = target.with(|s| s.capture(capture, Author::User, today).map_err(message))?;
    target.wrote(&written);
    Ok(CaptureTarget {
        space,
        path: written.path().to_string(),
    })
}

/// The window quick capture opens in: the focused one, else the one
/// showing the default Space, else the first.
pub fn capture_window(
    windows: &Windows,
    focused: Option<&str>,
    default_space: &str,
) -> Option<String> {
    focused
        .filter(|l| windows.space_of(l).is_some())
        .or_else(|| windows.showing(default_space))
        .or_else(|| windows.first())
        .map(str::to_string)
}

/// A run that has ended, as the notifier takes it; `None` while it runs.
pub fn finished_run(run: &crate::agent::RunRecord) -> Option<FinishedRun> {
    if run.running || run.ended.is_none() {
        return None;
    }
    Some(FinishedRun {
        id: run.id,
        space: run.space.clone(),
        page: run.page.clone(),
        agent: run.agent.label().to_string(),
        exit_code: run.exit_code,
    })
}

/// The link a notification's click opens.
fn notification_link(note: &Notification) -> String {
    Link::open(&note.space, &note.path).to_string()
}

/// Shows `notes` as macOS notifications; a click opens the Page.
fn show_notifications<R: tauri::Runtime>(app: &tauri::AppHandle<R>, notes: Vec<Notification>) {
    use tauri::Manager;
    use tauri_plugin_notification::NotificationExt;
    static NEXT_ID: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);
    let state = app.state::<State>();
    for note in notes {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        state
            .notified
            .lock()
            .unwrap()
            .insert(id, notification_link(&note));
        if let Err(e) = app
            .notification()
            .builder()
            .id(id)
            .title(&note.title)
            .body(&note.body)
            .show()
        {
            eprintln!("slate: couldn't show a notification: {e}");
        }
    }
}

/// After a batch with outside changes: notify of Cards new to Awaiting you.
fn notify_awaiting<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;
    let state = app.state::<State>();
    let Ok(today) = today(&state.config, state.clock.today()) else {
        return;
    };
    let settings = state.config.load_settings().unwrap_or_default();
    let notes = state.notifier.lock().unwrap().awaiting(
        &today,
        &settings.notifications,
        state.clock.now().time(),
    );
    show_notifications(app, notes);
}

/// An agent run changed: notify once it has finished.
fn notify_run<R: tauri::Runtime>(app: &tauri::AppHandle<R>, run: &crate::agent::RunRecord) {
    use tauri::Manager;
    let Some(finished) = finished_run(run) else {
        return;
    };
    let state = app.state::<State>();
    let settings = state.config.load_settings().unwrap_or_default();
    let note = state.notifier.lock().unwrap().run_finished(
        &finished,
        &settings.notifications,
        state.clock.now().time(),
    );
    show_notifications(app, note.into_iter().collect());
}

/// Registers `[keys.shortcuts] quick-capture` system-wide (from any app),
/// replacing the one registered before; an empty one registers nothing.
fn register_capture_shortcut<R: tauri::Runtime>(app: &tauri::AppHandle<R>, settings: &Settings) {
    use tauri::Manager;
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
    let state = app.state::<State>();
    let wanted = settings
        .keys
        .shortcuts
        .get(&slate_core::settings::GlobalAction::QuickCapture)
        .filter(|s| !s.is_empty())
        .cloned();
    let mut current = state.capture_shortcut.lock().unwrap();
    if *current == wanted {
        return;
    }
    if let Some(old) = current.take() {
        let _ = app.global_shortcut().unregister(old.as_str());
    }
    let Some(shortcut) = wanted else {
        return;
    };
    let registered = app
        .global_shortcut()
        .on_shortcut(shortcut.as_str(), |app, _, event| {
            if event.state == ShortcutState::Pressed {
                open_capture(app);
            }
        });
    match registered {
        Ok(()) => *current = Some(shortcut),
        Err(e) => eprintln!("slate: couldn't register {shortcut} for quick capture: {e}"),
    }
}

/// The quick-capture shortcut, pressed anywhere: a window comes forward
/// (see [`capture_window`]) and opens quick capture.
fn open_capture<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::{Emitter, EventTarget, Manager};
    let state = app.state::<State>();
    let focused = app
        .webview_windows()
        .into_iter()
        .find(|(_, w)| w.is_focused().unwrap_or(false))
        .map(|(l, _)| l);
    let default_space = state
        .config
        .load()
        .map(|s| s.default_space().name().to_string())
        .unwrap_or_default();
    let label = capture_window(
        &state.windows.lock().unwrap(),
        focused.as_deref(),
        &default_space,
    );
    let Some(window) = label.and_then(|l| app.get_webview_window(&l)) else {
        return;
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    let _ = app.emit_to(
        EventTarget::webview_window(window.label()),
        QUICK_CAPTURE,
        (),
    );
}

// The agent runner's side of the window commands (see `crate::agent`).

/// Where agent CLIs are looked for: the app's `PATH` and the usual folders
/// GUI apps don't have on it.
#[derive(Debug, Clone)]
pub struct AgentEnv {
    pub home: PathBuf,
    /// The app's `PATH`.
    pub path: String,
    pub extra: Vec<PathBuf>,
}

impl AgentEnv {
    pub fn from_config(config: &SpacesConfig) -> Self {
        let home = config.home().to_path_buf();
        Self {
            extra: slate_core::agents::extra_bin_dirs(&home),
            path: std::env::var("PATH").unwrap_or_default(),
            home,
        }
    }

    /// `agent`'s CLI (its template's program), if found.
    pub fn find(&self, settings: &AgentsSettings, agent: AgentKind) -> Option<PathBuf> {
        let program = settings
            .commands(agent)
            .headless
            .split_whitespace()
            .next()
            .unwrap_or(agent.name())
            .to_string();
        slate_core::agents::find_program(&program, &self.path, &self.extra)
    }

    /// WezTerm's CLI, if installed.
    pub fn wezterm(&self) -> Option<PathBuf> {
        slate_core::agents::find_program("wezterm", &self.path, &self.extra)
    }

    /// Where terminal runs open: the one chosen, else WezTerm when it is
    /// installed, else Terminal.
    pub fn terminal(&self, settings: &AgentsSettings) -> slate_core::agents::Terminal {
        settings.terminal_for(self.wezterm().is_some())
    }

    /// `PATH` for a child.
    pub fn child_path(&self) -> String {
        slate_core::agents::child_path(&self.path, &self.extra)
    }
}

/// One agent as Settings → Agents shows it.
#[derive(Debug, Clone, Serialize)]
pub struct AgentInfo {
    pub name: &'static str,
    pub label: &'static str,
    /// Its CLI, if found.
    pub path: Option<String>,
    /// The exact headless command a plan's first run uses (the prompt goes
    /// to stdin for Claude), with placeholders for the plan and session.
    pub headless: String,
    /// The exact terminal command.
    pub interactive: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentsView {
    pub agents: Vec<AgentInfo>,
    pub settings: AgentsSettings,
}

pub fn agents_view(config: &SpacesConfig, env: &AgentEnv) -> CommandResult<AgentsView> {
    let settings = config.load_settings().map_err(message)?.agents;
    let sample = slate_core::claude::ForClaude {
        command: slate_core::claude::SwCommand::Grill,
        file: PathBuf::from("<plan.md>"),
    };
    let agents = AgentKind::ALL
        .iter()
        .map(|&agent| {
            let prompt = slate_core::agents::prompt_for(agent, &sample, &settings, &env.home)
                .unwrap_or_else(|_| "<prompt>".to_string());
            let session = SessionUse::New("<session id>".to_string());
            let cwd = PathBuf::from("<project repo>");
            let shown = |line: Result<slate_core::agents::CommandLine, _>| {
                line.map(|l: slate_core::agents::CommandLine| {
                    let mut text = format!(
                        "cd {} && {l}",
                        slate_core::agents::shell_quote(&l.cwd.display().to_string())
                    );
                    if let Some(stdin) = &l.stdin {
                        text.push_str(&format!("\n  stdin: {stdin}"));
                    }
                    text
                })
                .unwrap_or_else(|e: slate_core::agents::AgentError| e.to_string())
            };
            AgentInfo {
                name: agent.name(),
                label: agent.label(),
                path: env.find(&settings, agent).map(|p| p.display().to_string()),
                headless: shown(slate_core::agents::headless_command(
                    &settings, agent, &prompt, &session, &cwd,
                )),
                interactive: shown(slate_core::agents::interactive_command(
                    &settings,
                    agent,
                    Some(&prompt),
                    &session,
                    &cwd,
                )),
            }
        })
        .collect();
    Ok(AgentsView { agents, settings })
}

/// What a run is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunFor {
    /// The Page's next sw step (Copy for Claude's command).
    NextStep,
    /// "Send answers" on a grill round: the grill skill again on its plan.
    SendAnswers,
}

impl WindowSpace<'_> {
    /// Everything a run of `agent` (else the default) on the Page at
    /// `path` needs: its prompt, mode (`mode`, else the step's default),
    /// folder, and the plan's session, started (and stored on the plan)
    /// when it has none for this agent.
    pub fn prepare_run(
        &self,
        path: &str,
        agent: Option<AgentKind>,
        mode: Option<RunMode>,
        purpose: RunFor,
        env: &AgentEnv,
    ) -> CommandResult<crate::agent::RunRequest> {
        let mut settings = self.config.load_settings().map_err(message)?.agents;
        let agent = agent.unwrap_or(settings.default);
        let cli = env.find(&settings, agent).ok_or_else(|| {
            format!(
                "{} isn't installed (no `{}` on the PATH or in /opt/homebrew/bin, /usr/local/bin, ~/.local/bin): see Settings → Agents",
                agent.label(),
                agent.name()
            )
        })?;
        // Run the CLI found, not a name the app's PATH can't find.
        let commands = settings_mut(&mut settings, agent);
        for template in [&mut commands.headless, &mut commands.interactive] {
            let rest: Vec<&str> = template.split_whitespace().skip(1).collect();
            *template = std::iter::once(cli.display().to_string())
                .chain(rest.iter().map(|w| w.to_string()))
                .collect::<Vec<_>>()
                .join(" ");
        }
        self.with(|space| {
            let (next, page) = match purpose {
                RunFor::NextStep => (space.for_claude(path).map_err(message)?, path.to_string()),
                RunFor::SendAnswers => {
                    let plan = space.plan_of(path).ok_or_else(|| {
                        format!("`{path}` isn't in a plan: Send answers has nothing to continue")
                    })?;
                    (
                        slate_core::claude::ForClaude {
                            command: slate_core::claude::SwCommand::Grill,
                            file: space.path().join(&plan),
                        },
                        path.to_string(),
                    )
                }
            };
            let prompt = slate_core::agents::prompt_for(agent, &next, &settings, &env.home)
                .map_err(message)?;
            let plan = space.plan_of(path);
            let plan_uid = match &plan {
                Some(plan) => {
                    let ensured = space
                        .ensure_uid(plan, &mut RandomUids, Author::Slate)
                        .map_err(message)?;
                    if let Some(written) = &ensured.written {
                        self.wrote(written);
                    }
                    Some(ensured.uid)
                }
                None => None,
            };
            let session = match &plan {
                Some(_) => {
                    let (session, store) = crate::agent::plan_session(
                        space.agent_session(path).as_ref(),
                        agent,
                        slate_core::agents::new_session_id,
                    );
                    if let Some(store) = store {
                        let written = space
                            .set_agent_session(path, Some(&store), Author::Slate)
                            .map_err(message)?;
                        self.wrote(&written);
                    }
                    Some(session)
                }
                None => None,
            };
            Ok(crate::agent::RunRequest {
                space: space.name().to_string(),
                page,
                plan,
                plan_uid,
                agent,
                mode: mode.unwrap_or(next.command.default_mode(agent)),
                prompt,
                cwd: space.agent_cwd(path, &env.home),
                terminal: env.terminal(&settings),
                wezterm: env.wezterm(),
                session,
                settings: settings.clone(),
                path: env.child_path(),
            })
        })
    }

    /// The plan's stored session and its folder, for Open in terminal.
    pub fn plan_session_of(
        &self,
        path: &str,
        env: &AgentEnv,
    ) -> CommandResult<(String, AgentSession, PathBuf)> {
        self.with(|space| {
            let plan = space
                .plan_of(path)
                .ok_or_else(|| format!("`{path}` isn't in a plan, so it has no agent session"))?;
            let session = space.agent_session(path).ok_or_else(|| {
                format!("`{plan}` has no agent session yet: run an agent on it first (SPC a a)")
            })?;
            Ok((plan, session, space.agent_cwd(path, &env.home)))
        })
    }

    /// New session: drops `agent_session:` from the Page's plan.
    pub fn drop_agent_session(&self, path: &str) -> CommandResult<Option<String>> {
        self.with(|space| {
            let Some(plan) = space.plan_of(path) else {
                return Ok(None);
            };
            let written = space
                .set_agent_session(path, None, Author::User)
                .map_err(message)?;
            self.wrote(&written);
            Ok(Some(plan))
        })
    }
}

/// A plan's agent sessions, as its Sessions view shows them.
#[derive(Debug, Clone, Serialize)]
pub struct PlanSessions {
    /// The plan's `plan.md`.
    pub plan: String,
    pub title: String,
    pub sessions: Vec<SessionView>,
}

/// One session, and whether "View conversation" has a transcript to open.
#[derive(Debug, Clone, Serialize)]
pub struct SessionView {
    #[serde(flatten)]
    pub summary: slate_core::runs::SessionSummary,
    pub transcript: bool,
}

/// An agent session at work now, for the PLAN sidebar's Agents tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LiveSession {
    pub id: String,
    /// "Claude", "OpenCode", or the MCP client's name.
    pub agent: String,
    /// The plan it works on, when its Pages are in one.
    pub plan: Option<String>,
    pub plan_title: Option<String>,
    /// The Pages it wrote lately.
    pub pages: Vec<String>,
    /// Unix seconds.
    pub last_seen: i64,
}

/// How presence names a client: `claude-code` → Claude.
fn client_label(client: &str) -> String {
    let lower = client.to_lowercase();
    if lower.contains("claude") {
        "Claude".to_string()
    } else if lower.contains("opencode") {
        "OpenCode".to_string()
    } else {
        client.to_string()
    }
}

/// The live sessions in `space`: processes slate runs (`live`) and MCP
/// sessions writing its Pages (`presence`), one row per session id, each
/// with the plan it works on (`plan_of`) and that plan's title.
pub fn live_sessions(
    space: &str,
    live: &[crate::agent::LiveProcess],
    presence: &[slate_core::presence::SessionPresence],
    plan_of: impl Fn(&str) -> Option<(String, String)>,
) -> Vec<LiveSession> {
    let mut rows: Vec<LiveSession> = Vec::new();
    for p in presence {
        let pages: Vec<String> = p
            .pages
            .iter()
            .filter(|t| t.space == space)
            .map(|t| t.path.clone())
            .collect();
        if pages.is_empty() {
            continue;
        }
        let plan = pages.iter().find_map(|page| plan_of(page));
        rows.push(LiveSession {
            id: p.id.clone(),
            agent: client_label(&p.client),
            plan_title: plan.as_ref().map(|(_, t)| t.clone()),
            plan: plan.map(|(p, _)| p),
            pages,
            last_seen: p.last_seen,
        });
    }
    for l in live.iter().filter(|l| l.space == space) {
        if rows.iter().any(|r| r.id == l.session) {
            continue;
        }
        let plan = plan_of(&l.plan);
        rows.push(LiveSession {
            id: l.session.clone(),
            agent: l.agent.short().to_string(),
            plan_title: plan.as_ref().map(|(_, t)| t.clone()),
            plan: plan.map(|(p, _)| p),
            pages: Vec::new(),
            last_seen: l.last_active,
        });
    }
    rows.sort_by(|a, b| b.last_seen.cmp(&a.last_seen).then(a.id.cmp(&b.id)));
    rows
}

impl WindowSpace<'_> {
    /// The Page's next step with `agent` (else the default): the run
    /// buttons' label.
    pub fn next_step(
        &self,
        path: &str,
        agent: Option<AgentKind>,
    ) -> CommandResult<slate_core::agents::NextStep> {
        let agent = match agent {
            Some(a) => a,
            None => self.config.load_settings().map_err(message)?.agents.default,
        };
        self.with(|space| space.next_step(path, agent).map_err(message))
    }

    /// The plan of the Page at `path`: its `plan.md` and title.
    fn plan_and_title(space: &Space, path: &str) -> Option<(String, String)> {
        let plan = space.plan_of(path)?;
        let page = space.read(&plan).ok()?;
        let title = slate_core::page_cards::PageCard::read(space.name(), &plan, page.text())
            .map(|c| c.title)
            .unwrap_or_else(|| plan.clone());
        Some((plan, title))
    }

    /// The sessions of the plan holding the Page at `path`, from its run
    /// log, its `agent_session:` and the sessions `live` now.
    pub fn plan_sessions(
        &self,
        path: &str,
        live: &[String],
        env: &AgentEnv,
    ) -> CommandResult<PlanSessions> {
        self.with(|space| {
            let (plan, title) = Self::plan_and_title(space, path)
                .ok_or_else(|| format!("`{path}` isn't in a plan, so it has no sessions"))?;
            let runs = space
                .read(&plan)
                .map_err(message)?
                .uid()
                .map(|uid| slate_core::runs::RunLog::new(self.config.runs_dir()).runs(&uid))
                .unwrap_or_default();
            let current = space.agent_session(&plan);
            let cwd = space.agent_cwd(&plan, &env.home);
            let sessions = slate_core::runs::sessions(&runs, current.as_ref(), live)
                .into_iter()
                .map(|summary| SessionView {
                    transcript: slate_core::transcript::transcript_of(
                        &env.home,
                        &cwd,
                        summary.agent,
                        &summary.id,
                    )
                    .is_some(),
                    summary,
                })
                .collect();
            Ok(PlanSessions {
                plan,
                title,
                sessions,
            })
        })
    }

    /// Make current: `agent_session:` on the plan becomes `session`.
    pub fn make_session_current(
        &self,
        path: &str,
        session: &AgentSession,
    ) -> CommandResult<String> {
        self.with(|space| {
            let plan = space
                .plan_of(path)
                .ok_or_else(|| format!("`{path}` isn't in a plan"))?;
            let written = space
                .set_agent_session(path, Some(session), Author::User)
                .map_err(message)?;
            self.wrote(&written);
            Ok(plan)
        })
    }

    /// Forget: the session's runs leave the plan's log, and the plan's
    /// `agent_session:` goes when it is this one. Returns the plan.
    pub fn forget_session(&self, path: &str, id: &str) -> CommandResult<String> {
        self.with(|space| {
            let plan = space
                .plan_of(path)
                .ok_or_else(|| format!("`{path}` isn't in a plan"))?;
            if let Some(uid) = space.read(&plan).map_err(message)?.uid() {
                slate_core::runs::RunLog::new(self.config.runs_dir())
                    .forget(&uid, id)
                    .map_err(|e| format!("can't forget the session: {e}"))?;
            }
            if space.agent_session(&plan).is_some_and(|s| s.id == id) {
                let written = space
                    .set_agent_session(path, None, Author::User)
                    .map_err(message)?;
                self.wrote(&written);
            }
            Ok(plan)
        })
    }

    /// View conversation: the agent's own transcript of `session`.
    pub fn session_transcript(
        &self,
        path: &str,
        session: &AgentSession,
        env: &AgentEnv,
    ) -> CommandResult<Vec<slate_core::transcript::Turn>> {
        self.with(|space| {
            let cwd = space.agent_cwd(path, &env.home);
            let file =
                slate_core::transcript::transcript_of(&env.home, &cwd, session.agent, &session.id)
                    .ok_or_else(|| {
                        format!(
                            "{} keeps no transcript of session {} that slate can find",
                            session.agent.label(),
                            session.id
                        )
                    })?;
            slate_core::transcript::read_transcript(&file)
                .map_err(|e| format!("can't read {}: {e}", file.display()))
        })
    }

    /// The live sessions in this Space (see [`live_sessions`]).
    pub fn live_sessions(
        &self,
        live: &[crate::agent::LiveProcess],
        presence: &[slate_core::presence::SessionPresence],
    ) -> CommandResult<Vec<LiveSession>> {
        self.with(|space| {
            Ok(live_sessions(space.name(), live, presence, |page| {
                Self::plan_and_title(space, page)
            }))
        })
    }
}

fn settings_mut(
    settings: &mut AgentsSettings,
    agent: AgentKind,
) -> &mut slate_core::agents::AgentCommands {
    match agent {
        AgentKind::Claude => &mut settings.claude,
        AgentKind::OpenCode => &mut settings.opencode,
    }
}

/// A grill round as WRITE's grill form shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GrillRoundView {
    /// `awaiting-you` or `answered` (frontmatter, else inferred).
    pub status: String,
    pub questions: Vec<Question>,
}

/// The grill round in `text`, or `None` when it isn't `type: grill-round`.
pub fn grill_round(text: &str) -> Option<GrillRoundView> {
    slate_core::grill::parse_round(text).map(|r| GrillRoundView {
        status: r.status,
        questions: r.questions,
    })
}

mod commands {
    use super::*;
    use tauri::{Manager, WebviewWindow};

    #[tauri::command]
    pub fn space(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
    ) -> CommandResult<SpaceView> {
        let (name, page, mode) = {
            let windows = state.windows.lock().unwrap();
            let name = windows.space_of(window.label()).map(str::to_string);
            let page = windows.page_of(window.label()).map(str::to_string);
            (name, page, windows.mode_of(window.label()))
        };
        let name = name.ok_or_else(|| format!("window `{}` has no Space", window.label()))?;
        super::space(&state.config, &name, page.as_deref(), mode)
    }

    #[tauri::command]
    pub fn spaces(state: tauri::State<'_, State>) -> CommandResult<Vec<SpaceInfo>> {
        super::spaces(&state.config)
    }

    /// Opens the Space `name` in its own window: the one already showing
    /// it comes forward, otherwise a new window opens.
    #[tauri::command]
    pub async fn open_space(app: tauri::AppHandle, name: String) -> CommandResult<()> {
        let state = app.state::<State>();
        with_space(&state.config, &name, |_| Ok(()))?;
        let showing = state
            .windows
            .lock()
            .unwrap()
            .showing(&name)
            .map(str::to_string);
        match showing.and_then(|label| app.get_webview_window(&label)) {
            Some(window) => window.set_focus().map_err(message)?,
            None => open_window(&app, &name, None, None)?,
        }
        state.save_session();
        Ok(())
    }

    /// Shows the Space `name` in this window. If
    /// another window shows it already, that one comes forward instead and
    /// this returns `None`.
    #[tauri::command]
    pub async fn switch_space(
        window: WebviewWindow,
        app: tauri::AppHandle,
        name: String,
    ) -> CommandResult<Option<SpaceView>> {
        let state = app.state::<State>();
        let label = window.label().to_string();
        with_space(&state.config, &name, |_| Ok(()))?;
        // Checked and switched under one lock, so two windows can't both
        // switch to the Space.
        let elsewhere = state.windows.lock().unwrap().switch(&label, &name);
        if let Some(other) = elsewhere.and_then(|l| app.get_webview_window(&l)) {
            other.set_focus().map_err(message)?;
            return Ok(None);
        }
        let _ = window.set_title(&title(&name));
        sync_watchers(&app);
        state.save_session();
        let mode = state.windows.lock().unwrap().mode_of(&label);
        super::space(&state.config, &name, None, mode).map(Some)
    }

    /// Creates this window's Space folder and `git init`s it, then watches it.
    #[tauri::command]
    pub async fn create_space(
        window: WebviewWindow,
        app: tauri::AppHandle,
    ) -> CommandResult<SpaceView> {
        let state = app.state::<State>();
        let name = state.space_of(window.label())?;
        super::create_space(&state.config, &name)?;
        sync_watchers(&app);
        let mode = state.windows.lock().unwrap().mode_of(window.label());
        super::space(&state.config, &name, None, mode)
    }

    #[tauri::command]
    pub fn add_space(
        app: tauri::AppHandle,
        state: tauri::State<'_, State>,
        name: String,
        path: String,
    ) -> CommandResult<Vec<SpaceInfo>> {
        let added = super::add_space(&state.config, &name, &path)?;
        sync_watchers(&app);
        Ok(added)
    }

    #[tauri::command]
    pub fn set_mcp_access(
        state: tauri::State<'_, State>,
        name: String,
        access: McpAccess,
    ) -> CommandResult<Vec<SpaceInfo>> {
        super::set_mcp_access(&state.config, &name, access)
    }

    /// Asks for a folder with the system dialog; `None` if cancelled.
    #[tauri::command]
    pub async fn pick_folder(window: WebviewWindow) -> CommandResult<Option<String>> {
        use tauri_plugin_dialog::DialogExt;
        let picked = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Add a folder as a Space")
            .blocking_pick_folder();
        picked
            .map(|p| p.into_path().map(|p| p.display().to_string()))
            .transpose()
            .map_err(message)
    }

    /// Records the Page open in this window, for the session.
    #[tauri::command]
    pub fn set_open_page(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        path: Option<String>,
    ) -> CommandResult<()> {
        state.windows.lock().unwrap().set_page(window.label(), path);
        state.save_session();
        Ok(())
    }

    /// Records this window's app mode, for the session.
    #[tauri::command]
    pub fn set_mode(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        mode: AppMode,
    ) -> CommandResult<()> {
        state.windows.lock().unwrap().set_mode(window.label(), mode);
        state.save_session();
        Ok(())
    }

    /// Runs `f` on this window's Space, which must be `space` (the UI
    /// says which Space it means, so a command sent before a switch can't
    /// act on the new one), holding the windows' lock so it can't switch
    /// meanwhile.
    fn on_space<T>(
        window: &WebviewWindow,
        state: &State,
        space: &str,
        f: impl FnOnce(WindowSpace) -> CommandResult<T>,
    ) -> CommandResult<T> {
        let windows = state.windows.lock().unwrap();
        let space = windows.space_checked(window.label(), space)?;
        let watchers = state.watchers.lock().unwrap();
        f(WindowSpace::new(&state.config, space, watchers.get(space)))
    }

    #[tauri::command]
    pub fn read_page(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<String> {
        on_space(&window, &state, &space, |s| s.read_page(&path))
    }

    /// Saves `text` as the Page at `path` unless it changed on disk since
    /// `base`, the text the edits were made from.
    #[tauri::command]
    pub fn save_page(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        base: String,
        text: String,
    ) -> CommandResult<Saved> {
        on_space(&window, &state, &space, |s| {
            s.save_page(&path, &base, &text)
        })
    }

    #[tauri::command]
    pub fn toggle_task(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        line: usize,
        text: String,
    ) -> CommandResult<ToggledTask> {
        let today = state.clock.today();
        on_space(&window, &state, &space, |s| {
            s.toggle_task(&path, line, &text, today)
        })
    }

    #[tauri::command]
    pub fn create_page(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<()> {
        on_space(&window, &state, &space, |s| s.create_page(&path))
    }

    #[tauri::command]
    pub fn move_page(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        from: String,
        to: String,
    ) -> CommandResult<()> {
        on_space(&window, &state, &space, |s| s.move_page(&from, &to))
    }

    /// Deletes a Page, keeping a copy in the Space's cache folder; returns where.
    #[tauri::command]
    pub fn delete_page(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<PathBuf> {
        let now = state.clock.now();
        on_space(&window, &state, &space, |s| s.delete_page(&path, now))
    }

    #[tauri::command]
    pub fn board(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        filter: BoardFilter,
    ) -> CommandResult<PageBoard> {
        let today = state.clock.today();
        on_space(&window, &state, &space, |s| s.board(&filter, today))
    }

    #[tauri::command]
    pub fn set_page(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        edit: PageEdit,
    ) -> CommandResult<PageCard> {
        let today = state.clock.today();
        on_space(&window, &state, &space, |s| s.set_page(&path, &edit, today))
    }

    #[tauri::command]
    pub fn approve_spec(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<PageCard> {
        on_space(&window, &state, &space, |s| s.approve_spec(&path))
    }

    #[tauri::command]
    pub fn add_page_card(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        title: String,
    ) -> CommandResult<String> {
        let today = state.clock.today();
        on_space(&window, &state, &space, |s| s.add_page_card(&title, today))
    }

    /// A plan's pipeline: its stages, idea to done.
    #[tauri::command]
    pub fn plan_pipeline(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<Pipeline> {
        on_space(&window, &state, &space, |s| s.pipeline(&path))
    }

    /// A plan's tickets in stack (`blocked_by`) order.
    #[tauri::command]
    pub fn plan_stack(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<Vec<StackTicket>> {
        on_space(&window, &state, &space, |s| s.stack(&path))
    }

    /// A ticket's repo status (git, and gh for its PR), off the main
    /// thread and kept a short while; `refresh` reads every ticket again.
    #[tauri::command]
    pub async fn repo_status(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        refresh: Option<bool>,
    ) -> CommandResult<Option<RepoStatus>> {
        state
            .windows
            .lock()
            .unwrap()
            .space_checked(window.label(), &space)?;
        if refresh == Some(true) {
            state.repo_status.clear();
        }
        let home = state.config.home().to_path_buf();
        with_space(&state.config, &space, |s| {
            state
                .repo_status
                .get(s, &path, &home, std::time::Instant::now())
        })
    }

    #[tauri::command]
    pub fn plans(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
    ) -> CommandResult<Vec<Plan>> {
        on_space(&window, &state, &space, |s| s.plans())
    }

    #[tauri::command]
    pub fn unfiled(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
    ) -> CommandResult<Vec<Unfiled>> {
        on_space(&window, &state, &space, |s| s.unfiled())
    }

    #[tauri::command]
    pub fn projects(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
    ) -> CommandResult<Vec<Project>> {
        on_space(&window, &state, &space, |s| s.projects())
    }

    #[tauri::command]
    pub fn file_plan(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        plan: String,
        project: String,
    ) -> CommandResult<String> {
        let today = state.clock.today();
        on_space(&window, &state, &space, |s| {
            s.file_plan(&plan, &project, today)
        })
    }

    #[tauri::command]
    pub fn recent_pages(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        limit: usize,
    ) -> CommandResult<Vec<RecentPage>> {
        on_space(&window, &state, &space, |s| s.recent_pages(limit))
    }

    #[tauri::command]
    pub fn set_card(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        id: String,
        edit: CardEdit,
    ) -> CommandResult<Card> {
        let today = state.clock.today();
        on_space(&window, &state, &space, |s| s.set_card(&id, &edit, today))
    }

    #[tauri::command]
    pub fn grill_questions(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<Vec<Question>> {
        on_space(&window, &state, &space, |s| s.grill_questions(&path))
    }

    #[tauri::command]
    pub fn answer_grill(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        question: String,
        answer: Option<String>,
    ) -> CommandResult<Vec<Question>> {
        let today = state.clock.today();
        on_space(&window, &state, &space, |s| {
            s.answer_grill(&path, &question, answer.as_deref(), today)
        })
    }

    #[tauri::command]
    pub fn reopen_grill(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        question: String,
    ) -> CommandResult<Vec<Question>> {
        on_space(&window, &state, &space, |s| {
            s.reopen_grill(&path, &question)
        })
    }

    #[tauri::command]
    pub fn rephrase_grill(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        question: String,
    ) -> CommandResult<Vec<Question>> {
        on_space(&window, &state, &space, |s| {
            s.rephrase_grill(&path, &question)
        })
    }

    #[tauri::command]
    pub fn add_card(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        title: String,
    ) -> CommandResult<String> {
        on_space(&window, &state, &space, |s| s.add_card(&title))
    }

    #[tauri::command]
    pub fn add_todo(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        title: String,
    ) -> CommandResult<String> {
        on_space(&window, &state, &space, |s| s.add_todo(&title))
    }

    #[tauri::command]
    pub fn push_todo(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        id: String,
    ) -> CommandResult<Card> {
        let today = state.clock.today();
        on_space(&window, &state, &space, |s| s.push_todo(&id, today))
    }

    #[tauri::command]
    pub fn make_plan(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        id: String,
    ) -> CommandResult<String> {
        let today = state.clock.today();
        on_space(&window, &state, &space, |s| s.make_plan(&id, today))
    }

    #[tauri::command]
    pub fn delete_todo(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        id: String,
    ) -> CommandResult<()> {
        on_space(&window, &state, &space, |s| s.delete_todo(&id))
    }

    #[tauri::command]
    pub fn add_ticket(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        plan: String,
        title: String,
    ) -> CommandResult<String> {
        let today = state.clock.today();
        on_space(&window, &state, &space, |s| {
            s.add_ticket(&plan, &title, today)
        })
    }

    #[tauri::command]
    pub fn add_grill_round(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        plan: String,
    ) -> CommandResult<String> {
        let today = state.clock.today();
        on_space(&window, &state, &space, |s| s.add_grill_round(&plan, today))
    }

    #[tauri::command]
    pub fn cycle_state(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<String> {
        on_space(&window, &state, &space, |s| s.cycle_state(&path))
    }

    /// Today's date from the app's clock (`SLATE_TODAY` fixes it), `YYYY-MM-DD`.
    #[tauri::command]
    pub fn today_date(state: tauri::State<'_, State>) -> String {
        state.clock.today().to_string()
    }

    /// Every Space's todos (not only this window's).
    #[tauri::command]
    pub fn todos(state: tauri::State<'_, State>) -> CommandResult<Vec<TodoList>> {
        super::todos(&state.config, state.clock.today())
    }

    /// INSIGHTS' numbers over every Space (or `space`) for the last `days`
    /// days; git runs off the main thread.
    #[tauri::command]
    pub async fn insights(
        state: tauri::State<'_, State>,
        days: u32,
        space: Option<String>,
    ) -> CommandResult<Insights> {
        super::insights(&state.config, days, space, state.clock.today())
    }

    /// `SPC t w`: this week's review page in the window's Space, written
    /// once (never over one that is there).
    #[tauri::command]
    pub fn weekly_review(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
    ) -> CommandResult<WeeklyReview> {
        let today = state.clock.today();
        on_space(&window, &state, &space, |s| s.weekly_review(today))
    }

    /// Today across every Space (not only this window's).
    #[tauri::command]
    pub fn today(state: tauri::State<'_, State>) -> CommandResult<Vec<SpaceToday>> {
        super::today(&state.config, state.clock.today())
    }

    #[tauri::command]
    pub fn create_folder(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<()> {
        on_space(&window, &state, &space, |s| s.create_folder(&path))
    }

    /// Keeps the losing side of a conflict on `path` in the Space's cache
    /// folder before it is dropped; returns the file's path.
    #[tauri::command]
    pub fn keep_conflict(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        text: String,
    ) -> CommandResult<PathBuf> {
        let now = state.clock.now();
        on_space(&window, &state, &space, |s| {
            s.keep_conflict(&path, &text, now)
        })
    }

    /// This window's Space's git branch and uncommitted Pages, for the status bar.
    #[tauri::command]
    pub async fn git_state(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
    ) -> CommandResult<Option<GitState>> {
        let space = state.space_of(window.label())?;
        WindowSpace::new(&state.config, &space, None).git_state()
    }

    /// Whether the Space is a repository, has a remote, and is auto-committed.
    #[tauri::command]
    pub fn history_info(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
    ) -> CommandResult<HistoryInfo> {
        on_space(&window, &state, &space, |s| s.history_info())
    }

    /// `git init` in a Space that isn't a repository yet.
    #[tauri::command]
    pub fn git_init(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
    ) -> CommandResult<()> {
        on_space(&window, &state, &space, |s| s.git_init())
    }

    /// Pushes the Space's branch (off the main thread: it can take a while).
    #[tauri::command]
    pub async fn push(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
    ) -> CommandResult<()> {
        state
            .windows
            .lock()
            .unwrap()
            .space_checked(window.label(), &space)?;
        with_space(&state.config, &space, |s| s.push().map_err(message))
    }

    #[tauri::command]
    pub fn page_history(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<Vec<Commit>> {
        on_space(&window, &state, &space, |s| s.page_history(&path))
    }

    #[tauri::command]
    pub fn space_history(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
    ) -> CommandResult<Vec<LogEntry>> {
        on_space(&window, &state, &space, |s| s.space_history())
    }

    #[tauri::command]
    pub fn commit_diff(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        hash: String,
    ) -> CommandResult<CommitDiff> {
        on_space(&window, &state, &space, |s| s.commit_diff(&path, &hash))
    }

    #[tauri::command]
    pub fn page_head(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<Option<String>> {
        on_space(&window, &state, &space, |s| s.page_head(&path))
    }

    #[tauri::command]
    pub fn page_blame(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<Vec<LineBlame>> {
        on_space(&window, &state, &space, |s| s.page_blame(&path))
    }

    #[tauri::command]
    pub fn restore_page(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        hash: String,
    ) -> CommandResult<Commit> {
        on_space(&window, &state, &space, |s| s.restore_page(&path, &hash))
    }

    #[tauri::command]
    pub fn review_list(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
    ) -> CommandResult<Vec<ReviewEntry>> {
        let held = uncommitted(&state, &space);
        let now = slate_core::presence::now_seconds();
        on_space(&window, &state, &space, |s| s.review_list(now, &held))
    }

    #[tauri::command]
    pub fn review_diff(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<ReviewDiff> {
        let held = uncommitted(&state, &space);
        let now = slate_core::presence::now_seconds();
        on_space(&window, &state, &space, |s| {
            s.review_diff(&path, now, &held)
        })
    }

    /// `ga` on hunk `hunk` (0-based), or `gA` the file (`hunk` null).
    #[tauri::command]
    pub fn review_accept(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        hunk: Option<usize>,
    ) -> CommandResult<ReviewDiff> {
        let held = uncommitted(&state, &space);
        let now = slate_core::presence::now_seconds();
        on_space(&window, &state, &space, |s| {
            s.review_accept(&path, hunk, now, &held)
        })
    }

    /// `gr` on hunk `hunk` (0-based), or the whole file (`hunk` null), of
    /// the change shown when the Page read `reviewed`.
    #[tauri::command]
    pub fn review_revert(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        hunk: Option<usize>,
        reviewed: String,
    ) -> CommandResult<ReviewDiff> {
        let held = uncommitted(&state, &space);
        let now = slate_core::presence::now_seconds();
        on_space(&window, &state, &space, |s| {
            s.review_revert(&path, &reviewed, hunk, now, &held)
        })
    }

    /// The grill round in a Page's text (the open Page as typed), for
    /// WRITE's grill form; null when the text isn't a grill round.
    #[tauri::command]
    pub fn grill_round(text: String) -> Option<GrillRoundView> {
        super::grill_round(&text)
    }

    /// The open Cards and grill questions in a Page's text, for the status bar.
    #[tauri::command]
    pub fn page_counts(path: String, text: String) -> OpenCounts {
        slate_core::cards::open_counts(&path, &text)
    }

    #[tauri::command]
    pub async fn clipboard_text() -> CommandResult<String> {
        super::clipboard_text()
    }

    #[tauri::command]
    pub async fn set_clipboard_text(text: String) -> CommandResult<()> {
        super::set_clipboard_text(&text)
    }

    #[tauri::command]
    pub fn templates(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
    ) -> CommandResult<Vec<TemplateView>> {
        on_space(&window, &state, &space, |s| s.templates())
    }

    #[tauri::command]
    pub fn create_from_template(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        template: String,
        title: String,
        path: Option<String>,
    ) -> CommandResult<String> {
        let today = state.clock.today();
        on_space(&window, &state, &space, |s| {
            s.create_from_template(&template, &title, path, today)
        })
    }

    #[tauri::command]
    pub fn create_template(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        name: String,
    ) -> CommandResult<String> {
        on_space(&window, &state, &space, |s| s.create_template(&name))
    }

    /// The Pages linking to the Page at `path`.
    #[tauri::command]
    pub fn backlinks(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<Vec<Backlink>> {
        let windows = state.windows.lock().unwrap();
        let space = windows.space_checked(window.label(), &space)?;
        state.links.backlinks(&state.config, space, &path)
    }

    /// Full-text search of the Space's Pages (see slate-core `search`).
    #[tauri::command]
    pub async fn search(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        query: String,
        limit: Option<usize>,
    ) -> CommandResult<SearchResults> {
        let space = {
            let windows = state.windows.lock().unwrap();
            windows.space_checked(window.label(), &space)?.to_string()
        };
        state
            .search
            .search(&state.config, &space, &query, limit.unwrap_or(50).min(200))
    }

    /// Semantic search of the Space's Pages (see slate-core `semantic`);
    /// an error while it is off.
    #[tauri::command]
    pub async fn semantic_search(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        query: String,
        limit: Option<usize>,
    ) -> CommandResult<SearchResults> {
        let space = {
            let windows = state.windows.lock().unwrap();
            windows.space_checked(window.label(), &space)?.to_string()
        };
        state
            .semantic
            .search(&state.config, &space, &query, limit.unwrap_or(50).min(200))
    }

    /// The Pages most like the Page at `path` ("Similar pages").
    #[tauri::command]
    pub async fn similar_pages(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        limit: Option<usize>,
    ) -> CommandResult<SearchResults> {
        let space = {
            let windows = state.windows.lock().unwrap();
            windows.space_checked(window.label(), &space)?.to_string()
        };
        state
            .semantic
            .similar(&state.config, &space, &path, limit.unwrap_or(20).min(100))
    }

    /// Whether semantic search is on, and the model's size and download.
    #[tauri::command]
    pub fn semantic_status(state: tauri::State<'_, State>) -> crate::semantic::SemanticStatus {
        state.semantic.status(&state.config)
    }

    /// Turns semantic search on, downloading the model first if needed
    /// (`semantic-progress` events to every window: `[bytes, of]`), then
    /// builds the watched Spaces' vectors in the background.
    #[tauri::command]
    pub async fn enable_semantic(
        app: tauri::AppHandle,
    ) -> CommandResult<crate::semantic::SemanticStatus> {
        // The download and the first embedding take a while: off the async runtime.
        tauri::async_runtime::spawn_blocking(move || {
            use tauri::{Emitter, Manager};
            let state = app.state::<State>();
            let status = state.semantic.enable(&state.config, &|got, of| {
                let _ = app.emit(SEMANTIC_PROGRESS_EVENT, (got, of));
            })?;
            let watched: Vec<String> = state
                .watchers
                .lock()
                .unwrap()
                .watched()
                .into_iter()
                .map(str::to_string)
                .collect();
            for name in watched {
                if let Err(e) = state.semantic.warm(&state.config, &name) {
                    eprintln!("slate: semantic index of `{name}` not built: {e}");
                }
            }
            Ok(status)
        })
        .await
        .map_err(message)?
    }

    /// Turns semantic search off (the model stays in the cache).
    #[tauri::command]
    pub fn disable_semantic(
        state: tauri::State<'_, State>,
    ) -> CommandResult<crate::semantic::SemanticStatus> {
        state.semantic.disable(&state.config)
    }

    /// The Space's Harpoon pins, in order.
    #[tauri::command]
    pub fn pins(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
    ) -> CommandResult<Vec<String>> {
        on_space(&window, &state, &space, |s| s.pins())
    }

    /// Pins the Page at `path` after the others (at most four); returns the pins.
    #[tauri::command]
    pub fn pin_page(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<Vec<String>> {
        on_space(&window, &state, &space, |s| s.pin_page(&path))
    }

    /// Replaces the Space's pins (reordered or some removed); returns them.
    #[tauri::command]
    pub fn set_pins(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        pins: Vec<String>,
    ) -> CommandResult<Vec<String>> {
        on_space(&window, &state, &space, |s| s.set_pins(&pins))
    }

    #[tauri::command]
    pub fn copy_link(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<String> {
        on_space(&window, &state, &space, |s| s.copy_link(&path))
    }

    #[tauri::command]
    pub fn agents(state: tauri::State<'_, State>) -> CommandResult<AgentsView> {
        super::agents_view(&state.config, &state.agent_env)
    }

    fn agent_named(name: &str) -> CommandResult<AgentKind> {
        AgentKind::parse(name).ok_or_else(|| format!("no agent `{name}`: claude or opencode"))
    }

    fn connect_env_status(
        state: &State,
        agent: AgentKind,
    ) -> CommandResult<crate::agent::ConnectStatus> {
        let settings = state.config.load_settings().map_err(message)?.agents;
        let env = &state.agent_env;
        let slate = slate_path(&env.home);
        let status = crate::agent::connect_status(
            agent,
            state.agents.runner().as_ref(),
            &crate::agent::ConnectEnv {
                home: &env.home,
                slate: &slate,
                cli: env.find(&settings, agent),
                settings: &settings,
                path: &env.child_path(),
            },
        );
        Ok(status)
    }

    /// Settings → Agents' "Test": the agent's `--version`, and nothing else.
    #[tauri::command]
    pub async fn agent_version(
        state: tauri::State<'_, State>,
        agent: String,
    ) -> CommandResult<String> {
        let agent = agent_named(&agent)?;
        let settings = state.config.load_settings().map_err(message)?.agents;
        let env = &state.agent_env;
        let cli = env
            .find(&settings, agent)
            .ok_or_else(|| format!("{} isn't installed", agent.label()))?;
        let line = slate_core::agents::CommandLine {
            program: cli.display().to_string(),
            args: vec!["--version".to_string()],
            cwd: env.home.clone(),
            env: vec![("PATH".to_string(), env.child_path())],
            stdin: None,
        };
        let (code, out) = state.agents.runner().output(&line)?;
        if code != 0 {
            return Err(format!("`{line}` failed: {}", out.trim()));
        }
        Ok(format!("{line} → {}", out.trim()))
    }

    /// Settings → Agents → Connect: what is set up (read-only detection).
    #[tauri::command]
    pub async fn agent_connect(
        state: tauri::State<'_, State>,
        agent: String,
    ) -> CommandResult<crate::agent::ConnectStatus> {
        connect_env_status(&state, agent_named(&agent)?)
    }

    /// Runs the fix for check `check` (the user confirmed the command shown),
    /// then detects again.
    #[tauri::command]
    pub async fn agent_connect_fix(
        state: tauri::State<'_, State>,
        agent: String,
        check: String,
    ) -> CommandResult<crate::agent::ConnectStatus> {
        let agent = agent_named(&agent)?;
        let settings = state.config.load_settings().map_err(message)?.agents;
        let env = &state.agent_env;
        let slate = slate_path(&env.home);
        match (agent, check.as_str()) {
            (AgentKind::Claude, "mcp") => {
                let cli = env
                    .find(&settings, agent)
                    .ok_or("Claude Code isn't installed")?;
                let mut add = crate::agent::claude_mcp_add(&cli, &slate);
                add.env = vec![("PATH".to_string(), env.child_path())];
                let (code, out) = state.agents.runner().output(&add)?;
                if code != 0 {
                    return Err(format!("`{add}` failed: {}", out.trim()));
                }
            }
            (AgentKind::OpenCode, "mcp") => {
                let file = crate::agent::opencode_config(&env.home);
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                let (new, _) = crate::agent::opencode_mcp_edit(&text, &slate)?;
                crate::agent::write_with_backup(&file, &new, slate_core::presence::now_seconds())?;
            }
            _ => {
                return Err(format!(
                    "slate can't fix `{check}` for {}: copy the command shown",
                    agent.label()
                ));
            }
        }
        connect_env_status(&state, agent)
    }

    fn start_run(
        window: &WebviewWindow,
        state: &State,
        space: &str,
        path: &str,
        agent: Option<String>,
        mode: Option<RunMode>,
        purpose: RunFor,
    ) -> CommandResult<crate::agent::RunRecord> {
        let agent = agent.as_deref().map(agent_named).transpose()?;
        let request = on_space(window, state, space, |s| {
            s.prepare_run(path, agent, mode, purpose, &state.agent_env)
        })?;
        state.agents.run(request)
    }

    /// Runs the open Page's next sw step with `agent` (else the default),
    /// headless or in a terminal (`mode`, else the step's default).
    #[tauri::command]
    pub fn agent_run(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        agent: Option<String>,
        mode: Option<RunMode>,
    ) -> CommandResult<crate::agent::RunRecord> {
        start_run(
            &window,
            &state,
            &space,
            &path,
            agent,
            mode,
            RunFor::NextStep,
        )
    }

    /// "Send answers" on a grill round: the grill skill again on its plan,
    /// in the plan's session, with the agent of that session.
    #[tauri::command]
    pub fn agent_send_answers(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<crate::agent::RunRecord> {
        let agent = on_space(&window, &state, &space, |s| {
            Ok(s.plan_session_of(&path, &state.agent_env)
                .ok()
                .map(|(_, a, _)| a.agent))
        })?;
        start_run(
            &window,
            &state,
            &space,
            &path,
            agent.map(|a| a.name().to_string()),
            // The grill step's own: headless with Claude, a terminal with OpenCode.
            None,
            RunFor::SendAnswers,
        )
    }

    /// Stop: ends the plan's process; the session is kept.
    #[tauri::command]
    pub fn agent_stop(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<bool> {
        let plan = on_space(&window, &state, &space, |s| {
            s.with(|space| Ok(space.plan_of(&path).unwrap_or(path.clone())))
        })?;
        Ok(state.agents.stop(&space, &plan))
    }

    /// New session: stops the plan's process and drops its `agent_session:`.
    #[tauri::command]
    pub fn agent_new_session(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<()> {
        let plan = on_space(&window, &state, &space, |s| s.drop_agent_session(&path))?;
        state.agents.stop(&space, plan.as_deref().unwrap_or(&path));
        Ok(())
    }

    /// Open in terminal: the plan's session (or `session`, `<agent>:<id>`,
    /// from the Sessions view), interactively (its process here ends).
    #[tauri::command]
    pub fn agent_open_terminal(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        session: Option<String>,
    ) -> CommandResult<crate::agent::RunRecord> {
        let env = &state.agent_env;
        let (plan, stored, cwd) =
            on_space(&window, &state, &space, |s| s.plan_session_of(&path, env))?;
        let session = match session {
            Some(s) => {
                AgentSession::parse(&s).ok_or_else(|| format!("no session `{s}`: <agent>:<id>"))?
            }
            None => stored,
        };
        let mut settings = state.config.load_settings().map_err(message)?.agents;
        if let Some(cli) = env.find(&settings, session.agent) {
            let commands = super::settings_mut(&mut settings, session.agent);
            let rest: Vec<String> = commands
                .interactive
                .split_whitespace()
                .skip(1)
                .map(str::to_string)
                .collect();
            commands.interactive = std::iter::once(cli.display().to_string())
                .chain(rest)
                .collect::<Vec<_>>()
                .join(" ");
        }
        state.agents.stop(&space, &plan);
        let mut line = slate_core::agents::interactive_command(
            &settings,
            session.agent,
            None,
            &SessionUse::Resume(session.id.clone()),
            &cwd,
        )
        .map_err(message)?;
        line.env = vec![
            ("PATH".to_string(), env.child_path()),
            ("SLATE_AGENT_SESSION".to_string(), session.id.clone()),
        ];
        state
            .agents
            .open_terminal(env.terminal(&settings), env.wezterm().as_deref(), &line)?;
        Ok(crate::agent::RunRecord {
            id: 0,
            space,
            page: path,
            plan: Some(plan),
            plan_uid: None,
            agent: session.agent,
            mode: RunMode::Terminal,
            command: line.to_string(),
            prompt: String::new(),
            session: Some(session.id),
            started: slate_core::presence::now_seconds(),
            ended: Some(slate_core::presence::now_seconds()),
            exit_code: Some(0),
            pages: Vec::new(),
            running: false,
        })
    }

    fn session_named(session: &str) -> CommandResult<AgentSession> {
        AgentSession::parse(session).ok_or_else(|| format!("no session `{session}`: <agent>:<id>"))
    }

    /// The run buttons' label: the Page's next step with `agent` (else the default).
    #[tauri::command]
    pub fn next_step(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        agent: Option<String>,
    ) -> CommandResult<slate_core::agents::NextStep> {
        let agent = agent.as_deref().map(agent_named).transpose()?;
        on_space(&window, &state, &space, |s| s.next_step(&path, agent))
    }

    /// The Sessions view: the sessions of the plan holding `path`.
    #[tauri::command]
    pub fn plan_sessions(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<super::PlanSessions> {
        let mut live = state.agents.live_sessions();
        live.extend(
            slate_core::presence::read_active(
                &state.config.presence_dir(),
                slate_core::presence::now_seconds(),
            )
            .into_iter()
            .map(|p| p.id),
        );
        on_space(&window, &state, &space, |s| {
            s.plan_sessions(&path, &live, &state.agent_env)
        })
    }

    /// Make current: the plan's `agent_session:` becomes `session` (`<agent>:<id>`).
    #[tauri::command]
    pub fn session_make_current(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        session: String,
    ) -> CommandResult<()> {
        let session = session_named(&session)?;
        let plan = on_space(&window, &state, &space, |s| {
            s.make_session_current(&path, &session)
        })?;
        // A live process on another session ends; the next run resumes this one.
        if !state.agents.live_sessions().contains(&session.id) {
            state.agents.stop(&space, &plan);
        }
        Ok(())
    }

    /// Forget: the session's runs leave the plan's log (and its
    /// `agent_session:` when it is the current one).
    #[tauri::command]
    pub fn session_forget(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        session: String,
    ) -> CommandResult<()> {
        let session = session_named(&session)?;
        let plan = on_space(&window, &state, &space, |s| {
            s.forget_session(&path, &session.id)
        })?;
        if state.agents.live_sessions().contains(&session.id) {
            state.agents.stop(&space, &plan);
        }
        Ok(())
    }

    /// View conversation: the agent's own transcript of `session`, read-only.
    #[tauri::command]
    pub fn session_transcript(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        session: String,
    ) -> CommandResult<Vec<slate_core::transcript::Turn>> {
        let session = session_named(&session)?;
        on_space(&window, &state, &space, |s| {
            s.session_transcript(&path, &session, &state.agent_env)
        })
    }

    /// The PLAN sidebar's Agents tab: the sessions at work in this Space.
    #[tauri::command]
    pub fn live_sessions(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
    ) -> CommandResult<Vec<super::LiveSession>> {
        let presence = slate_core::presence::read_active(
            &state.config.presence_dir(),
            slate_core::presence::now_seconds(),
        );
        let live = state.agents.live();
        on_space(&window, &state, &space, |s| {
            s.live_sessions(&live, &presence)
        })
    }

    /// This slate's agent runs, oldest first.
    #[tauri::command]
    pub fn agent_history(state: tauri::State<'_, State>) -> Vec<crate::agent::RunRecord> {
        state.agents.history()
    }

    /// The agent sessions writing Pages lately (presence).
    #[tauri::command]
    pub fn presence(state: tauri::State<'_, State>) -> Vec<slate_core::presence::SessionPresence> {
        slate_core::presence::read_active(
            &state.config.presence_dir(),
            slate_core::presence::now_seconds(),
        )
    }

    #[tauri::command]
    pub fn for_claude(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
    ) -> CommandResult<String> {
        on_space(&window, &state, &space, |s| s.for_claude(&path))
    }

    #[tauri::command]
    pub fn save_image(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        ext: String,
        data: String,
    ) -> CommandResult<String> {
        on_space(&window, &state, &space, |s| {
            s.save_image(&path, &ext, &data)
        })
    }

    #[tauri::command]
    pub fn page_image(
        window: WebviewWindow,
        state: tauri::State<'_, State>,
        space: String,
        path: String,
        link: String,
    ) -> CommandResult<String> {
        on_space(&window, &state, &space, |s| s.page_image(&path, &link))
    }

    /// Opens a `slate://` link (from the preview) as a link clicked anywhere does.
    #[tauri::command]
    pub async fn open_link(app: tauri::AppHandle, link: String) -> CommandResult<()> {
        super::open_link(&app, &link)
    }

    /// Opens an http(s) or mailto link in the default browser or mail app.
    #[tauri::command]
    pub async fn open_external(app: tauri::AppHandle, url: String) -> CommandResult<()> {
        use tauri_plugin_opener::OpenerExt;
        let url = external_url(&url)?;
        app.opener().open_url(url, None::<&str>).map_err(message)
    }

    #[tauri::command]
    pub fn settings(state: tauri::State<'_, State>) -> CommandResult<SettingsView> {
        super::settings(&state.config, state.fonts())
    }

    #[tauri::command]
    pub fn save_settings(
        app: tauri::AppHandle,
        state: tauri::State<'_, State>,
        settings: Settings,
    ) -> CommandResult<SettingsView> {
        let view = super::save_settings(&state.config, state.fonts(), settings)?;
        super::register_capture_shortcut(&app, &view.settings);
        Ok(view)
    }

    /// Where quick capture would save `capture` (the default Space).
    #[tauri::command]
    pub fn capture_target(
        state: tauri::State<'_, State>,
        capture: Capture,
    ) -> CommandResult<super::CaptureTarget> {
        super::capture_target(&state.config, &capture)
    }

    /// Saves `capture` into the default Space; returns where it went.
    #[tauri::command]
    pub fn capture(
        state: tauri::State<'_, State>,
        capture: Capture,
    ) -> CommandResult<super::CaptureTarget> {
        let watchers = state.watchers.lock().unwrap();
        super::capture(&state.config, &watchers, &capture, state.clock.today())
    }
}

/// The font families installed on this Mac, sorted and without duplicates.
/// The `slate` to register as an MCP server: `~/.local/bin/slate` (what
/// `make install` links) when it is there, else this binary.
fn slate_path(home: &std::path::Path) -> PathBuf {
    let linked = home.join(".local/bin/slate");
    if linked.exists() {
        return linked;
    }
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("slate"))
}

fn installed_fonts() -> Vec<String> {
    let mut families = font_kit::source::SystemSource::new()
        .all_families()
        .unwrap_or_default();
    families.retain(|f| !f.starts_with('.'));
    families.sort_by_key(|f| f.to_lowercase());
    families.dedup();
    families
}

/// The windows to open on start: the last session's or the startup Space
/// (see `slate_core::session::startup_windows`). With a broken config, one
/// window on whatever Space the config falls back to, which shows the error.
fn startup_windows(config: &SpacesConfig) -> Vec<SessionWindow> {
    let Ok(spaces) = config.load() else {
        return vec![SessionWindow {
            space: String::new(),
            page: None,
            mode: None,
        }];
    };
    let startup = config.load_settings().unwrap_or_default().startup;
    let last = config.load_session().unwrap_or_else(|e| {
        eprintln!("slate: starting a new session: {e}");
        Session::default()
    });
    slate_core::session::startup_windows(&spaces, &startup, &last)
}

/// Opens the windows, then `links` (`slate://` links `slate` was started
/// with), and runs until the last one closes. A second `slate` launch hands
/// its links to this one and exits; links clicked anywhere arrive through
/// the `slate://` scheme (`tauri.conf.json`).
pub fn run(
    config: SpacesConfig,
    clock: Arc<dyn Clock>,
    links: Vec<String>,
) -> Result<(), tauri::Error> {
    let first = startup_windows(&config);
    let handle: Arc<OnceLock<tauri::AppHandle>> = Arc::new(OnceLock::new());
    let agents = crate::agent::AgentRuns::new(
        Arc::new(crate::agent::RealRunner),
        {
            let handle = handle.clone();
            Arc::new(move |event| {
                use tauri::Emitter;
                if let Some(app) = handle.get() {
                    if let crate::agent::AgentEvent::Run { run } = &event {
                        notify_run(app, run);
                    }
                    let _ = app.emit(AGENT_EVENT, event);
                }
            })
        },
        Arc::new(slate_core::presence::now_seconds),
    )
    .with_log(slate_core::runs::RunLog::new(config.runs_dir()));
    let agent_env = AgentEnv::from_config(&config);
    let repo_runner = Arc::new(slate_core::runner::SystemRunner::new(
        agent_env.extra.clone(),
    ));
    // What is waiting already when slate starts doesn't notify.
    let notifier = Notifier::new(&today(&config, clock.today()).unwrap_or_default());
    let app = tauri::Builder::default()
        // First, so a second launch goes no further. Its links reach
        // `on_open_url` through the deep-link feature only on Windows and
        // Linux (a lone link); `handoff` opens the rest.
        .plugin(tauri_plugin_single_instance::init(
            |app, argv, _cwd| match handoff(&argv, DEEP_LINK_FORWARDS_ARGV) {
                Handoff::Focus => focus_first(app),
                Handoff::Open(links) => open_links(app, &links),
                Handoff::Forwarded => {}
            },
        ))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(State {
            config,
            clock,
            fonts: OnceLock::new(),
            windows: Mutex::new(Windows::default()),
            watchers: Mutex::new(SpaceWatchers::default()),
            links: SpaceLinks::default(),
            search: SpaceSearch::default(),
            semantic: crate::semantic::SpaceSemantic::new(slate_core::minilm::fake_from_env()),
            quitting: AtomicBool::new(false),
            agents,
            agent_env,
            notifier: Mutex::new(notifier),
            notified: Mutex::new(HashMap::new()),
            capture_shortcut: Mutex::new(None),
            history: Mutex::new(AutoCommit::default()),
            repo_status: crate::repo::RepoStatusCache::new(
                repo_runner,
                crate::repo::REPO_STATUS_TTL,
            ),
        })
        .setup(move |app| {
            use tauri::Manager;
            let _ = handle.set(app.handle().clone());
            let handle = app.handle().clone();
            {
                // Idle agent sessions end after `[agents] idle_minutes`.
                let handle = handle.clone();
                std::thread::spawn(move || {
                    loop {
                        std::thread::sleep(std::time::Duration::from_secs(60));
                        let state = handle.state::<State>();
                        let idle = state
                            .config
                            .load_settings()
                            .map(|s| s.agents.idle_minutes)
                            .unwrap_or(30);
                        state
                            .agents
                            .reap_idle(slate_core::presence::now_seconds(), idle);
                    }
                });
            }
            {
                // Auto-commit: Pages go in once their quiet period passes.
                let handle = handle.clone();
                std::thread::spawn(move || {
                    loop {
                        std::thread::sleep(std::time::Duration::from_secs(1));
                        commit_due(&handle, false);
                    }
                });
            }
            let mut windows = first.into_iter();
            if let Some(main) = windows.next() {
                let state = app.state::<State>();
                {
                    let mut windows = state.windows.lock().unwrap();
                    windows.open(MAIN_WINDOW, &main.space, main.page);
                    windows.set_mode(MAIN_WINDOW, main.mode.unwrap_or_default());
                }
                if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                    let _ = window.set_title(&title(&main.space));
                }
            }
            for window in windows {
                if let Err(e) = open_window(&handle, &window.space, window.page, window.mode) {
                    eprintln!("slate: couldn't reopen `{}`: {e}", window.space);
                }
            }
            app.state::<State>().save_session();
            sync_watchers(&handle);
            {
                // A notification's click opens its Page.
                use tauri_plugin_notification::NotificationExt;
                let clicked = handle.clone();
                let _ = app.notification().on_action(move |performed| {
                    let Some(id) = performed.notification().map(|n| n.id()) else {
                        return;
                    };
                    let state = clicked.state::<State>();
                    let link = state.notified.lock().unwrap().get(&id).cloned();
                    if let Some(link) = link {
                        open_links(&clicked, &[link]);
                    }
                });
                let settings = app
                    .state::<State>()
                    .config
                    .load_settings()
                    .unwrap_or_default();
                register_capture_shortcut(&handle, &settings);
            }
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let opened = handle.clone();
                app.deep_link().on_open_url(move |event| {
                    let urls: Vec<String> = event.urls().iter().map(|u| u.to_string()).collect();
                    open_links(&opened, &urls);
                });
                let mut links = links.clone();
                if let Ok(Some(urls)) = app.deep_link().get_current() {
                    links.extend(urls.iter().map(|u| u.to_string()));
                }
                open_links(&handle, &links);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            use tauri::Manager;
            if let tauri::WindowEvent::Destroyed = event {
                let state = window.state::<State>();
                if !state.quitting.load(Ordering::Relaxed) {
                    state.windows.lock().unwrap().close(window.label());
                    state.save_session();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::space,
            commands::spaces,
            commands::open_space,
            commands::switch_space,
            commands::create_space,
            commands::add_space,
            commands::set_mcp_access,
            commands::pick_folder,
            commands::set_open_page,
            commands::set_mode,
            commands::read_page,
            commands::search,
            commands::semantic_search,
            commands::similar_pages,
            commands::semantic_status,
            commands::enable_semantic,
            commands::disable_semantic,
            commands::save_page,
            commands::toggle_task,
            commands::keep_conflict,
            commands::create_page,
            commands::move_page,
            commands::delete_page,
            commands::board,
            commands::plans,
            commands::unfiled,
            commands::projects,
            commands::file_plan,
            commands::recent_pages,
            commands::set_card,
            commands::set_page,
            commands::approve_spec,
            commands::add_page_card,
            commands::grill_questions,
            commands::answer_grill,
            commands::grill_round,
            commands::reopen_grill,
            commands::rephrase_grill,
            commands::add_card,
            commands::today,
            commands::todos,
            commands::add_todo,
            commands::push_todo,
            commands::make_plan,
            commands::add_ticket,
            commands::delete_todo,
            commands::add_grill_round,
            commands::cycle_state,
            commands::today_date,
            commands::create_folder,
            commands::git_state,
            commands::history_info,
            commands::git_init,
            commands::push,
            commands::page_history,
            commands::space_history,
            commands::commit_diff,
            commands::page_head,
            commands::page_blame,
            commands::restore_page,
            commands::review_list,
            commands::review_diff,
            commands::review_accept,
            commands::review_revert,
            commands::page_counts,
            commands::clipboard_text,
            commands::set_clipboard_text,
            commands::settings,
            commands::save_settings,
            commands::templates,
            commands::create_from_template,
            commands::create_template,
            commands::backlinks,
            commands::pins,
            commands::pin_page,
            commands::set_pins,
            commands::copy_link,
            commands::save_image,
            commands::page_image,
            commands::for_claude,
            commands::open_link,
            commands::open_external,
            commands::agents,
            commands::agent_version,
            commands::agent_connect,
            commands::agent_connect_fix,
            commands::agent_run,
            commands::agent_send_answers,
            commands::agent_stop,
            commands::agent_new_session,
            commands::agent_open_terminal,
            commands::agent_history,
            commands::next_step,
            commands::plan_sessions,
            commands::session_make_current,
            commands::session_forget,
            commands::session_transcript,
            commands::live_sessions,
            commands::presence,
            commands::capture_target,
            commands::capture,
            commands::plan_pipeline,
            commands::plan_stack,
            commands::repo_status,
            commands::insights,
            commands::weekly_review,
        ])
        .build(tauri::generate_context!())?;
    app.run(|app, event| {
        use tauri::Manager;
        match event {
            tauri::RunEvent::ExitRequested { .. } => {
                app.state::<State>().quitting.store(true, Ordering::Relaxed);
            }
            // Quitting ends every agent process; the next run resumes by id.
            tauri::RunEvent::Exit => {
                app.state::<State>().agents.stop_all();
                // What waits for its quiet period goes in now.
                commit_due(app, true);
            }
            _ => {}
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use slate_core::cards::CardStatus;

    fn config_with_space(root: &std::path::Path) -> SpacesConfig {
        let space = root.join("notes");
        std::fs::create_dir_all(space.join("plans")).unwrap();
        std::fs::write(space.join("plans/a.md"), "---\nuid: k3f9x2qa\n---\n# A\n").unwrap();
        std::fs::write(space.join("b.md"), "# B\n").unwrap();
        std::fs::create_dir_all(root.join("config")).unwrap();
        std::fs::write(
            root.join("config/config.toml"),
            format!(
                "[[space]]\nname = \"notes\"\npath = \"{}\"\n",
                space.display()
            ),
        )
        .unwrap();
        SpacesConfig::new(root.join("config"), root.join("home"))
            .with_cache_root(root.join("cache"))
    }

    #[test]
    fn the_webview_runs_under_a_strict_content_security_policy() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        for key in ["csp", "devCsp"] {
            let csp = conf["app"]["security"][key].as_str().unwrap_or_default();
            assert!(csp.contains("default-src 'self'"), "{key}: {csp}");
            assert!(csp.contains("script-src 'self';"), "{key}: {csp}");
            assert!(csp.contains("connect-src 'self' ipc:"), "{key}: {csp}");
            assert!(!csp.contains("unsafe-eval"), "{key}: {csp}");
        }
    }

    #[test]
    fn the_scheme_the_app_registers_is_the_one_the_cores_links_use() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let schemes = conf["plugins"]["deep-link"]["desktop"]["schemes"]
            .as_array()
            .unwrap();
        assert_eq!(schemes.len(), 1);
        let scheme = schemes[0].as_str().unwrap();

        // Copy link's links, and what route_link parses, are in that scheme.
        for link in [
            Link::page("notes", "k3f9x2qa"),
            Link::open("notes", "plans/a.md"),
        ] {
            let text = link.to_string();
            assert!(text.starts_with(&format!("{scheme}://")), "{text}");
            assert_eq!(Link::parse(&text).unwrap(), link);
        }
        // The single-instance handoff takes links in that scheme.
        let argv = vec!["slate".to_string(), format!("{scheme}://notes/open/b")];
        assert_eq!(handoff(&argv, false), Handoff::Open(argv[1..].to_vec()));
    }

    fn notes(config: &SpacesConfig) -> WindowSpace<'_> {
        WindowSpace::new(config, "notes", None)
    }

    /// The Space's line Cards in Board columns (slate-core's `board`).
    fn line_board(
        notes: &WindowSpace<'_>,
        filter: &BoardFilter,
        today: Date,
    ) -> slate_core::board::Board {
        notes
            .with(|s| s.board(filter, today).map_err(message))
            .unwrap()
    }

    #[test]
    fn a_save_based_on_text_the_disk_no_longer_has_writes_nothing_and_returns_the_disks_text() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::write(root.path().join("notes/b.md"), "# B, by Claude\n").unwrap();

        let saved = notes(&config).save_page("b.md", "# B\n", "# B, mine\n");

        assert_eq!(
            saved.unwrap(),
            Saved::Changed {
                disk: "# B, by Claude\n".to_string()
            }
        );
        assert_eq!(
            serde_json::to_value(Saved::Saved).unwrap(),
            serde_json::json!({ "kind": "saved" })
        );
        assert_eq!(
            notes(&config).read_page("b.md").unwrap(),
            "# B, by Claude\n"
        );
    }

    #[test]
    fn a_conflicts_losing_side_is_kept_in_the_spaces_cache_folder() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let at: DateTime = "2026-12-24T09:30:00".parse().unwrap();

        let kept = notes(&config)
            .keep_conflict("plans/a.md", "# mine\n", at)
            .unwrap();

        assert_eq!(
            kept,
            root.path()
                .join("cache/notes/conflicts/plans/a.2026-12-24T09-30-00.md")
        );
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "# mine\n");
    }

    #[test]
    fn a_command_for_the_space_a_window_showed_before_a_switch_is_refused() {
        let mut windows = Windows::default();
        windows.open("main", "notes", None);

        assert_eq!(windows.space_checked("main", "notes"), Ok("notes"));
        windows.switch("main", "work");
        assert_eq!(
            windows.space_checked("main", "notes"),
            Err("this window shows Space `work` now, not `notes`".to_string())
        );
    }

    #[test]
    fn switching_to_a_space_another_window_shows_names_that_window_and_changes_nothing() {
        let mut windows = Windows::default();
        windows.open("main", "notes", Some("a.md".to_string()));
        windows.open("space-2", "work", None);

        assert_eq!(windows.switch("main", "work"), Some("space-2".to_string()));
        assert_eq!(windows.space_of("main"), Some("notes"));
        assert_eq!(windows.page_of("main"), Some("a.md"));
        assert_eq!(windows.switch("space-2", "work"), None, "its own Space");
    }

    #[test]
    fn a_window_that_fails_to_open_is_taken_back_out_of_the_session() {
        let windows = Mutex::new(Windows::default());
        windows.lock().unwrap().open("main", "notes", None);
        let before = windows.lock().unwrap().session();

        let err = open_window_with(&windows, "work", None, None, |_| {
            Err("no window".to_string())
        });
        let opened = open_window_with(&windows, "chalk", None, None, |_| Ok(())).unwrap();

        assert_eq!(err, Err("no window".to_string()));
        assert_eq!(windows.lock().unwrap().showing("work"), None);
        let mut after = before.windows.clone();
        after.push(SessionWindow {
            space: "chalk".to_string(),
            page: None,
            mode: None,
        });
        assert_eq!(windows.lock().unwrap().session().windows, after);
        assert_eq!(
            windows.lock().unwrap().showing("chalk"),
            Some(opened.as_str())
        );
    }

    #[test]
    fn space_lists_a_spaces_pages_and_the_page_to_reopen() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        assert_eq!(
            space(&config, "notes", Some("b.md"), AppMode::Review).unwrap(),
            SpaceView {
                name: "notes".to_string(),
                path: root.path().join("notes"),
                exists: true,
                pages: vec!["b.md".to_string(), "plans/a.md".to_string()],
                folders: vec!["plans".to_string()],
                page: Some("b.md".to_string()),
                mode: AppMode::Review,
            }
        );
    }

    #[test]
    fn a_space_whose_folder_is_missing_has_no_pages_until_created() {
        let root = tempfile::tempdir().unwrap();
        let config = SpacesConfig::new(root.path().join("config"), root.path().join("home"))
            .with_cache_root(root.path().join("cache"));

        let missing = space(&config, "chalk", None, AppMode::Write).unwrap();
        create_space(&config, "chalk").unwrap();
        WindowSpace::new(&config, "chalk", None)
            .save_page("a.md", "", "# A\n")
            .unwrap();
        let created = space(&config, "chalk", None, AppMode::Write).unwrap();

        assert_eq!((missing.exists, missing.pages.len()), (false, 0));
        assert_eq!(missing.path, root.path().join("home/chalk"));
        assert!(created.exists);
        assert_eq!(created.pages, ["a.md"]);
        assert!(root.path().join("home/chalk/.git").is_dir());
    }

    #[test]
    fn spaces_lists_each_with_its_default_mcp_access_and_folder() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("home/work")).unwrap();

        add_space(
            &config,
            "work",
            &root.path().join("home/work").display().to_string(),
        )
        .unwrap();
        set_mcp_access(&config, "work", McpAccess::ReadOnly).unwrap();
        let listed = spaces(&config).unwrap();

        assert_eq!(
            listed,
            [
                SpaceInfo {
                    name: "notes".to_string(),
                    path: root.path().join("notes"),
                    default: true,
                    mcp: McpAccess::ReadWrite,
                    exists: true,
                },
                SpaceInfo {
                    name: "work".to_string(),
                    path: root.path().join("home/work"),
                    default: false,
                    mcp: McpAccess::ReadOnly,
                    exists: true,
                },
            ]
        );
        assert_eq!(
            serde_json::to_value(&listed[1]).unwrap()["mcp"],
            "read-only"
        );
    }

    #[test]
    fn adding_a_space_with_a_taken_name_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        let err = add_space(&config, "notes", &root.path().display().to_string()).unwrap_err();

        assert!(err.contains("`notes` is listed twice"), "{err}");
    }

    #[test]
    fn pages_are_read_in_the_named_space() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("home/work")).unwrap();
        std::fs::write(root.path().join("home/work/b.md"), "# Work B\n").unwrap();
        add_space(
            &config,
            "work",
            &root.path().join("home/work").display().to_string(),
        )
        .unwrap();

        assert_eq!(
            WindowSpace::new(&config, "work", None)
                .read_page("b.md")
                .unwrap(),
            "# Work B\n"
        );
        assert_eq!(notes(&config).read_page("b.md").unwrap(), "# B\n");
    }

    #[test]
    fn git_state_is_none_for_a_space_that_is_not_a_repo_and_the_branch_once_it_is() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        assert_eq!(notes(&config).git_state().unwrap(), None);

        create_space(&config, "notes").unwrap();
        let state = notes(&config).git_state().unwrap().expect("a git repo");
        // plans/a.md and b.md, not committed yet.
        assert_eq!(state.uncommitted, 2, "{state:?}");
    }

    #[test]
    fn windows_track_their_space_and_page_as_the_session() {
        let mut windows = Windows::default();
        windows.open("main", "notes", Some("a.md".to_string()));
        let second = windows.new_label();
        windows.open(&second, "work", None);
        windows.set_page(&second, Some("b.md".to_string()));

        assert_eq!(windows.showing("work"), Some(second.as_str()));
        assert_eq!(windows.showing("gone"), None);
        assert_ne!(second, "main");
        assert_eq!(
            windows.session(),
            Session {
                windows: vec![
                    SessionWindow {
                        space: "notes".to_string(),
                        page: Some("a.md".to_string()),
                        mode: None,
                    },
                    SessionWindow {
                        space: "work".to_string(),
                        page: Some("b.md".to_string()),
                        mode: None,
                    },
                ],
            }
        );

        assert_eq!(windows.switch("main", "chalk"), None);
        assert_eq!(windows.space_of("main"), Some("chalk"));
        assert_eq!(windows.page_of("main"), None);
    }

    #[test]
    fn a_windows_app_mode_is_kept_in_the_session_and_across_a_space_switch() {
        let mut windows = Windows::default();
        windows.open("main", "notes", Some("a.md".to_string()));
        assert_eq!(windows.mode_of("main"), AppMode::Write);

        windows.set_mode("main", AppMode::Plan);
        windows.switch("main", "work");

        assert_eq!(windows.mode_of("main"), AppMode::Plan);
        assert_eq!(windows.session().windows[0].mode, Some(AppMode::Plan));
        windows.set_mode("main", AppMode::Write);
        assert_eq!(
            windows.session().windows[0].mode,
            None,
            "WRITE, the default, is left out of session.toml"
        );
    }

    #[test]
    fn a_window_reopened_from_the_session_gets_its_mode_back() {
        let windows = Mutex::new(Windows::default());

        let label =
            open_window_with(&windows, "work", None, Some(AppMode::Today), |_| Ok(())).unwrap();

        assert_eq!(windows.lock().unwrap().mode_of(&label), AppMode::Today);
    }

    #[test]
    fn closing_a_window_drops_it_from_the_session_but_the_last_one_stays() {
        let mut windows = Windows::default();
        windows.open("main", "notes", None);
        let second = windows.new_label();
        windows.open(&second, "work", None);

        windows.close("main");
        windows.close(&second);

        assert_eq!(
            windows.session().windows,
            [SessionWindow {
                space: "work".to_string(),
                page: None,
                mode: None,
            }]
        );
        assert_ne!(windows.new_label(), second, "labels aren't reused");
    }

    #[test]
    fn the_sidebars_page_commands_make_move_and_delete_pages_and_folders_in_the_space() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let notes = notes(&config);

        notes.create_page("inbox/idea.md").unwrap();
        notes.create_folder("archive/2026").unwrap();
        notes.move_page("plans/a.md", "archive/a.md").unwrap();
        let copy = notes
            .delete_page("b.md", "2026-12-24T09:30:00".parse().unwrap())
            .unwrap();
        assert_eq!(
            copy,
            root.path()
                .join("cache/notes/trash/b.2026-12-24T09-30-00.md")
        );
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "# B\n");

        let view = space(&config, "notes", None, AppMode::Write).unwrap();
        assert_eq!(view.pages, ["archive/a.md", "inbox/idea.md"]);
        assert_eq!(view.folders, ["archive", "archive/2026", "inbox", "plans"]);
        assert_eq!(
            notes.create_page("inbox/idea.md"),
            Err("there is already a Page `inbox/idea.md` in Space `notes`".to_string())
        );
        assert!(notes.move_page("archive/a.md", "../out.md").is_err());
        assert!(!root.path().join("out.md").exists());
    }

    #[test]
    fn a_saved_page_reads_back_and_keeps_its_uid() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        let notes = notes(&config);
        let read = notes.read_page("plans/a.md").unwrap();
        let saved = notes.save_page("plans/a.md", &read, "# A, edited\n");

        assert_eq!(saved.unwrap(), Saved::Saved);
        assert_eq!(
            notes.read_page("plans/a.md").unwrap(),
            "---\nuid: k3f9x2qa\n---\n# A, edited\n"
        );
    }

    #[test]
    fn toggling_a_task_ticks_a_card_with_its_done_date_and_returns_the_page() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let notes = notes(&config);
        notes
            .save_page(
                "b.md",
                "# B\n",
                "# B\n* [ ] Ship [status: in-progress]\n- [ ] plain\n",
            )
            .unwrap();
        let today: Date = "2026-12-24".parse().unwrap();

        let card = notes.toggle_task("b.md", 2, "* [ ] Ship [status: in-progress]", today);
        let plain = notes.toggle_task("b.md", 3, "- [ ] plain", today);

        let after = "# B\n* [x] Ship [status: in-progress] [done: 2026-12-24]\n- [x] plain\n";
        assert_eq!(
            card.unwrap(),
            ToggledTask {
                done: true,
                text: "# B\n* [x] Ship [status: in-progress] [done: 2026-12-24]\n- [ ] plain\n"
                    .to_string(),
            }
        );
        assert_eq!(
            plain.unwrap(),
            ToggledTask {
                done: true,
                text: after.to_string(),
            }
        );
        assert_eq!(notes.read_page("b.md").unwrap(), after);
    }

    #[test]
    fn toggling_a_line_that_changed_is_an_error_and_changes_nothing() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let today: Date = "2026-12-24".parse().unwrap();

        let notes = notes(&config);

        let err = notes
            .toggle_task("b.md", 1, "- [ ] gone", today)
            .unwrap_err();

        assert!(err.contains("line 1 of `b.md`"), "{err}");
        assert_eq!(notes.read_page("b.md").unwrap(), "# B\n");
    }

    #[test]
    fn settings_resolve_the_font_from_the_installed_families() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let fonts = vec!["Menlo".to_string(), "Monaspace Neon".to_string()];

        let view = settings(&config, &fonts).unwrap();
        assert_eq!(view.font, "Monaspace Neon");

        let mut chosen = view.settings;
        chosen.appearance.font_family = Some("Menlo".to_string());
        let view = save_settings(&config, &fonts, chosen).unwrap();
        assert_eq!(view.font, "Menlo");
        assert_eq!(spaces(&config).unwrap()[0].name, "notes");
    }

    #[test]
    fn saving_settings_keeps_semantic_search_as_it_was_turned_on_or_off() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let mut on = config.load_settings().unwrap();
        on.semantic.enabled = true;
        config.save_settings(&on).unwrap();

        // Settings as the UI had them before semantic search was turned on.
        let mut stale = on.clone();
        stale.semantic.enabled = false;
        stale.editor.vim = false;
        let view = save_settings(&config, &[], stale).unwrap();

        assert!(view.settings.semantic.enabled);
        assert!(!view.settings.editor.vim);
    }

    #[test]
    fn the_settings_view_carries_the_leader_actions_groups_and_reserved_shortcuts() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        let view = serde_json::to_value(settings(&config, &[]).unwrap()).unwrap();

        let actions = view["leader_actions"].as_array().unwrap();
        assert_eq!(actions.len(), slate_core::settings::LeaderAction::ALL.len());
        assert_eq!(
            actions[1],
            serde_json::json!({ "name": "quick-switcher", "label": "Quick switcher", "keys": "ff" })
        );
        assert!(
            view["leader_groups"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!({ "prefix": "f", "label": "Find" }))
        );
        assert!(
            view["reserved_shortcuts"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["shortcut"] == "ctrl+y" && r["what"].as_str().unwrap().contains("grill"))
        );
    }

    /// The Space `notes`' watcher on a manual clock, with its batches on a channel.
    fn watched(
        config: &SpacesConfig,
    ) -> (
        Watcher,
        Arc<slate_core::watcher::ManualTiming>,
        std::sync::mpsc::Receiver<PageChanges>,
    ) {
        let timing = Arc::new(slate_core::watcher::ManualTiming::new());
        let (tx, rx) = std::sync::mpsc::channel();
        let watcher = watch(config, "notes", timing.clone(), move |c| {
            let _ = tx.send(c);
        })
        .unwrap();
        (watcher, timing, rx)
    }

    /// Waits for the watcher to see events on `paths`, then for its batch.
    fn next_batch(
        watcher: &Watcher,
        timing: &slate_core::watcher::ManualTiming,
        rx: &std::sync::mpsc::Receiver<PageChanges>,
        paths: &[&str],
    ) -> PageChanges {
        use std::time::{Duration, Instant};
        let until = Instant::now() + Duration::from_secs(10);
        while !paths
            .iter()
            .all(|p| watcher.pending().iter().any(|q| q == p))
        {
            assert!(Instant::now() < until, "pending: {:?}", watcher.pending());
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(150));
        timing.advance(slate_core::watcher::DEBOUNCE);
        rx.recv_timeout(Duration::from_secs(5)).unwrap()
    }

    fn change(path: &str, kind: slate_core::watcher::ChangeKind, origin: Origin) -> Change {
        Change {
            path: path.to_string(),
            kind,
            origin,
        }
    }

    #[test]
    fn the_spaces_watcher_marks_the_apps_own_saves_and_ticks_and_sends_outside_changes_too() {
        use slate_core::watcher::ChangeKind;
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let (watcher, timing, rx) = watched(&config);
        let today: Date = "2026-12-24".parse().unwrap();

        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        notes
            .save_page("b.md", "# B\n", "# B\n- [ ] milk\n")
            .unwrap();
        notes.toggle_task("b.md", 2, "- [ ] milk", today).unwrap();
        std::fs::write(root.path().join("notes/plans/a.md"), "# A, by Claude\n").unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["b.md", "plans/a.md"]);

        assert_eq!(
            batch,
            PageChanges {
                space: "notes".to_string(),
                changes: vec![
                    change("b.md", ChangeKind::Changed, Origin::Own),
                    change("plans/a.md", ChangeKind::Changed, Origin::Outside),
                ],
            }
        );
        assert!(
            root.path().join("cache/notes").is_dir(),
            "the Space's cache folder"
        );
    }

    #[test]
    fn the_weekly_review_is_the_apps_own_write_and_a_second_run_leaves_it() {
        use slate_core::watcher::ChangeKind;
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let (watcher, timing, rx) = watched(&config);
        let today: Date = "2026-12-24".parse().unwrap();

        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        let review = notes.weekly_review(today).unwrap();
        assert_eq!(
            (review.path.as_str(), review.created),
            ("reviews/weekly/2026-W52.md", true)
        );
        let batch = next_batch(&watcher, &timing, &rx, &["reviews/weekly/2026-W52.md"]);
        assert_eq!(
            batch.changes,
            vec![change(
                "reviews/weekly/2026-W52.md",
                ChangeKind::Added,
                Origin::Own
            )]
        );
        assert!(!notes.weekly_review(today).unwrap().created);
    }

    #[test]
    fn insights_take_a_range_and_refuse_another() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let today: Date = "2026-12-24".parse().unwrap();
        let week = insights(&config, 7, None, today).unwrap();
        assert_eq!(
            (week.from.as_str(), week.spaces.clone()),
            ("2026-12-18", vec!["notes".to_string()])
        );
        assert!(
            insights(&config, 5, None, today)
                .unwrap_err()
                .contains("7, 14, 30 or 90")
        );
    }

    #[test]
    fn backlinks_follow_the_watchers_batches_including_the_apps_own_writes() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let (watcher, timing, rx) = watched(&config);
        let links = SpaceLinks::default();
        assert_eq!(links.backlinks(&config, "notes", "b.md").unwrap(), vec![]);

        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        notes
            .save_page(
                "plans/a.md",
                "---\nuid: k3f9x2qa\n---\n# A\n",
                "# A\n\nSee [[b]].\n",
            )
            .unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["plans/a.md"]);
        links.follow(&config, &batch);

        assert_eq!(
            links.backlinks(&config, "notes", "b.md").unwrap(),
            vec![Backlink {
                path: "plans/a.md".to_string(),
                // After the uid the save kept.
                line: 6,
                text: "See [[b]].".to_string(),
            }]
        );
    }

    #[test]
    fn search_follows_the_watchers_batches_including_the_apps_own_writes() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let (watcher, timing, rx) = watched(&config);
        let search = SpaceSearch::default();
        let paths = |query: &str| -> Vec<String> {
            search
                .search(&config, "notes", query, 10)
                .unwrap()
                .hits
                .into_iter()
                .map(|h| h.path)
                .collect()
        };
        assert_eq!(paths("heron"), Vec::<String>::new());

        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        notes
            .save_page("b.md", "# B\n", "# B\n\nA heron.\n")
            .unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["b.md"]);
        search.follow(&config, &batch);
        assert_eq!(paths("heron"), ["b.md"]);

        notes.move_page("b.md", "plans/c.md").unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["b.md", "plans/c.md"]);
        search.follow(&config, &batch);
        assert_eq!(paths("heron"), ["plans/c.md"]);
        assert!(root.path().join("cache/notes/search").is_dir());
    }

    #[test]
    fn a_forgotten_search_index_catches_up_when_opened_again() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let search = SpaceSearch::default();
        search.warm(&config, "notes").unwrap();

        // Changed while nothing watched.
        std::fs::write(root.path().join("notes/d.md"), "A heron.\n").unwrap();
        search.forget("notes");

        let found = search.search(&config, "notes", "heron", 10).unwrap();
        assert_eq!(found.total, 1);
        assert_eq!(found.hits[0].path, "d.md");
        assert!(search.search(&config, "nowhere", "heron", 10).is_err());
    }

    #[test]
    fn backlinks_follow_a_rename_of_the_linking_page() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::write(root.path().join("notes/c.md"), "# C\n\nSee [[b]].\n").unwrap();
        let (watcher, timing, rx) = watched(&config);
        let links = SpaceLinks::default();
        let from_c = |path: &str| Backlink {
            path: path.to_string(),
            line: 3,
            text: "See [[b]].".to_string(),
        };
        assert_eq!(
            links.backlinks(&config, "notes", "b.md").unwrap(),
            vec![from_c("c.md")]
        );

        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        notes.move_page("c.md", "plans/d.md").unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["c.md", "plans/d.md"]);
        links.follow(&config, &batch);
        assert_eq!(
            links.backlinks(&config, "notes", "b.md").unwrap(),
            vec![from_c("plans/d.md")]
        );

        notes.move_page("b.md", "e.md").unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["b.md", "e.md"]);
        links.follow(&config, &batch);
        // `[[b]]` names the old Page, so the renamed one has no backlinks.
        assert_eq!(links.backlinks(&config, "notes", "e.md").unwrap(), vec![]);
    }

    #[test]
    fn a_spaces_links_graph_is_rebuilt_once_its_watcher_is_started_again() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let links = SpaceLinks::default();
        let mut watchers = SpaceWatchers::default();
        let mut start = |name: &str| {
            let timing = Arc::new(slate_core::watcher::ManualTiming::new());
            watch(&config, name, timing, |_| {})
        };
        let mut sync = |watchers: &mut SpaceWatchers| {
            watchers.sync(&config.load().unwrap(), &mut start, &links);
        };
        sync(&mut watchers);
        assert_eq!(links.backlinks(&config, "notes", "b.md").unwrap(), vec![]);

        // Unwatched while the folder is away: changes then go unseen.
        let away = root.path().join("away");
        std::fs::rename(root.path().join("notes"), &away).unwrap();
        sync(&mut watchers);
        std::fs::write(away.join("c.md"), "See [[b]].\n").unwrap();
        std::fs::rename(&away, root.path().join("notes")).unwrap();
        sync(&mut watchers);

        assert_eq!(
            links.backlinks(&config, "notes", "b.md").unwrap(),
            vec![Backlink {
                path: "c.md".to_string(),
                line: 1,
                text: "See [[b]].".to_string(),
            }]
        );
    }

    #[test]
    fn pins_follow_a_page_moved_or_deleted_from_the_app() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let notes = notes(&config);
        notes.pin_page("b").unwrap();
        notes.pin_page("k3f9x2qa").unwrap();
        assert_eq!(notes.pins().unwrap(), ["b.md", "plans/a.md"]);

        notes.move_page("b.md", "done/b.md").unwrap();
        let at = "2026-12-24T10:00:00".parse().unwrap();
        notes.delete_page("plans/a.md", at).unwrap();

        assert_eq!(notes.pins().unwrap(), ["done/b.md"]);
        assert_eq!(
            notes.pin_page("nope").unwrap_err(),
            "no Page `nope.md` in Space `notes`"
        );
    }

    #[test]
    fn new_from_template_lands_in_the_inbox_and_new_template_in_templates() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let today: Date = "2026-12-24".parse().unwrap();

        let made = notes(&config).create_template("Meeting").unwrap();
        let page = notes(&config)
            .create_from_template("Meeting", "Standup", None, today)
            .unwrap();
        let listed = notes(&config).templates().unwrap();

        assert_eq!(made, "templates/Meeting.md");
        assert_eq!(page, "inbox/Standup.md");
        assert_eq!(listed[0].name, "Plan");
        assert_eq!(listed[0].source, "built-in");
        let meeting = listed.iter().find(|t| t.name == "Meeting").unwrap();
        assert_eq!(meeting.source, "space");
        assert_eq!(meeting.path.as_deref(), Some("templates/Meeting.md"));
    }

    #[test]
    fn moving_a_page_by_its_uid_marks_its_old_path_removed_as_the_apps_own() {
        use slate_core::watcher::ChangeKind;
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let (watcher, timing, rx) = watched(&config);

        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        notes.move_page("k3f9x2qa", "c.md").unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["c.md", "plans/a.md"]);

        assert_eq!(
            batch.changes,
            [
                change("c.md", ChangeKind::Added, Origin::Own),
                change("plans/a.md", ChangeKind::Removed, Origin::Own),
            ]
        );
    }

    #[test]
    fn a_batch_goes_to_every_window_and_its_outside_changes_to_the_window_showing_the_space() {
        use slate_core::watcher::ChangeKind;
        let mut windows = Windows::default();
        windows.open("main", "notes", None);
        windows.open("space-2", "work", None);
        let batch = |space: &str| PageChanges {
            space: space.to_string(),
            changes: vec![
                change("a.md", ChangeKind::Changed, Origin::Own),
                change("b.md", ChangeKind::Added, Origin::Outside),
            ],
        };

        let notes = route(&windows, batch("notes"));
        let shown_nowhere = route(&windows, batch("home"));

        assert_eq!(notes.everyone, batch("notes"));
        assert_eq!(
            notes.showing,
            Some((
                "main".to_string(),
                PageChanges {
                    space: "notes".to_string(),
                    changes: vec![change("b.md", ChangeKind::Added, Origin::Outside)],
                }
            ))
        );
        assert_eq!(shown_nowhere.everyone, batch("home"));
        assert_eq!(shown_nowhere.showing, None);
    }

    #[test]
    fn there_is_one_watcher_per_existing_space_dropped_once_the_space_is_gone() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("work")).unwrap();
        let spaces = config.add_space("work", &root.path().join("work")).unwrap();
        let mut watchers = SpaceWatchers::default();
        let mut started = Vec::new();
        let mut start = |name: &str| {
            started.push(name.to_string());
            let timing = Arc::new(slate_core::watcher::ManualTiming::new());
            watch(&config, name, timing, |_| {})
        };

        let links = SpaceLinks::default();
        watchers.sync(&spaces, &mut start, &links);
        watchers.sync(&spaces, &mut start, &links);
        std::fs::remove_dir_all(root.path().join("work")).unwrap();
        watchers.sync(&config.load().unwrap(), &mut start, &links);

        assert_eq!(started, ["notes", "work"], "each Space is watched once");
        assert_eq!(watchers.watched(), ["notes"]);
        assert!(watchers.get("notes").is_some() && watchers.get("work").is_none());
    }

    #[test]
    fn grill_round_reads_a_rounds_text_and_nothing_else() {
        let round = grill_round(
            "---\ntype: grill-round\nstatus: awaiting-you\n---\n* [ ] **Q1 — A?**\n  * suggestion: yes\n  * rephrase: please\n",
        )
        .unwrap();

        assert_eq!(round.status, "awaiting-you");
        assert_eq!(round.questions.len(), 1);
        assert!(round.questions[0].rephrase);
        assert_eq!(grill_round("# Just a Page\n* [ ] **Q1 — A?**\n"), None);
    }

    #[test]
    fn the_grill_forms_commands_reopen_a_question_and_ask_for_a_rephrase() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::write(
            root.path().join("notes/plans/round-01.md"),
            "---\ntype: grill-round\nstatus: answered\ndone: 2026-12-24\n---\n* [x] **Q1 — A?**\n  * suggestion: yes\n  * answer: no\n",
        )
        .unwrap();
        let notes = notes(&config);

        let reopened = notes.reopen_grill("plans/round-01.md", "Q1").unwrap();
        let rephrased = notes.rephrase_grill("plans/round-01.md", "Q1").unwrap();

        assert_eq!(
            (reopened[0].state, reopened[0].answer.as_str()),
            (slate_core::grill::QuestionState::Open, "")
        );
        assert!(rephrased[0].rephrase);
        assert_eq!(
            notes.read_page("plans/round-01.md").unwrap(),
            "---\ntype: grill-round\nstatus: awaiting-you\n---\n* [ ] **Q1 — A?**\n  * suggestion: yes\n  * answer:\n  * rephrase: please\n"
        );
        assert!(notes.rephrase_grill("plans/round-01.md", "Q9").is_err());
    }

    #[test]
    fn the_boards_commands_move_tick_and_prioritise_cards_and_answer_grill_rounds() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::write(
            root.path().join("notes/b.md"),
            "# B\n* [ ] Ship [status: awaiting-you]\n",
        )
        .unwrap();
        std::fs::write(
            root.path().join("notes/plans/round-01.md"),
            "---\ntype: grill-round\n---\n# Round\n\n* [ ] **Q1 — A?**\n  * suggestion: yes\n* [ ] **Q2 — B?**\n  * suggestion: no\n",
        )
        .unwrap();
        let notes = notes(&config);
        let today: Date = "2026-12-24".parse().unwrap();
        let board = line_board(&notes, &BoardFilter::default(), today);
        let ship = board.awaiting.iter().find(|c| c.title == "Ship").unwrap();

        let moved = notes
            .set_card(
                &ship.id(),
                &CardEdit {
                    status: Some(CardStatus::Blocked),
                    priority: Some(1),
                    ..Default::default()
                },
                today,
            )
            .unwrap();
        let ticked = notes
            .set_card(
                &moved.id(),
                &CardEdit {
                    done: Some(true),
                    ..Default::default()
                },
                today,
            )
            .unwrap();
        let questions = notes
            .answer_grill("plans/round-01.md", "Q2", Some("maybe"), today)
            .unwrap();
        let added = notes.add_card("Call the bank").unwrap();

        assert!(ticked.done);
        assert_eq!(
            notes.read_page("b.md").unwrap(),
            "# B\n* [x] Ship [status: blocked] [priority: 1] [done: 2026-12-24]\n"
        );
        assert_eq!(
            questions
                .iter()
                .map(|q| (q.id.as_str(), q.answer.as_str()))
                .collect::<Vec<_>>(),
            [("Q1", ""), ("Q2", "maybe")]
        );
        assert_eq!(
            notes.grill_questions("plans/round-01.md").unwrap(),
            questions
        );
        assert!(notes.grill_questions("b.md").is_err());
        assert_eq!(added, "inbox/cards.md");
        assert_eq!(
            notes.read_page("inbox/cards.md").unwrap(),
            "* [ ] Call the bank [status: awaiting-you]\n"
        );
        let plans = notes.plans().unwrap();
        assert!(plans.is_empty());
        let today_all = today_fn(&config, today);
        assert_eq!(today_all[0].space, "notes");
        let titles: Vec<&str> = today_all[0]
            .awaiting
            .iter()
            .map(|c| c.title.as_str())
            .collect();
        assert_eq!(titles, ["Call the bank"]);
        // The grill round shows once, as its Page card.
        let pages: Vec<&str> = today_all[0].pages.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(pages, ["plans/round-01.md"]);
    }

    fn today_fn(config: &SpacesConfig, day: Date) -> Vec<SpaceToday> {
        today(config, day).unwrap()
    }

    #[test]
    fn the_todo_commands_add_push_and_make_a_plan_and_list_every_spaces_todos() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let notes = notes(&config);
        let today: Date = "2026-12-24".parse().unwrap();

        notes.add_todo("Book dentist").unwrap();
        notes.add_todo("Draft slate modes").unwrap();
        let lists = todos(&config, today).unwrap();
        let dentist = lists[0].today[0].id();
        let draft = lists[0].today[1].id();
        let pushed = notes.push_todo(&dentist, today).unwrap();
        let made = notes.make_plan(&draft, today).unwrap();
        notes.add_todo("Gone soon").unwrap();
        let gone = todos(&config, today).unwrap()[0].today[0].clone();
        assert_eq!(gone.title, "Gone soon");
        let gone = gone.id();
        notes.delete_todo(&gone).unwrap();

        assert_eq!(lists.len(), 1);
        assert_eq!(
            pushed.due.map(|d| d.to_string()).as_deref(),
            Some("2026-12-25")
        );
        assert_eq!(made, "inbox/Draft slate modes.md");
        assert_eq!(
            notes.read_page("todo.md").unwrap(),
            "* [ ] Book dentist [due: 2026-12-25]\n* [x] [[inbox/Draft slate modes]] [done: 2026-12-24]\n"
        );
        assert!(notes.read_page(&made).unwrap().contains("type: plan"));
        let board = line_board(
            &notes,
            &serde_json::from_value(serde_json::json!({ "view": "personal" })).unwrap(),
            today,
        );
        assert_eq!(board.todo.len(), 1);
    }

    #[test]
    fn the_board_command_shows_page_cards_and_set_page_and_add_page_card_write_frontmatter() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("notes/plans/v1/tickets")).unwrap();
        std::fs::write(
            root.path().join("notes/plans/v1/tickets/TICK-001.md"),
            "---\ntype: ticket\nstate: todo\n---\n# TICK-001\n\n* [ ] Step [status: awaiting-you]\n",
        )
        .unwrap();
        let notes = notes(&config);
        let today: Date = "2026-12-24".parse().unwrap();

        let board = notes.board(&BoardFilter::default(), today).unwrap();
        let paths: Vec<&str> = board.todo.iter().map(|c| c.path()).collect();
        assert_eq!(paths, ["plans/v1/tickets/TICK-001.md"]);
        assert!(
            board.awaiting.is_empty(),
            "line Cards aren't on the agent Board"
        );

        let moved = notes
            .set_page(
                "plans/v1/tickets/TICK-001.md",
                &serde_json::from_value(serde_json::json!({ "column": "in-progress" })).unwrap(),
                today,
            )
            .unwrap();
        assert_eq!(moved.title, "TICK-001");
        assert!(
            notes
                .read_page("plans/v1/tickets/TICK-001.md")
                .unwrap()
                .contains("state: doing\n")
        );
        let added = notes.add_page_card("Review it", today).unwrap();
        assert_eq!(added, "inbox/Review it.md");
        let board = notes.board(&BoardFilter::default(), today).unwrap();
        assert_eq!(board.awaiting[0].path(), "inbox/Review it.md");
    }

    #[test]
    fn approve_spec_sets_ready_and_refuses_another_page() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("notes/spec")).unwrap();
        std::fs::write(
            root.path().join("notes/spec/SPEC-001.md"),
            "---\ntype: spec\nstate: draft\n---\n# S\n",
        )
        .unwrap();
        let notes = notes(&config);

        let card = notes.approve_spec("spec/SPEC-001.md").unwrap();

        assert_eq!(card.state.as_deref(), Some("ready"));
        assert!(notes.approve_spec("inbox/missing.md").is_err());
    }

    #[test]
    fn the_plan_sidebars_commands_add_a_ticket_and_a_grill_round_and_cycle_a_state() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("notes/plans/v1")).unwrap();
        std::fs::write(root.path().join("notes/plans/v1/plan.md"), "# V1\n").unwrap();
        let notes = notes(&config);
        let today: Date = "2026-12-24".parse().unwrap();

        let ticket = notes.add_ticket("plans/v1", "Board keys", today).unwrap();
        let round = notes.add_grill_round("plans/v1", today).unwrap();
        let state = notes.cycle_state(&ticket).unwrap();
        let refused = notes.cycle_state(&round).unwrap_err();

        assert_eq!(ticket, "plans/v1/tickets/TICK-001-board-keys.md");
        assert_eq!(round, "plans/v1/grill/round-01.md");
        assert_eq!(state, "in-progress");
        assert!(refused.contains("no state to cycle"), "{refused}");
        let plans = notes.plans().unwrap();
        assert_eq!(plans[0].tickets[0].state.as_deref(), Some("in-progress"));
        assert_eq!(plans[0].rounds.len(), 1);
    }

    #[test]
    fn filing_an_unfiled_plan_moves_it_into_the_project_and_lists_the_project() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("notes/inbox")).unwrap();
        std::fs::write(
            root.path().join("notes/inbox/2026-12-24-csv.md"),
            "---\ntype: plan\n---\n# CSV\n",
        )
        .unwrap();
        let notes = notes(&config);
        let today: Date = "2026-12-24".parse().unwrap();

        assert_eq!(notes.unfiled().unwrap()[0].path, "inbox/2026-12-24-csv.md");
        let plan = notes
            .file_plan("inbox/2026-12-24-csv.md", "budget", today)
            .unwrap();

        assert_eq!(plan, "projects/budget/plans/2026-12-24-csv/plan.md");
        assert!(notes.unfiled().unwrap().is_empty());
        assert_eq!(notes.projects().unwrap()[0].name, "budget");
        assert_eq!(notes.projects().unwrap()[0].plans, 1);
    }

    #[test]
    fn a_board_filter_and_card_change_read_from_the_uis_json() {
        let filter: BoardFilter =
            serde_json::from_value(serde_json::json!({ "project": "slate", "done": "last-week" }))
                .unwrap();
        let change: CardEdit =
            serde_json::from_value(serde_json::json!({ "priority": 2, "status": "in-progress" }))
                .unwrap();

        assert_eq!(filter.project.as_deref(), Some("slate"));
        assert_eq!(filter.done, slate_core::board::DoneWindow::LastWeek);
        assert_eq!(change.priority, Some(2));
        assert_eq!(change.status, Some(CardStatus::InProgress));
    }

    #[test]
    fn the_boards_writes_are_the_apps_own_and_not_sent_back_as_outside_changes() {
        use slate_core::watcher::ManualTiming;
        use std::time::{Duration, Instant};

        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::write(
            root.path().join("notes/b.md"),
            "* [ ] Ship [status: awaiting-you]\n",
        )
        .unwrap();
        std::fs::create_dir(root.path().join("notes/inbox")).unwrap();
        let timing = Arc::new(ManualTiming::new());
        let (tx, rx) = std::sync::mpsc::channel();
        let watcher = watch(&config, "notes", timing.clone(), move |c| {
            let _ = tx.send(c);
        })
        .unwrap();
        let today: Date = "2026-12-24".parse().unwrap();
        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        let ship = line_board(&notes, &BoardFilter::default(), today).awaiting[0].id();

        notes
            .set_card(
                &ship,
                &CardEdit {
                    status: Some(CardStatus::InProgress),
                    ..Default::default()
                },
                today,
            )
            .unwrap();
        notes.add_card("Another").unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        while watcher.pending() != ["b.md", "inbox/cards.md"] {
            assert!(Instant::now() < until, "pending: {:?}", watcher.pending());
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(150));
        timing.advance(slate_core::watcher::DEBOUNCE);

        let batch = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(
            batch.changes.iter().all(|c| c.origin == Origin::Own),
            "{batch:?}"
        );
        let mut windows = Windows::default();
        windows.open("main", "notes", None);
        assert_eq!(route(&windows, batch).showing, None);
    }

    #[test]
    fn a_link_routes_to_the_window_showing_its_space_or_a_new_one() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let mut showing_notes = Windows::default();
        showing_notes.open("main", "work", None);
        showing_notes.open("space-2", "notes", None);
        let mut showing_work = Windows::default();
        showing_work.open("main", "work", None);

        for link in ["slate://notes/page/k3f9x2qa", "slate://page/k3f9x2qa"] {
            assert_eq!(
                route_link(&config, &showing_notes, link).unwrap(),
                LinkTarget {
                    space: "notes".to_string(),
                    path: "plans/a.md".to_string(),
                    window: Some("space-2".to_string()),
                },
                "{link}"
            );
        }
        assert_eq!(
            route_link(&config, &showing_work, "slate://notes/open/b").unwrap(),
            LinkTarget {
                space: "notes".to_string(),
                path: "b.md".to_string(),
                window: None,
            }
        );
    }

    #[test]
    fn a_link_to_a_space_that_isnt_configured_or_a_missing_page_says_so() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let windows = Windows::default();
        let route = |link: &str| route_link(&config, &windows, link).unwrap_err();

        assert_eq!(
            route("slate://elsewhere/page/k3f9x2qa"),
            "`slate://elsewhere/page/k3f9x2qa` is a link to Space `elsewhere`, which isn't \
             one of your Spaces (notes); add it in Settings to open it"
        );
        assert_eq!(
            route("slate://notes/open/nope"),
            "no Page `nope.md` in Space `notes`"
        );
        assert!(
            route("slate://notes/nope").contains("slate://<space>/page/<uid>"),
            "{}",
            route("slate://notes/nope")
        );
    }

    #[test]
    fn a_link_with_an_encoded_path_out_of_its_space_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::write(root.path().join("secret.md"), "secret\n").unwrap();
        let windows = Windows::default();

        for (link, err) in [
            (
                "slate://notes/open/..%2Fsecret",
                "`../secret.md` isn't a Page path: paths can't contain `..`",
            ),
            (
                "slate://notes/open/%2E%2E/secret",
                "`../secret.md` isn't a Page path: paths can't contain `..`",
            ),
            (
                "slate://notes/open/plans/..%2F..%2Fsecret",
                "`plans/../../secret.md` isn't a Page path: paths can't contain `..`",
            ),
            (
                "slate://notes/open/%2Fetc%2Fhosts",
                "`/etc/hosts.md` isn't a Page path: Space-relative paths don't start with `/`",
            ),
        ] {
            assert_eq!(
                route_link(&config, &windows, link).unwrap_err(),
                err,
                "{link}"
            );
        }
    }

    #[test]
    fn a_second_launch_with_links_hands_every_link_over_on_macos() {
        let argv = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();

        // macOS: the deep-link plugin forwards nothing from argv, so the
        // single-instance callback opens the links itself.
        assert_eq!(
            handoff(&argv(&["slate", "slate://notes/open/b"]), false),
            Handoff::Open(argv(&["slate://notes/open/b"]))
        );
        assert_eq!(
            handoff(
                &argv(&[
                    "/Applications/slate.app/Contents/MacOS/slate",
                    "slate://page/k3f9x2qa",
                    "slate://notes/open/b"
                ]),
                false
            ),
            Handoff::Open(argv(&["slate://page/k3f9x2qa", "slate://notes/open/b"]))
        );
        assert_eq!(handoff(&argv(&["slate"]), false), Handoff::Focus);
        // The binary's own path is never taken for a link.
        assert_eq!(handoff(&argv(&["slate://x"]), false), Handoff::Focus);
    }

    #[test]
    fn where_the_deep_link_plugin_forwards_a_lone_link_it_isnt_opened_twice() {
        let argv = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();

        assert_eq!(
            handoff(&argv(&["slate", "slate://notes/open/b"]), true),
            Handoff::Forwarded
        );
        // It forwards only a single argument, so more than one are ours.
        assert_eq!(
            handoff(
                &argv(&["slate", "slate://notes/open/b", "slate://page/k3f9x2qa"]),
                true
            ),
            Handoff::Open(argv(&["slate://notes/open/b", "slate://page/k3f9x2qa"]))
        );
        assert_eq!(handoff(&argv(&["slate"]), true), Handoff::Focus);
    }

    #[test]
    fn only_web_and_mail_links_open_in_the_default_browser() {
        for url in [
            "https://example.com/a?b=c",
            "http://localhost:3000",
            "mailto:me@example.com",
        ] {
            assert_eq!(external_url(url), Ok(url), "{url}");
        }
        for url in [
            "slate://notes/page/k3f9x2qa",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "/Applications/Calculator.app",
            "HTTPS://example.com",
        ] {
            assert!(external_url(url).is_err(), "{url}");
        }
    }

    #[test]
    fn copy_link_gives_a_page_a_uid_once_and_returns_its_stable_link() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        let first = notes(&config).copy_link("b.md").unwrap();
        let again = notes(&config).copy_link("b.md").unwrap();
        let kept = notes(&config).copy_link("plans/a.md").unwrap();

        let uid = first.strip_prefix("slate://notes/page/").unwrap();
        assert_eq!(uid.len(), 8, "{first}");
        assert_eq!(again, first);
        assert_eq!(
            std::fs::read_to_string(root.path().join("notes/b.md")).unwrap(),
            format!("---\nuid: {uid}\n---\n# B\n")
        );
        assert_eq!(kept, "slate://notes/page/k3f9x2qa");
    }

    #[test]
    fn a_pasted_image_is_saved_beside_its_page_and_read_back_as_a_data_url() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        // "iVBORw0K" is base64 for the PNG signature's first bytes.
        let first = notes(&config)
            .save_image("plans/a.md", "png", "iVBORw0K")
            .unwrap();
        let second = notes(&config)
            .save_image("plans/a.md", "png", "iVBORw0K")
            .unwrap();
        let shown = notes(&config).page_image("plans/a.md", &first).unwrap();
        let bad = notes(&config)
            .save_image("plans/a.md", "png", "not base64!")
            .unwrap_err();
        let outside = notes(&config)
            .page_image("plans/a.md", "../../x.png")
            .unwrap_err();

        assert_eq!(first, "assets/a-1.png");
        assert_eq!(second, "assets/a-2.png");
        assert_eq!(
            std::fs::read(root.path().join("notes/plans/assets/a-1.png")).unwrap(),
            b"\x89PNG\r\n"
        );
        assert_eq!(shown, "data:image/png;base64,iVBORw0K");
        assert!(bad.starts_with("the pasted image isn't readable"), "{bad}");
        assert!(
            outside.contains("isn't an image file inside Space"),
            "{outside}"
        );
    }

    #[test]
    fn copy_for_claude_gives_the_pages_sw_command_with_its_absolute_path() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("notes/plans/tickets")).unwrap();
        std::fs::write(
            root.path().join("notes/plans/tickets/TICK-001.md"),
            "---\ntype: ticket\n---\n# T\n",
        )
        .unwrap();

        assert_eq!(
            notes(&config)
                .for_claude("plans/tickets/TICK-001.md")
                .unwrap(),
            format!(
                "/sw:build \"{}\"",
                root.path()
                    .join("notes/plans/tickets/TICK-001.md")
                    .display()
            )
        );
        assert!(
            notes(&config)
                .for_claude("b.md")
                .unwrap_err()
                .starts_with("Copy for Claude has no `/sw:` command for `b.md`")
        );
    }

    // Agent runs: what a run needs, prepared on a temp Space (the process
    // runner's own tests are in `crate::agent`).

    /// An `AgentEnv` whose PATH holds only `claude` (a stub, never run).
    fn agent_env(root: &std::path::Path) -> AgentEnv {
        use std::os::unix::fs::PermissionsExt;
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let claude = bin.join("claude");
        std::fs::write(&claude, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
        AgentEnv {
            home: root.join("home"),
            path: bin.display().to_string(),
            extra: Vec::new(),
        }
    }

    #[test]
    fn a_plans_first_run_stores_its_session_and_the_next_resumes_it() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let env = agent_env(root.path());
        let space = root.path().join("notes");
        std::fs::create_dir_all(space.join("plans/v1")).unwrap();
        std::fs::write(
            space.join("plans/v1/plan.md"),
            "---\ntype: plan\nstate: draft\n---\n# V1\n",
        )
        .unwrap();

        let first = notes(&config)
            .prepare_run("plans/v1/plan.md", None, None, RunFor::NextStep, &env)
            .unwrap();
        let text = std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap();
        let id = text
            .lines()
            .find_map(|l| l.strip_prefix("agent_session: claude:"))
            .expect("the session is on the plan")
            .to_string();
        let second = notes(&config)
            .prepare_run("plans/v1/plan.md", None, None, RunFor::NextStep, &env)
            .unwrap();

        assert_eq!(first.session, Some(SessionUse::New(id.clone())));
        assert_eq!(second.session, Some(SessionUse::Resume(id)));
        assert_eq!(first.agent, AgentKind::Claude);
        assert_eq!(first.mode, RunMode::Headless);
        assert_eq!(first.plan.as_deref(), Some("plans/v1/plan.md"));
        assert_eq!(first.cwd, space);
        assert_eq!(
            first.prompt,
            format!("/sw:grill \"{}\"", space.join("plans/v1/plan.md").display())
        );
        assert_eq!(
            first.settings.claude.headless,
            format!("{} -p <prompt>", root.path().join("bin/claude").display()),
            "the CLI found is what runs"
        );
    }

    #[test]
    fn a_ticket_runs_in_a_terminal_and_send_answers_grills_the_plan() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let env = agent_env(root.path());
        let space = root.path().join("notes");
        std::fs::create_dir_all(space.join("plans/v1/tickets")).unwrap();
        std::fs::create_dir_all(space.join("plans/v1/grill")).unwrap();
        std::fs::write(
            space.join("plans/v1/plan.md"),
            "---\ntype: plan\nstate: ready\n---\n# V1\n",
        )
        .unwrap();
        std::fs::write(
            space.join("plans/v1/tickets/TICK-001.md"),
            "---\ntype: ticket\n---\n# T\n",
        )
        .unwrap();
        std::fs::write(
            space.join("plans/v1/grill/round-01.md"),
            "---\ntype: grill-round\n---\n",
        )
        .unwrap();

        let ticket = notes(&config)
            .prepare_run(
                "plans/v1/tickets/TICK-001.md",
                None,
                None,
                RunFor::NextStep,
                &env,
            )
            .unwrap();
        let answers = notes(&config)
            .prepare_run(
                "plans/v1/grill/round-01.md",
                None,
                Some(RunMode::Headless),
                RunFor::SendAnswers,
                &env,
            )
            .unwrap();

        assert_eq!(ticket.mode, RunMode::Terminal);
        assert!(ticket.prompt.starts_with("/sw:build "));
        assert_eq!(
            answers.prompt,
            format!("/sw:grill \"{}\"", space.join("plans/v1/plan.md").display())
        );
        assert!(
            matches!(answers.session, Some(SessionUse::Resume(_))),
            "the plan's one session"
        );
    }

    fn put_plan(root: &std::path::Path) -> std::path::PathBuf {
        let space = root.join("notes");
        std::fs::create_dir_all(space.join("plans/v1/tickets")).unwrap();
        std::fs::write(
            space.join("plans/v1/plan.md"),
            "---\ntype: plan\nstate: draft\n---\n# Plan v1\n",
        )
        .unwrap();
        std::fs::write(
            space.join("plans/v1/tickets/TICK-021.md"),
            "---\ntype: ticket\nid: TICK-021\nstate: todo\n---\n# T\n",
        )
        .unwrap();
        space
    }

    #[test]
    fn a_run_names_its_plans_log_and_opens_in_wezterm_when_installed() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let env = agent_env(root.path());
        let space = put_plan(root.path());

        let first = notes(&config)
            .prepare_run("plans/v1/plan.md", None, None, RunFor::NextStep, &env)
            .unwrap();
        let wezterm = root.path().join("bin/wezterm");
        std::fs::write(&wezterm, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&wezterm, std::fs::Permissions::from_mode(0o755)).unwrap();
        let second = notes(&config)
            .prepare_run(
                "plans/v1/tickets/TICK-021.md",
                None,
                None,
                RunFor::NextStep,
                &env,
            )
            .unwrap();

        let text = std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap();
        let uid = text
            .lines()
            .find_map(|l| l.strip_prefix("uid: "))
            .expect("the plan has a uid for its log");
        assert_eq!(first.plan_uid.as_deref(), Some(uid));
        assert_eq!(
            second.plan_uid.as_deref(),
            Some(uid),
            "the same plan, the same log"
        );
        assert_eq!(first.terminal, slate_core::agents::Terminal::Terminal);
        assert_eq!(second.terminal, slate_core::agents::Terminal::WezTerm);
        assert_eq!(second.wezterm, Some(wezterm));
    }

    #[test]
    fn the_run_label_comes_from_the_core() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        put_plan(root.path());

        let plan = notes(&config).next_step("plans/v1/plan.md", None).unwrap();
        let ticket = notes(&config)
            .next_step("plans/v1/tickets/TICK-021.md", Some(AgentKind::OpenCode))
            .unwrap();

        assert_eq!(plan.label, "Grill with Claude");
        assert_eq!(ticket.label, "Build TICK-021");
        assert!(notes(&config).next_step("b.md", None).is_err());
    }

    fn logged(config: &SpacesConfig, uid: &str, id: u64, session: &str) {
        slate_core::runs::RunLog::new(config.runs_dir())
            .append(&crate::agent::RunRecord {
                id,
                space: "notes".into(),
                page: "plans/v1/plan.md".into(),
                plan: Some("plans/v1/plan.md".into()),
                plan_uid: Some(uid.into()),
                agent: AgentKind::Claude,
                mode: RunMode::Headless,
                command: "claude -p".into(),
                prompt: "/sw:grill".into(),
                session: Some(session.into()),
                started: 100 * id as i64,
                ended: Some(100 * id as i64 + 30),
                exit_code: Some(0),
                pages: vec!["plans/v1/plan.md".into()],
                running: false,
            })
            .unwrap();
    }

    #[test]
    fn a_plans_sessions_come_from_its_log_and_can_be_made_current_or_forgotten() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let env = agent_env(root.path());
        let space = put_plan(root.path());
        std::fs::write(
            space.join("plans/v1/plan.md"),
            "---\ntype: plan\nstate: draft\nuid: plan0001\nagent_session: claude:s2\n---\n# Plan v1\n",
        )
        .unwrap();
        logged(&config, "plan0001", 1, "s1");
        logged(&config, "plan0001", 2, "s1");
        logged(&config, "plan0001", 3, "s2");
        // s1's transcript, in a fixture home.
        let projects = slate_core::transcript::claude_project_dir(&env.home, &space);
        std::fs::create_dir_all(&projects).unwrap();
        std::fs::write(
            projects.join("s1.jsonl"),
            "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"hi\"}}\n",
        )
        .unwrap();

        let view = notes(&config)
            .plan_sessions("plans/v1/tickets/TICK-021.md", &["s2".to_string()], &env)
            .unwrap();

        assert_eq!(
            (view.plan.as_str(), view.title.as_str()),
            ("plans/v1/plan.md", "Plan v1")
        );
        let rows: Vec<(&str, usize, bool, bool, bool)> = view
            .sessions
            .iter()
            .map(|s| {
                (
                    s.summary.id.as_str(),
                    s.summary.run_count,
                    s.summary.current,
                    s.summary.live,
                    s.transcript,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [("s2", 1, true, true, false), ("s1", 2, false, false, true)]
        );
        let turns = notes(&config)
            .session_transcript(
                "plans/v1/plan.md",
                &AgentSession {
                    agent: AgentKind::Claude,
                    id: "s1".into(),
                },
                &env,
            )
            .unwrap();
        assert_eq!(turns[0].text, "hi");

        notes(&config)
            .make_session_current(
                "plans/v1/plan.md",
                &AgentSession {
                    agent: AgentKind::Claude,
                    id: "s1".into(),
                },
            )
            .unwrap();
        let text = std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap();
        assert!(text.contains("agent_session: claude:s1\n"), "{text}");

        notes(&config)
            .forget_session("plans/v1/plan.md", "s1")
            .unwrap();
        let text = std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap();
        assert!(
            !text.contains("agent_session"),
            "the current one goes: {text}"
        );
        let view = notes(&config)
            .plan_sessions("plans/v1/plan.md", &[], &env)
            .unwrap();
        let ids: Vec<&str> = view
            .sessions
            .iter()
            .map(|s| s.summary.id.as_str())
            .collect();
        assert_eq!(ids, ["s2"]);
    }

    #[test]
    fn the_agents_tab_lists_live_sessions_with_their_plans() {
        let presence = vec![
            slate_core::presence::SessionPresence {
                id: "s1".into(),
                client: "claude-code".into(),
                last_seen: 500,
                pages: vec![
                    slate_core::presence::Touched {
                        space: "notes".into(),
                        path: "plans/v1/grill/round-01.md".into(),
                        at: 500,
                    },
                    slate_core::presence::Touched {
                        space: "work".into(),
                        path: "x.md".into(),
                        at: 400,
                    },
                ],
            },
            slate_core::presence::SessionPresence {
                id: "elsewhere".into(),
                client: "opencode".into(),
                last_seen: 600,
                pages: vec![slate_core::presence::Touched {
                    space: "work".into(),
                    path: "y.md".into(),
                    at: 600,
                }],
            },
        ];
        let live = vec![
            crate::agent::LiveProcess {
                space: "notes".into(),
                plan: "plans/v2/plan.md".into(),
                session: "s2".into(),
                agent: AgentKind::OpenCode,
                last_active: 700,
            },
            crate::agent::LiveProcess {
                space: "notes".into(),
                plan: "plans/v1/plan.md".into(),
                session: "s1".into(),
                agent: AgentKind::Claude,
                last_active: 450,
            },
        ];

        let rows = live_sessions("notes", &live, &presence, |page| {
            let folder = page
                .split("/grill/")
                .next()
                .unwrap()
                .trim_end_matches("/plan.md");
            Some((format!("{folder}/plan.md"), format!("Plan {folder}")))
        });

        let got: Vec<(&str, &str, Option<&str>, i64)> = rows
            .iter()
            .map(|r| {
                (
                    r.id.as_str(),
                    r.agent.as_str(),
                    r.plan.as_deref(),
                    r.last_seen,
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                ("s2", "OpenCode", Some("plans/v2/plan.md"), 700),
                ("s1", "Claude", Some("plans/v1/plan.md"), 500)
            ]
        );
        assert_eq!(
            rows[1].pages,
            ["plans/v1/grill/round-01.md"],
            "only this Space's"
        );
    }

    #[test]
    fn a_missing_cli_or_a_page_with_no_step_is_refused() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let env = agent_env(root.path());

        let opencode = notes(&config).prepare_run(
            "b.md",
            Some(AgentKind::OpenCode),
            None,
            RunFor::NextStep,
            &env,
        );
        let no_step = notes(&config).prepare_run("b.md", None, None, RunFor::NextStep, &env);

        assert!(
            opencode
                .unwrap_err()
                .starts_with("OpenCode isn't installed")
        );
        assert!(
            no_step
                .unwrap_err()
                .starts_with("Copy for Claude has no `/sw:` command")
        );
    }

    #[test]
    fn new_session_drops_the_plans_session() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let space = root.path().join("notes");
        std::fs::create_dir_all(space.join("plans/v1")).unwrap();
        let plan = "---\ntype: plan\n---\n# V1\n";
        std::fs::write(
            space.join("plans/v1/plan.md"),
            "---\ntype: plan\nagent_session: claude:u1\n---\n# V1\n",
        )
        .unwrap();

        let dropped = notes(&config)
            .drop_agent_session("plans/v1/plan.md")
            .unwrap();

        assert_eq!(dropped.as_deref(), Some("plans/v1/plan.md"));
        assert_eq!(
            std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap(),
            plan
        );
        assert_eq!(notes(&config).drop_agent_session("b.md").unwrap(), None);
    }

    #[test]
    fn settings_show_the_exact_commands_before_the_first_run() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let env = agent_env(root.path());

        let view = agents_view(&config, &env).unwrap();

        let claude = &view.agents[0];
        assert_eq!(claude.name, "claude");
        assert_eq!(
            claude.path.as_deref(),
            Some(root.path().join("bin/claude").to_str().unwrap())
        );
        assert!(
            claude.headless.starts_with(
                "cd '<project repo>' && claude -p --input-format stream-json --output-format stream-json --verbose --session-id '<session id>' --allowedTools mcp__slate,Read,Grep,Glob --permission-prompts none"
            ),
            "{}",
            claude.headless
        );
        assert!(claude.headless.contains("stdin: {"), "{}", claude.headless);
        assert_eq!(view.agents[1].path, None);
        assert_eq!(
            view.agents[1].headless,
            "cd '<project repo>' && opencode run --session '<session id>' --format json '<prompt>'"
        );
    }
    #[test]
    fn quick_capture_saves_into_the_default_space_and_says_where() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let day: Date = "2026-12-24".parse().unwrap();
        let note = Capture::Note("Plan a CSV import".to_string());
        let todo = Capture::Todo("Book dentist".to_string());
        let target = |space: &str, path: &str| CaptureTarget {
            space: space.to_string(),
            path: path.to_string(),
        };

        assert_eq!(
            capture_target(&config, &note).unwrap(),
            target("notes", "inbox/plan-a-csv-import.md")
        );
        let watchers = SpaceWatchers::default();
        assert_eq!(
            capture(&config, &watchers, &note, day).unwrap(),
            target("notes", "inbox/plan-a-csv-import.md")
        );
        // Never over it: the next one takes the next name.
        assert_eq!(
            capture(&config, &watchers, &note, day).unwrap(),
            target("notes", "inbox/plan-a-csv-import-2.md")
        );
        assert_eq!(
            capture(&config, &watchers, &todo, day).unwrap(),
            target("notes", "todo.md")
        );
        assert_eq!(
            std::fs::read_to_string(root.path().join("notes/todo.md")).unwrap(),
            "* [ ] Book dentist\n"
        );
        assert!(capture(&config, &watchers, &Capture::Todo(" ".to_string()), day).is_err());
    }

    #[test]
    fn quick_capture_opens_in_the_focused_window_else_the_default_spaces_else_the_first() {
        let mut windows = Windows::default();
        assert_eq!(capture_window(&windows, None, "notes"), None);
        windows.open("main", "work", None);
        windows.open("space-1", "notes", None);

        assert_eq!(
            capture_window(&windows, Some("main"), "notes").as_deref(),
            Some("main")
        );
        assert_eq!(
            capture_window(&windows, None, "notes").as_deref(),
            Some("space-1")
        );
        assert_eq!(
            capture_window(&windows, Some("gone"), "home").as_deref(),
            Some("main")
        );
    }

    #[test]
    fn a_run_is_told_to_the_notifier_once_it_has_ended() {
        let mut run = crate::agent::RunRecord {
            id: 7,
            space: "notes".to_string(),
            page: "plans/v1/plan.md".to_string(),
            plan: None,
            plan_uid: None,
            agent: AgentKind::Claude,
            mode: RunMode::Headless,
            command: String::new(),
            prompt: String::new(),
            session: None,
            started: 1,
            ended: None,
            exit_code: None,
            pages: Vec::new(),
            running: true,
        };
        assert!(finished_run(&run).is_none());
        run.running = false;
        assert!(finished_run(&run).is_none(), "not started yet");
        run.ended = Some(2);
        run.exit_code = Some(0);
        let finished = finished_run(&run).unwrap();
        assert_eq!(
            (
                finished.id,
                finished.space.as_str(),
                finished.page.as_str(),
                finished.agent.as_str(),
                finished.exit_code
            ),
            (7, "notes", "plans/v1/plan.md", "Claude Code", Some(0))
        );
    }

    #[test]
    fn a_notification_click_opens_its_page_by_its_path_link() {
        let note = Notification {
            space: "notes".to_string(),
            path: "plans/v1/plan.md".to_string(),
            line: None,
            title: String::new(),
            body: String::new(),
        };
        let link = notification_link(&note);
        assert_eq!(link, "slate://notes/open/plans/v1/plan");
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("notes/plans/v1")).unwrap();
        std::fs::write(root.path().join("notes/plans/v1/plan.md"), "# V1\n").unwrap();
        let target = route_link(&config, &Windows::default(), &link).unwrap();
        assert_eq!(target.path, "plans/v1/plan.md");
    }
}
