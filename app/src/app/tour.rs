//! Code reviews' tours written by another model than the one that built the
//! change (Settings → Agents → Steps → Tour): when slate has one written by
//! itself ([`write_tours_due`], [`look_for_tours`]), and **Write the tour**.
//! What is asked and what of the answer goes on the Page is slate-core's
//! (`code_review/tour/job.rs`); the program runs with no tools, in an empty
//! folder of its own (`agents/tour_writer.rs`, `crate::agent::ask`), and is no
//! run of the plan's agent: not in the run log, no session, no activity. One
//! runs at a time. That one is being written, or why it isn't there, is kept
//! here while slate runs ([`Tours`]), for the review to say.

use std::time::Duration;

use slate_core::agents::{tour_answer, tour_command};
use slate_core::code_review::{ReviewRange, TourFailure};

use super::*;
use crate::agent::{Asking, ask};

/// How long a model has to write one.
pub const TOUR_LIMIT: Duration = Duration::from_secs(10 * 60);

/// What became of a tour another model was asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TourView {
    pub writing: bool,
    /// Why there is none.
    pub failed: Option<String>,
    /// Another for each time one is asked for, so that a failure is told once.
    pub run: u64,
}

/// The tours being written, and those that failed since slate started.
#[derive(Default)]
pub struct Tours {
    /// By Space and Page: the last one asked for.
    asked: Mutex<HashMap<(String, String), Tour>>,
    runs: std::sync::atomic::AtomicU64,
    /// Held while a program runs.
    turn: Mutex<()>,
}

struct Tour {
    run: u64,
    /// The `review_head:` it is for.
    head: String,
    state: TourState,
}

enum TourState {
    /// With the program, once its turn came.
    Writing(Option<Arc<Asking>>),
    Failed(String),
}

impl Tours {
    /// Takes note of a tour of the Page at `path` for its commit `head`. One
    /// for an earlier commit is ended; none when this one is being written.
    pub fn start(&self, space: &str, path: &str, head: &str) -> Option<u64> {
        let key = (space.to_string(), path.to_string());
        let mut asked = self.asked.locked();
        let old = asked.remove(&key);
        if let Some(old) = old {
            match &old.state {
                TourState::Writing(_) if old.head == head => {
                    asked.insert(key, old);
                    return None;
                }
                TourState::Writing(Some(program)) => program.stop(),
                _ => {}
            }
        }
        let run = self.runs.fetch_add(1, Ordering::Relaxed) + 1;
        let (head, state) = (head.to_string(), TourState::Writing(None));
        asked.insert(key, Tour { run, head, state });
        Some(run)
    }

    /// The program of `run`: ended at once when that isn't wanted any more.
    fn runs_in(&self, run: u64, program: Arc<Asking>) {
        match self.asked.locked().values_mut().find(|t| t.run == run) {
            Some(tour) => tour.state = TourState::Writing(Some(program)),
            None => program.stop(),
        }
    }

    fn wanted(&self, run: u64) -> bool {
        self.asked.locked().values().any(|t| t.run == run)
    }

    fn end(&self, run: u64, failed: Option<String>) {
        let mut asked = self.asked.locked();
        match failed {
            None => asked.retain(|_, t| t.run != run),
            Some(why) => {
                if let Some(tour) = asked.values_mut().find(|t| t.run == run) {
                    tour.state = TourState::Failed(why);
                }
            }
        }
    }

    /// Whether one of the Page at `path` is being written.
    fn writing(&self, space: &str, path: &str) -> bool {
        let key = (space.to_string(), path.to_string());
        let asked = self.asked.locked();
        let state = asked.get(&key).map(|t| &t.state);
        matches!(state, Some(TourState::Writing(_)))
    }

    /// Ends the one of the Page at `path`.
    fn stop(&self, space: &str, path: &str) {
        let key = (space.to_string(), path.to_string());
        let tour = self.asked.locked().remove(&key);
        if let Some(TourState::Writing(Some(program))) = tour.map(|t| t.state) {
            program.stop();
        }
    }

