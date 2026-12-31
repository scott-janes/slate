//! History and REVIEW: git through slate-core's `history` and `review`,
//! and the app's auto-commit (`note_changes` from the watchers' batches,
//! `commit_due` every second and on exit).

use super::*;

/// What REVIEW and History need to know of the Space's repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HistoryInfo {
    /// The Space's folder is in a git repository (else `git init` is offered).
    pub repo: bool,
    /// The repository has a remote (Push is shown only then).
    pub remote: bool,
    /// slate commits this Space (`[history] off` doesn't name it).
    pub auto_commit: bool,
    /// The branch tracks an upstream (`ahead`/`behind` are known then).
    pub upstream: bool,
    /// Commits only on the branch, as last fetched.
    pub ahead: u32,
    /// Commits only on the upstream, as last fetched.
    pub behind: u32,
}

/// What a sync did (serialised to the UI; the counts are as they were
/// before the pull, see `PullOutcome`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SyncOutcome {
    /// Remote commits were fast-forwarded in.
    pub pulled: bool,
    /// Local commits that went out after the pull.
    pub pushed: bool,
    pub ahead: u32,
    pub behind: u32,
}

/// History and REVIEW: thin calls into `slate_core::history` and
/// `slate_core::review`. `uncommitted` is the outside changes the app's
/// auto-commit holds for the Space (see `uncommitted`).
impl WindowSpace<'_> {
    pub fn history_info(&self) -> CommandResult<HistoryInfo> {
        let settings = self.config.load_settings().map_err(message)?;
        self.with(|space| {
            let upstream = space.has_upstream();
            let (ahead, behind) = if upstream {
                space.ahead_behind().unwrap_or((0, 0))
            } else {
                (0, 0)
            };
            Ok(HistoryInfo {
                repo: space.is_repo(),
                remote: space.has_remote(),
                auto_commit: settings.history.auto_commit(space.name()),
                upstream,
                ahead,
                behind,
            })
        })
    }

    /// Pull (ff-only) then push: the one Sync the button and `SPC g s` run.
    /// A branch with no upstream is pushed to set one (git's own choice),
    /// which is also how a fresh remote gets its first push. The counts are
    /// what the pull found (as in `PullOutcome`): `behind` is how many
    /// commits came down.
    pub fn sync(&self) -> CommandResult<SyncOutcome> {
        self.with(|space| {
            if !space.has_remote() {
                return Err("this Space has no remote to sync with".to_string());
            }
            let (ahead, behind, pulled) = if space.has_upstream() {
                // fetch + fast-forward; refuses when both sides moved.
                let out = space.pull().map_err(message)?;
                (out.ahead, out.behind, out.pulled)
            } else {
                (0, 0, false)
            };
            let pushed = if ahead > 0 || !space.has_upstream() {
                space.push().map_err(message)?;
                true
            } else {
                false
            };
            Ok(SyncOutcome {
                pulled,
                pushed,
                ahead,
                behind,
            })
        })
    }

    /// The Space's remote URL (`git remote get-url origin`), `None` with
    /// no remote at all: Settings' Sync row reads this.
    pub fn remote(&self) -> CommandResult<Option<String>> {
        self.with(|space| Ok(space.remote()))
    }

    /// Points the Space's remote (`origin`) at `url`, creating it if the
    /// Space has none yet.
    pub fn set_remote(&self, url: &str) -> CommandResult<()> {
        self.with(|space| space.set_remote(url).map_err(message))
    }

    /// Asks the remote at `url` for its branches (`git ls-remote`): Ok
    /// when it answers, the git error as a message when it doesn't.
    pub fn test_remote(&self, url: &str) -> CommandResult<()> {
        self.with(|space| space.test_remote(url).map_err(message))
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

    pub(super) fn review<T>(
        &self,
        f: impl FnOnce(&Review) -> CommandResult<T>,
    ) -> CommandResult<T> {
        self.with(|space| f(&Review::of(self.config, space).map_err(message)?))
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
}

/// Clones `url` into `folder` and adds it as the Space `name` (Settings'
/// "Clone a Space from a remote…"). The clone happens first, so a Space is
/// only listed once its folder is really there.
pub fn clone_space(
    config: &SpacesConfig,
    name: &str,
    folder: &std::path::Path,
    url: &str,
) -> CommandResult<Vec<SpaceInfo>> {
    Space::clone_into(folder, url).map_err(message)?;
    add_space(config, name, &folder.display().to_string())
}

/// Notes a batch of changes for auto-commit (unless it is off for the
/// Space): your own writes as yours, outside ones as Claude's when an MCP
/// session wrote that Page lately (presence), else as outside changes.
pub(super) fn note_changes(state: &State, batch: &PageChanges) {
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
    let mut history = state.history.locked();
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
pub(super) fn claude_wrote(
    presence: &[slate_core::presence::SessionPresence],
    space: &str,
    path: &str,
) -> bool {
    presence
        .iter()
        .any(|s| s.pages.iter().any(|t| t.space == space && t.path == path))
}

/// The outside changes in `space` slate hasn't committed yet, for REVIEW.
pub(super) fn uncommitted(state: &State, space: &str) -> Vec<Uncommitted> {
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
        .locked()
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
pub(super) fn commit_due<R: tauri::Runtime>(app: &tauri::AppHandle<R>, all: bool) {
    use tauri::{Emitter, Manager};
    let state = app.state::<State>();
    let flushed = {
        let mut history = state.history.locked();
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
