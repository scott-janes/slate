//! Watching a Space for changed Pages.
//!
//! File events (from the `notify` crate) are debounced per Space: once no
//! event has come for the debounce time, each Page that changed is reported
//! once, in one batch. A Page whose text is what slate last wrote there
//! ([`Watcher::wrote`]) is marked [`Origin::Own`]; any other change (Claude
//! through `slate mcp`, git, another editor) is [`Origin::Outside`]. A file
//! that was touched but whose text didn't change is no change. Hidden files
//! and folders (`.git`, `.obsidian`, slate's own `.x.md.partial`) and files
//! that aren't `.md` are ignored.
//!
//! The debounce runs on a [`Timing`], so tests drive it with
//! [`ManualTiming`] (see AGENTS.md: watcher timing is one of the fakes).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use crate::sync::Locked;
use std::time::{Duration, Instant};

use notify::Watcher as _;
use serde::Serialize;

use crate::pages::Written;
use crate::spaces::Space;

/// The debounce the app uses.
pub const DEBOUNCE: Duration = Duration::from_millis(150);

/// How many of slate's recent writes to a Page are remembered as its own:
/// a quick run of saves can land before the watcher looks.
const OWN_WRITES_KEPT: usize = 8;

/// One Page that changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    /// The Space-relative path, e.g. `plans/TICK-002.md`.
    pub path: String,
    pub kind: ChangeKind,
    pub origin: Origin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeKind {
    /// A new Page (made, or renamed to here).
    Added,
    /// An existing Page's text changed.
    Changed,
    /// The Page is gone (deleted, or renamed away).
    Removed,
}

/// Who made a change, as far as the watcher can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// The Page holds text this slate process wrote.
    Own,
    /// Anything else: `slate mcp`, git, another editor.
    Outside,
}

/// Where the debounce gets the time from, and how it waits between looks.
pub trait Timing: Send + Sync {
    /// Time since some fixed start.
    fn now(&self) -> Duration;
    /// Waits before the watcher looks again; at most about `upto`.
    fn pause(&self, upto: Duration);
}

/// The real clock.
#[derive(Debug)]
pub struct RealTiming(Instant);

impl Default for RealTiming {
    fn default() -> Self {
        Self(Instant::now())
    }
}

impl Timing for RealTiming {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }

    fn pause(&self, upto: Duration) {
        std::thread::sleep(upto);
    }
}

/// A clock that only moves when [`advance`](Self::advance)d, for tests.
#[derive(Debug, Default)]
pub struct ManualTiming {
    now: Mutex<Duration>,
    moved: Condvar,
}

impl ManualTiming {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn advance(&self, by: Duration) {
        *self.now.locked() += by;
        self.moved.notify_all();
    }
}

impl Timing for ManualTiming {
    fn now(&self) -> Duration {
        *self.now.locked()
    }

    fn pause(&self, _upto: Duration) {
        // Wake when the clock moves, or soon anyway to see a stop.
        let now = self.now.locked();
        let _ = self
            .moved
            .wait_timeout(now, Duration::from_millis(10))
            .unwrap_or_else(PoisonError::into_inner);
    }
}

#[derive(Debug, thiserror::Error)]
pub enum WatchError {
    #[error("can't watch Space `{space}` ({}): {source}", path.display())]
    Watch {
        space: String,
        path: PathBuf,
        source: notify::Error,
    },
    #[error(transparent)]
    Pages(#[from] crate::pages::PageError),
}

/// Watches one Space until dropped.
pub struct Watcher {
    shared: Arc<Shared>,
    _events: notify::RecommendedWatcher,
}

impl std::fmt::Debug for Watcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Watcher")
            .field("root", &self.shared.root)
            .finish_non_exhaustive()
    }
}

struct Shared {
    space: Space,
    root: PathBuf,
    state: Mutex<State>,
    stop: AtomicBool,
}

#[derive(Default)]
struct State {
    /// Space-relative paths with events since the last batch, and the time
    /// of the latest event.
    pending: BTreeSet<String>,
    last_event: Duration,
    /// An event on a folder (or a path that's gone and might have been
    /// one): compare every Page at the next batch.
    rescan: bool,
    /// The text hash of every Page as last seen.
    known: HashMap<String, u64>,
    /// Text hashes slate itself recently wrote, per Page.
    own: HashMap<String, VecDeque<u64>>,
}

