//! One watcher per configured, existing Space (`SpaceWatchers`, kept in
//! step by `sync_watchers`), what its batches feed (each Space's links
//! graph `SpaceLinks` and search index `SpaceSearch`), and `route`: every
//! change to every window as `space-changes`, the outside ones to the
//! windows showing that Space as `page-changes`.

use super::*;

/// A batch of outside changes in one Space, as sent to the UI.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PageChanges {
    pub space: String,
    pub changes: Vec<Change>,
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
pub struct SpaceWatchers(HashMap<String, Arc<Watcher>>);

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
                    self.0.insert(name.to_string(), Arc::new(watcher));
                }
                // The app still works; it just won't see changes there.
                Err(e) => eprintln!("slate: not watching `{name}` for changes: {e}"),
            }
        }
    }

    pub fn get(&self, space: &str) -> Option<&Watcher> {
        self.0.get(space).map(Arc::as_ref)
    }

    /// The watcher to keep past the lock, for work that takes a while.
    pub fn share(&self, space: &str) -> Option<Arc<Watcher>> {
        self.0.get(space).cloned()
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
        let mut graphs = self.0.locked();
        if !graphs.contains_key(space) {
            let graph = with_space(config, space, |s| LinksGraph::build(s).map_err(message))?;
            graphs.insert(space.to_string(), graph);
        }
        Ok(graphs[space].backlinks(path))
    }

    /// Drops Space `space`'s graph; the next backlinks call builds it again.
    pub fn forget(&self, space: &str) {
        self.0.locked().remove(space);
    }

    /// Follows a batch of changes in one Space (nothing until its graph is built).
    pub fn follow(&self, config: &SpacesConfig, batch: &PageChanges) {
        let mut graphs = self.0.locked();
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
pub struct SpaceSearch {
    slots: Mutex<HashMap<String, Slot>>,
    /// The Spaces whose index is open (built and caught up): see `indexing`.
    open: Mutex<std::collections::HashSet<String>>,
}

type Slot = Arc<Mutex<Option<SearchIndex>>>;

impl SpaceSearch {
    pub(super) fn slot(&self, space: &str) -> Slot {
        self.slots
            .locked()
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
        self.index(config, space)?
            .search(query, limit)
            .map_err(message)
    }

    /// The unlinked mentions of the Page at `path` in Space `space`.
    pub fn unlinked_mentions(
        &self,
        config: &SpacesConfig,
        space: &str,
        path: &str,
    ) -> CommandResult<UnlinkedMentions> {
        let index = self.index(config, space)?;
        with_space(config, space, |s| {
            s.unlinked_mentions(&index, path).map_err(message)
        })
    }

    /// Space `space`'s index, opened (built or caught up) if it isn't: a
    /// clone sharing it, so a search holds no lock while it runs.
    fn index(&self, config: &SpacesConfig, space: &str) -> CommandResult<SearchIndex> {
        let slot = self.slot(space);
        let mut index = slot.locked();
        if let Some(open) = index.as_ref() {
            return Ok(open.clone());
        }
        let open = with_space(config, space, |s| {
            SearchIndex::open(config, s).map_err(message)
        })?;
        *index = Some(open.clone());
        // Unless it was forgotten meanwhile: the next search opens it again.
        if self
            .slots
            .locked()
            .get(space)
            .is_some_and(|s| Arc::ptr_eq(s, &slot))
        {
            self.open.locked().insert(space.to_string());
        }
        Ok(open)
    }

    /// Opens Space `space`'s index (building or catching it up) if it isn't open.
    pub fn warm(&self, config: &SpacesConfig, space: &str) -> CommandResult<()> {
        self.search(config, space, "", 1).map(|_| ())
    }

    /// Whether a search of Space `space` would wait for its index to be
    /// built or caught up: it isn't open yet (or is being opened now).
    /// Never waits itself, and a search or batch over an open index isn't
    /// indexing.
    pub fn indexing(&self, space: &str) -> bool {
        !self.open.locked().contains(space)
    }

    /// Closes Space `space`'s index; the next search opens it again.
    pub fn forget(&self, space: &str) {
        self.slots.locked().remove(space);
        self.open.locked().remove(space);
    }

    /// Follows a batch of changes in one Space (nothing until its index is open).
    pub fn follow(&self, config: &SpacesConfig, batch: &PageChanges) {
        let Some(slot) = self.slots.locked().get(&batch.space).cloned() else {
            return;
        };
        let mut index = slot.locked();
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

/// Brings the Space watchers in line with the config (see
/// `SpaceWatchers::sync`); each sends its batches through [`route`].
pub(super) fn sync_watchers<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;
    let state = app.state::<State>();
    let Ok(spaces) = state.config.load() else {
        return;
    };
    let mut watchers = state.watchers.locked();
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
                    advance_ticket_runs(&handle, &batch.space);
                    // A ticket's Done lets its merged worktree go.
                    if super::sweep::ticket_done(&state, &batch) {
                        super::sweep::sweep_soon(&handle);
                    }
                    write_tours_due(&handle, &batch);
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
                    let windows = state.windows.locked();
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

/// After a change in `space`, its active runs start what is due (a
/// ticket's Done frees a slot or unblocks one) or stop, off the watcher's
/// thread; each start, stop or failure is a toast.
fn advance_ticket_runs<R: tauri::Runtime>(handle: &tauri::AppHandle<R>, space: &str) {
    use tauri::{Emitter, Manager};
    if handle.state::<State>().ticket_runs.active(space) == 0 {
        return;
    }
    let (handle, space) = (handle.clone(), space.to_string());
    std::thread::spawn(move || {
        let state = handle.state::<State>();
        let results = {
            let _starting = state.starting.locked();
            let watcher = state.watchers.locked().share(&space);
            let ws = WindowSpace::new(&state.config, &space, watcher.as_deref());
            let ws = super::claims::claiming(ws, &state);
            state.ticket_runs.advance(&ws, &state.agent_env, &|req| {
                super::claims::run_saying(&handle, &state, req)
            })
        };
        for result in results {
            let (text, error) = result.notice();
            let event = crate::agent::AgentEvent::Notice { text, error };
            let _ = handle.emit(AGENT_EVENT, event);
        }
    });
}
