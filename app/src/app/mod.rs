//! The desktop app: Tauri v2 windows, one Space each. Each command is a
//! thin call into slate-core on the calling window's Space; the UI
//! (`app/ui`) calls them by name through `invoke`. Each configured Space has
//! one watcher (`SpaceWatchers`), told of slate's own writes; its batches go
//! to every window as `space-changes` and, the outside ones only, to the
//! window showing that Space as `page-changes` (see `route`). The windows, their Spaces
//! and open Pages are saved as the session whenever they change, and
//! restored on start (see `slate_core::session`).

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use serde::Serialize;
use slate_core::agents::{AgentKind, AgentSession, AgentsSettings, RunMode, SessionUse};
use slate_core::board::{BoardFilter, DoneWindow, PageBoard, Plan, RecentPage, SpaceToday};
use slate_core::capture::Capture;
use slate_core::cards::{Card, CardEdit, OpenCounts};
use slate_core::clock::Clock;
use slate_core::code_diff::CodeDiff;
use slate_core::code_review::{
    Asked, CodeEntry, CodeReview, Held, ReviewCommits, ReviewEdit, ReviewPage, Seen,
};
use slate_core::filing::{Project, Unfiled};
use slate_core::git::GitState;
use slate_core::grill::Question;
use slate_core::history::{AutoCommit, By, Commit, CommitDiff, LineBlame, LogEntry};
use slate_core::insights::{DEFAULT_STALE_DAYS, Insights, InsightsQuery, WeeklyReview};
use slate_core::links::{Link, RandomUids};
use slate_core::mentions::{Mention, UnlinkedMentions};
use slate_core::notify::{FinishedRun, Notification, Notifier};
use slate_core::page_cards::{PageCard, PageEdit};
use slate_core::pages::{Author, PageError};
use slate_core::pipeline::{Pipeline, StackTicket};
use slate_core::repo_status::RepoStatus;
use slate_core::review::{Review, ReviewDiff, ReviewEntry, Uncommitted};
use slate_core::search::{SearchIndex, SearchResults};
use slate_core::session::{AppMode, Density, Session, SessionWindow};
use slate_core::settings::Settings;
use slate_core::spaces::{McpAccess, Space, Spaces, SpacesConfig};
use slate_core::sync::Locked;
use slate_core::templates::{NewPage, TemplateSource};
use slate_core::todos::TodoList;
use slate_core::watcher::{Change, Origin, Timing, Watcher};
use slate_core::wiki::{Backlink, LinksGraph};

mod agents;
mod board;
mod capture;
mod claims;
mod cleanup;
mod code_review;
mod commands;
mod history;
mod links;
mod lsp;
mod own_server;
mod review_run;
mod settings;
mod setup;
mod spaces;
mod sweep;
mod sync;
mod ticket_runs;
mod tour;
mod updates;
mod watch;
mod window_space;
mod windows;
mod writes;

pub use agents::*;
pub use board::*;
pub use capture::*;
pub use claims::*;
pub use history::*;
pub use links::*;
pub use lsp::*;
pub use own_server::*;
pub use review_run::*;
pub use settings::*;
pub use setup::*;
pub use spaces::*;
pub use sync::*;
pub use ticket_runs::*;
pub use tour::*;
pub use updates::app_install;
pub use watch::*;
pub use window_space::*;
pub use windows::*;
pub use writes::*;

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

/// Sent to a window setting up a server, or getting a Space from one: the
/// step under way, as text (`SERVER_STEP_EVENT` in `ui/src/lib/api.ts`).
const SERVER_STEP_EVENT: &str = "server-step";

/// Sent to every window when another model starts writing a code review's
/// tour, and when it ends (`CODE_TOUR_EVENT` in `ui/src/lib/api.ts`).
const CODE_TOUR_EVENT: &str = "code-tour";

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
    /// Set once a window has taken the start-up notices about the sw
    /// plugin, so they are shown once, not per window.
    sw_notices_taken: AtomicBool,
    /// The agent runs (see `crate::agent`), shared by every window.
    agents: crate::agent::AgentRuns,
    agent_env: AgentEnv,
    /// What Awaiting you held last, and which runs were told about.
    notifier: Mutex<Notifier>,
    /// Each shown notification's id → the link its click opens.
    notified: Mutex<HashMap<i32, String>>,
    /// The system-wide quick-capture shortcut registered now.
    capture_shortcut: Mutex<Option<String>>,
    /// slate was started by `slate capture`: the first window to load opens it.
    capture_asked: AtomicBool,
    /// Pages waiting for their quiet period before slate commits them
    /// (see `slate_core::history::AutoCommit`), fed by the watchers.
    history: Mutex<AutoCommit>,
    /// The Spaces whose reviewed Pages are to be listed in them (see
    /// `share_reviews`): one just reviewed in, and all now and then.
    reviewed: Mutex<BTreeSet<String>>,
    /// Syncs with the Spaces' remotes (see `Syncs`).
    syncs: Syncs,
    /// Tickets' repo status, kept a short while (see `crate::repo`).
    repo_status: crate::repo::RepoStatusCache,
    /// Held while a run starts (it makes worktrees and asks the agent's CLI
    /// first), instead of the windows' and watchers' locks: one start at a
    /// time, and the windows go on working. Taken before those two.
    starting: Mutex<()>,
    /// Writes asked for by the windows take turns (see `writes`).
    writing: Turns,
    /// Plans' parallel runs under way (see `TicketRuns`).
    ticket_runs: TicketRuns,
    /// Set while merged worktrees are being swept (see `sweep`).
    sweeping: AtomicBool,
    /// A sweep asked for: the running one goes round again.
    sweep_again: AtomicBool,
    /// The language servers of the open code reviews, by window.
    servers: Arc<slate_core::lsp::Servers>,
    /// The tours another model is writing (see `Tours`).
    tours: Tours,
    /// A newer slate, if one was found (see `updates`).
    updates: updates::Updates,
}

impl State {
    /// The installed font families, read from the OS once.
    fn fonts(&self) -> &[String] {
        self.fonts.get_or_init(installed_fonts)
    }

    /// The Space shown in window `label`.
    fn space_of(&self, label: &str) -> CommandResult<String> {
        self.windows
            .locked()
            .space_of(label)
            .map(str::to_string)
            .ok_or_else(|| format!("window `{label}` has no Space"))
    }

    /// Ends every program slate started and waits for, as it quits: agents,
    /// language servers and tours' writers.
    fn stop_programs(&self) {
        self.agents.stop_all();
        self.servers.stop_all();
        self.tours.stop_all();
    }

    /// Saves the windows as the session, holding the windows' lock from
    /// the snapshot to the write so an older snapshot can't land last.
    fn save_session(&self) {
        let windows = self.windows.locked();
        if let Err(e) = self.config.save_session(&windows.session()) {
            eprintln!("slate: {e}");
        }
    }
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

#[cfg(test)]
mod tests;