    /// Ends every program, as slate quits.
    pub fn stop_all(&self) {
        for (_, tour) in self.asked.locked().drain() {
            if let TourState::Writing(Some(program)) = tour.state {
                program.stop();
            }
        }
    }
}

impl WindowSpace<'_> {
    /// The `review_head:` of the Page at `path`.
    pub fn review_head(&self, path: &str) -> CommandResult<String> {
        self.with(|space| {
            let page = space.read(path).map_err(message)?;
            let range = ReviewRange::of(page.document());
            let none = || format!("`{path}` isn't waiting for a code review");
            range.map(|r| r.head).ok_or_else(none)
        })
    }

    pub fn code_tour(&self, path: &str, tours: &Tours) -> CommandResult<TourView> {
        let head = self.review_head(path)?;
        let asked = tours.asked.locked();
        let tour = asked.get(&(self.space.to_string(), path.to_string()));
        Ok(match tour.filter(|t| t.head == head) {
            None => TourView::default(),
            Some(Tour { run, state, .. }) => TourView {
                writing: matches!(state, TourState::Writing(_)),
                failed: match state {
                    TourState::Failed(why) => Some(why.clone()),
                    TourState::Writing(_) => None,
                },
                run: *run,
            },
        })
    }

    /// The Pages of `changed` (none: all there are) that slate has a tour
    /// written for now, with their commits. Each is given once.
    pub fn tours_due(&self, changed: Option<&PageChanges>) -> Vec<(String, String)> {
        let settings = self.config.load_settings().unwrap_or_default();
        if settings.agents.tour_writer().is_none() || !settings.code_review.tour {
            return Vec::new();
        }
        let paths: Vec<String> = match changed {
            Some(batch) => batch.changes.iter().map(|c| c.path.clone()).collect(),
            None => {
                let waiting = self.code_reviews().unwrap_or_default();
                waiting.into_iter().map(|e| e.path).collect()
            }
        };
        let log = self.run_log();
        let due = |path: String| {
            let due = self.with(|space| space.tour_due(&path, &log).map_err(message));
            match due {
                Ok(head) => Some((path, head?)),
                Err(e) => {
                    eprintln!("slate: no tour of `{path}`: {e}");
                    None
                }
            }
        };
        paths.into_iter().filter_map(due).collect()
    }

    /// Ends the tours being written of the Pages of `batch` that don't wait
    /// for their code review any more: approved, sent back or moved by hand.
    pub fn end_tours(&self, batch: &PageChanges, tours: &Tours) {
        for Change { path, .. } in &batch.changes {
            let over = || self.with(|space| Ok(!space.awaits_code_review(path)));
            if tours.writing(self.space, path) && over().unwrap_or(false) {
                tours.stop(self.space, path);
            }
        }
    }

    /// Has the tour of `run` ([`Tours::start`]) written, when its turn comes,
    /// and waits for it; the review's Page, when it changed.
    pub fn write_tour(
        &self,
        path: &str,
        run: u64,
        tours: &Tours,
        env: &AgentEnv,
        today: Date,
        limit: Duration,
    ) -> Option<String> {
        let _turn = tours.turn.locked();
        if !tours.wanted(run) {
            return None;
        }
        let done = self.tour_from(path, run, tours, env, today, limit);
        tours.end(run, done.as_ref().err().cloned());
        done.ok().flatten()
    }

    fn tour_from(
        &self,
        path: &str,
        run: u64,
        tours: &Tours,
        env: &AgentEnv,
        today: Date,
        limit: Duration,
    ) -> CommandResult<Option<String>> {
        let settings = self.config.load_settings().map_err(message)?.agents;
        let Some(writer) = settings.tour_writer() else {
            return Err("no model is set for it in Settings → Agents → Steps".to_string());
        };
        let runner = slate_core::runner::SystemRunner::new(env.extra.clone());
        let home = self.config.home();
        let job = self.with(|space| {
            space
                .tour_job(path, home, &runner, &mut RandomUids)
                .map_err(message)
        })?;
        let Some(job) = job else {
            return Ok(None);
        };
        let empty = tempfile::tempdir().map_err(|e| format!("can't make a folder for it: {e}"))?;
        let model = settings.model_for_step(slate_core::agents::TOUR_STEP);
        let program = env.find(&settings, writer.agent);
        let mut command = tour_command(
            writer.agent,
            program.as_deref().unwrap_or(std::path::Path::new("")),
            model,
            empty.path(),
            job.prompt.clone(),
        )?;
        if program.is_none() {
            return Err(not_installed(writer.agent));
        }
        command.env = vec![("PATH".to_string(), env.child_path())];
        let said = ask(&command, limit, &|program| tours.runs_in(run, program))?;
        let Some(said) = said else {
            return Ok(None);
        };
        let answer = tour_answer(&said.out, &said.log, model)?;
        self.with(|space| match space.write_tour(&job, &answer, today) {
            Ok(written) => Ok(written.map(|written| {
                self.wrote(&written);
                written.path().to_string()
            })),
            Err(TourFailure::Stale) => Ok(None),
            Err(e) => Err(message(e)),
        })
    }
}