impl Watcher {
    /// Starts watching `space`. `sink` gets each batch of changes, sorted by
    /// path, on the watcher's own thread.
    pub fn start(
        space: &Space,
        debounce: Duration,
        timing: Arc<dyn Timing>,
        sink: impl Fn(Vec<Change>) + Send + 'static,
    ) -> Result<Self, WatchError> {
        let watch_error = |source| WatchError::Watch {
            space: space.name().to_string(),
            path: space.path().to_path_buf(),
            source,
        };
        let root = space
            .path()
            .canonicalize()
            .map_err(|e| watch_error(notify::Error::io(e)))?;
        let known = space
            .pages()?
            .into_iter()
            .filter_map(|p| Some((p.clone(), hash(&std::fs::read(root.join(&p)).ok()?))))
            .collect();
        let shared = Arc::new(Shared {
            space: space.clone(),
            root: root.clone(),
            state: Mutex::new(State {
                known,
                ..State::default()
            }),
            stop: AtomicBool::new(false),
        });

        let on_event = {
            let shared = shared.clone();
            let timing = timing.clone();
            move |event: notify::Result<notify::Event>| {
                if let Ok(event) = event {
                    // Only content changes count. inotify also reports
                    // opens and attribute events — reads of a Page, even
                    // notify's own walk of the tree — and those would
                    // queue phantom changes (FSEvents never sends them).
                    let noise = matches!(event.kind, notify::EventKind::Access(_))
                        || matches!(
                            event.kind,
                            notify::EventKind::Modify(notify::event::ModifyKind::Metadata(_))
                        );
                    if !noise {
                        shared.saw(&event.paths, timing.now());
                    }
                }
            }
        };
        let mut events = notify::recommended_watcher(on_event).map_err(watch_error)?;
        events
            .watch(&root, notify::RecursiveMode::Recursive)
            .map_err(watch_error)?;

        let looper = shared.clone();
        std::thread::Builder::new()
            .name(format!("slate-watch-{}", space.name()))
            .spawn(move || looper.run(debounce, timing.as_ref(), &sink))
            .map_err(|e| watch_error(notify::Error::io(e)))?;
        Ok(Self {
            shared,
            _events: events,
        })
    }

    /// Runs `f`, in which each Page slate-core writes, moves or deletes in
    /// this Space (on this thread) is known as slate's own before the file
    /// changes. After it can be too late: the write waits for the disk
    /// (`durable`), which can take longer than the debounce.
    pub fn during<T>(&self, f: impl FnOnce() -> T) -> T {
        /// Goes back to the watcher before, also when `f` panics.
        struct Before(Option<Arc<Shared>>);
        impl Drop for Before {
            fn drop(&mut self) {
                TOLD.set(self.0.take());
            }
        }
        let _before = Before(TOLD.replace(Some(self.shared.clone())));
        f()
    }

    /// Tells the watcher slate wrote this, so the change it causes is
    /// marked [`Origin::Own`]. Call it right after the write.
    pub fn wrote(&self, written: &Written) {
        self.shared
            .own(written.path(), hash(written.text().as_bytes()));
    }

    /// Tells the watcher slate removed the Page at `path` (deleted it, or
    /// moved it away), so its removal is marked [`Origin::Own`].
    pub fn removed(&self, path: &str) {
        self.shared.own(path, REMOVED);
    }

    /// Whether the Page at `path`, as it is now (or its being gone), is
    /// slate's own writing.
    pub fn is_own(&self, path: &str) -> bool {
        let now = self.shared.read_hash(path).unwrap_or(REMOVED);
        let state = self.shared.state.locked();
        state.own.get(path).is_some_and(|own| own.contains(&now))
    }