/// Has the tour of the Page at `path` for its commit `head` written off this
/// thread, unless it is being written, and tells the windows.
pub(super) fn write_tour_soon<R: tauri::Runtime>(
    handle: &tauri::AppHandle<R>,
    space: String,
    path: String,
    head: String,
) {
    use tauri::{Emitter, EventTarget, Manager};
    let Some(run) = handle.state::<State>().tours.start(&space, &path, &head) else {
        return;
    };
    let handle = handle.clone();
    std::thread::spawn(move || {
        let of = serde_json::json!({ "space": space, "path": path });
        let _ = handle.emit(CODE_TOUR_EVENT, &of);
        let state = handle.state::<State>();
        let watcher = state.watchers.locked().share(&space);
        let ws = WindowSpace::new(&state.config, &space, watcher.as_deref());
        let today = state.clock.today();
        let written = ws.write_tour(
            &path,
            run,
            &state.tours,
            &state.agent_env,
            today,
            TOUR_LIMIT,
        );
        if let Some(path) = written {
            // Slate's own, but no window has it: one with that Page open
            // reads it again, as it does after a change from outside.
            let showing = state.windows.locked().showing(&space).map(str::to_string);
            let changes = vec![Change {
                path,
                kind: slate_core::watcher::ChangeKind::Changed,
                origin: Origin::Outside,
            }];
            if let Some(label) = showing {
                let to = EventTarget::webview_window(label);
                let _ = handle.emit_to(to, PAGE_CHANGES, PageChanges { space, changes });
            }
        }
        let _ = handle.emit(CODE_TOUR_EVENT, &of);
    });
}

/// After a change in a Space: ends the tours nobody waits for any more, and
/// has those written that are due now.
pub(super) fn write_tours_due<R: tauri::Runtime>(
    handle: &tauri::AppHandle<R>,
    batch: &PageChanges,
) {
    use tauri::Manager;
    let state = handle.state::<State>();
    let ws = WindowSpace::new(&state.config, &batch.space, None);
    ws.end_tours(batch, &state.tours);
    let due = ws.tours_due(Some(batch));
    for (path, head) in due {
        write_tour_soon(handle, batch.space.clone(), path, head);
    }
}

/// As slate starts: has the tours written of what was built while it was
/// closed, off this thread.
pub(super) fn look_for_tours<R: tauri::Runtime>(handle: &tauri::AppHandle<R>) {
    use tauri::Manager;
    let handle = handle.clone();
    std::thread::spawn(move || {
        let state = handle.state::<State>();
        let Ok(spaces) = state.config.load() else {
            return;
        };
        for space in spaces.list() {
            let ws = WindowSpace::new(&state.config, space.name(), None);
            for (path, head) in ws.tours_due(None) {
                write_tour_soon(&handle, space.name().to_string(), path, head);
            }
        }
    });
}