    /// The Space-relative paths with events waiting for the debounce.
    pub fn pending(&self) -> Vec<String> {
        let state = self.shared.state.locked();
        state.pending.iter().cloned().collect()
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

thread_local! {
    /// The watcher told of this thread's writes (see [`Watcher::during`]).
    static TOLD: RefCell<Option<Arc<Shared>>> = const { RefCell::new(None) };
}

/// slate-core is about to write `text` as the Page at `path`.
pub(crate) fn writing(space: &Space, path: &str, text: &str) {
    tell(space, path, hash(text.as_bytes()));
}

/// slate-core is about to delete the Page at `path`, or move it away.
pub(crate) fn removing(space: &Space, path: &str) {
    tell(space, path, REMOVED);
}

/// Runs `f`, whose writes are to the windows as those a sync brings: one of
/// them may have the Page open without having asked for this.
pub(crate) fn from_outside<T>(f: impl FnOnce() -> T) -> T {
    let told = TOLD.take();
    let done = f();
    TOLD.set(told);
    done
}

fn tell(space: &Space, path: &str, text: u64) {
    TOLD.with_borrow(|told| {
        if let Some(shared) = told.as_ref().filter(|s| s.space.path() == space.path()) {
            shared.own(path, text);
        }
    });
}

impl Shared {
    /// Notes the text (its hash) slate itself wrote as the Page at `path`.
    fn own(&self, path: &str, text: u64) {
        let mut state = self.state.locked();
        let own = state.own.entry(path.to_string()).or_default();
        own.retain(|known| *known != text);
        own.push_back(text);
        if own.len() > OWN_WRITES_KEPT {
            own.pop_front();
        }
    }

    /// Notes file events at time `now`.
    fn saw(&self, paths: &[PathBuf], now: Duration) {
        let mut state = self.state.locked();
        for path in paths {
            let Some(relative) = self.relative(path) else {
                continue;
            };
            let is_page = relative.ends_with(".md") && !path.is_dir();
            if is_page {
                state.pending.insert(relative);
            } else if path.is_dir() || !path.exists() {
                if !relative.is_empty() {
                    state.pending.insert(relative);
                }
                state.rescan = true;
            } else {
                continue;
            }
            state.last_event = now;
        }
    }

    /// `path` relative to the Space folder, `/`-separated; `None` outside
    /// the Space or for anything hidden.
    fn relative(&self, path: &Path) -> Option<String> {
        let rest = path.strip_prefix(&self.root).ok()?;
        let mut parts = Vec::new();
        for part in rest.components() {
            let part = part.as_os_str().to_str()?;
            if part.starts_with('.') {
                return None;
            }
            parts.push(part);
        }
        Some(parts.join("/"))
    }

    fn run(&self, debounce: Duration, timing: &dyn Timing, sink: &dyn Fn(Vec<Change>)) {
        let look_every = (debounce / 4).max(Duration::from_millis(5));
        while !self.stop.load(Ordering::Relaxed) {
            let changes = self.batch_if_due(debounce, timing.now());
            if !changes.is_empty() {
                sink(changes);
            }
            timing.pause(look_every);
        }
    }

    /// The changes since the last batch, once `debounce` has passed since
    /// the latest event.
    fn batch_if_due(&self, debounce: Duration, now: Duration) -> Vec<Change> {
        let mut state = self.state.locked();
        let waiting = !state.pending.is_empty() || state.rescan;
        if !waiting || now < state.last_event + debounce {
            return Vec::new();
        }
        let mut paths: BTreeSet<String> = std::mem::take(&mut state.pending)
            .into_iter()
            .filter(|p| p.ends_with(".md"))
            .collect();
        if std::mem::take(&mut state.rescan) {
            paths.extend(state.known.keys().cloned());
            paths.extend(self.page_paths());
        }
        let mut changes = BTreeMap::new();
        for path in paths {
            let now_hash = self.read_hash(&path);
            let before = state.known.get(&path).copied();
            let kind = match (before, now_hash) {
                (None, None) => continue,
                (Some(a), Some(b)) if a == b => continue,
                (None, Some(_)) => ChangeKind::Added,
                (Some(_), Some(_)) => ChangeKind::Changed,
                (Some(_), None) => ChangeKind::Removed,
            };
            let mine = now_hash.unwrap_or(REMOVED);
            let own = state.own.get(&path).is_some_and(|o| o.contains(&mine));
            match now_hash {
                Some(h) => state.known.insert(path.clone(), h),
                None => state.known.remove(&path),
            };
            if !own {
                state.own.remove(&path);
            }
            let origin = if own { Origin::Own } else { Origin::Outside };
            changes.insert(path.clone(), Change { path, kind, origin });
        }
        changes.into_values().collect()
    }

    /// The text hash of the Page at `path`, or `None` if it isn't there.
    fn read_hash(&self, path: &str) -> Option<u64> {
        let file = self.root.join(path);
        if !file.is_file() {
            return None;
        }
        std::fs::read(file).ok().map(|bytes| hash(&bytes))
    }

    fn page_paths(&self) -> Vec<String> {
        self.space.pages().unwrap_or_default()
    }
}

/// Stands for "no Page" among slate's own writes ([`Watcher::removed`]).
const REMOVED: u64 = 0;

fn hash(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}
