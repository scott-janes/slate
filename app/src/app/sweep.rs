//! Removing merged worktrees (`Space::sweep_worktrees`) from the app: at
//! start, once a day on the idle timer's thread, and when a changed ticket
//! is Done (what lets its worktree go), each Space's sweep run off the
//! caller's thread, never two at once (one asked for meanwhile runs after).
//! What a sweep kept for its uncommitted changes is one toast, what failed
//! another; what it removed goes quietly. The worktrees slate made for a code
//! review go the same way when it is approved ([`review_approved`]).

use std::sync::atomic::Ordering;

use slate_core::worktrees::WorktreeSweep;

use super::{AGENT_EVENT, State, WindowSpace};

/// How often the timer sweeps (besides at start and after a ticket changes).
pub const SWEEP_EVERY: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// The toast for the worktrees (`what`: merged or review) sweeps kept for their
/// uncommitted changes (`~/` for `home`), or none when nothing was kept.
pub fn kept_notice(what: &str, sweeps: &[WorktreeSweep], home: &std::path::Path) -> Option<String> {
    let kept: Vec<String> = sweeps
        .iter()
        .flat_map(|s| &s.dirty)
        .map(|p| match p.strip_prefix(home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => p.display().to_string(),
        })
        .collect();
    match kept.len() {
        0 => None,
        1 => Some(format!(
            "Kept a {what} worktree with uncommitted changes: {}",
            kept[0]
        )),
        n => Some(format!(
            "Kept {n} {what} worktrees with uncommitted changes: {}",
            kept.join(", ")
        )),
    }
}

/// The toast for what sweeps (`what`: Merged or Review) failed to do, or none.
pub fn failed_notice(what: &str, sweeps: &[WorktreeSweep]) -> Option<String> {
    let errors: Vec<&str> = sweeps
        .iter()
        .flat_map(|s| &s.errors)
        .map(String::as_str)
        .collect();
    (!errors.is_empty()).then(|| format!("{what} worktrees not removed: {}", errors.join("; ")))
}

/// Shows those toasts, where there is something to say.
fn tell<R: tauri::Runtime>(
    handle: &tauri::AppHandle<R>,
    kept: Option<String>,
    failed: Option<String>,
) {
    use tauri::Emitter;
    for (text, error) in [(kept, false), (failed, true)] {
        if let Some(text) = text {
            let event = crate::agent::AgentEvent::Notice { text, error };
            let _ = handle.emit(AGENT_EVENT, event);
        }
    }
}

/// The code review of the Page at `path` in `space` was approved: its
/// worktrees go, off this thread. Nothing that fails changes the approval.
pub fn review_approved<R: tauri::Runtime>(
    handle: &tauri::AppHandle<R>,
    space: String,
    path: String,
) {
    use tauri::Manager;
    let handle = handle.clone();
    std::thread::spawn(move || {
        let state = handle.state::<State>();
        let runner = slate_core::runner::SystemRunner::new(state.agent_env.extra.clone());
        let swept = WindowSpace::new(&state.config, &space, None)
            .remove_review_worktrees(&path, &state.servers, &runner)
            .unwrap_or_else(|e| WorktreeSweep {
                errors: vec![e],
                ..WorktreeSweep::default()
            });
        let swept = [swept];
        let kept = kept_notice("review", &swept, &state.agent_env.home);
        tell(&handle, kept, failed_notice("Review", &swept));
    });
}

/// Whether a change in `batch` is a ticket now Done (its merged worktree
/// can go).
pub fn ticket_done(state: &State, batch: &super::watch::PageChanges) -> bool {
    let Ok(spaces) = state.config.load() else {
        return false;
    };
    let Ok(space) = spaces.get(Some(&batch.space)) else {
        return false;
    };
    batch.changes.iter().any(|c| {
        c.path.contains("tickets/")
            && std::fs::read_to_string(space.path().join(&c.path)).is_ok_and(|text| {
                let doc = slate_core::format::Document::parse(text);
                slate_core::status::read(&c.path, &doc).column
                    == slate_core::page_cards::Column::Done
            })
    })
}

/// Clears `sweeping` however the sweep ends (a panic too).
struct Sweeping<'a>(&'a State);

impl Drop for Sweeping<'_> {
    fn drop(&mut self) {
        self.0.sweeping.store(false, Ordering::SeqCst);
    }
}

/// Sweeps every Space's projects off this thread; asked while one runs, it
/// runs once more after. What was kept, and what failed, are toasts.
pub fn sweep_soon<R: tauri::Runtime>(handle: &tauri::AppHandle<R>) {
    use tauri::Manager;
    let state = handle.state::<State>();
    state.sweep_again.store(true, Ordering::SeqCst);
    if state.sweeping.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = handle.clone();
    std::thread::spawn(move || {
        let state = handle.state::<State>();
        let _sweeping = Sweeping(&state);
        while state.sweep_again.swap(false, Ordering::SeqCst) {
            let sweeps = sweep_all(&state);
            let kept = kept_notice("merged", &sweeps, &state.agent_env.home);
            tell(&handle, kept, failed_notice("Merged", &sweeps));
        }
    });
}

/// Each Space's sweep (a Space that couldn't be swept, its error).
fn sweep_all(state: &State) -> Vec<WorktreeSweep> {
    let runner = slate_core::runner::SystemRunner::new(state.agent_env.extra.clone());
    match state.config.load() {
        Ok(spaces) => spaces
            .list()
            .iter()
            .map(|space| {
                space
                    .sweep_worktrees(&state.agent_env.home, &runner)
                    .unwrap_or_else(|e| WorktreeSweep {
                        errors: vec![format!("{}: {e}", space.name())],
                        ..WorktreeSweep::default()
                    })
            })
            .collect(),
        Err(e) => vec![WorktreeSweep {
            errors: vec![e.to_string()],
            ..WorktreeSweep::default()
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn the_kept_worktrees_are_one_toast_naming_them() {
        let home = Path::new("/Users/me");
        let sweep = |dirty: &[&str]| WorktreeSweep {
            removed: vec![PathBuf::from("/Users/me/git/app/.worktrees/v1-TICK-001")],
            dirty: dirty.iter().map(PathBuf::from).collect(),
            errors: vec![],
        };
        assert_eq!(kept_notice("merged", &[sweep(&[])], home), None);
        assert_eq!(
            kept_notice(
                "merged",
                &[sweep(&["/Users/me/git/app/.worktrees/v1-TICK-002"])],
                home
            )
            .as_deref(),
            Some(
                "Kept a merged worktree with uncommitted changes: ~/git/app/.worktrees/v1-TICK-002"
            )
        );
        assert_eq!(
            kept_notice(
                "review",
                &[sweep(&["/Users/me/git/app/.worktrees/review-a1b2c3d"])],
                home
            )
            .as_deref(),
            Some(
                "Kept a review worktree with uncommitted changes: ~/git/app/.worktrees/review-a1b2c3d"
            )
        );
        assert_eq!(
            kept_notice(
                "merged",
                &[
                    sweep(&["/Users/me/git/app/.worktrees/v1-TICK-002"]),
                    sweep(&["/srv/api/.worktrees/v2-TICK-007"])
                ],
                home
            )
            .as_deref(),
            Some(
                "Kept 2 merged worktrees with uncommitted changes: ~/git/app/.worktrees/v1-TICK-002, /srv/api/.worktrees/v2-TICK-007"
            )
        );
    }

    #[test]
    fn what_failed_is_one_error_toast() {
        let failed = WorktreeSweep {
            errors: vec![
                "v1-TICK-001 not removed: locked".to_string(),
                "notes: no repo".to_string(),
            ],
            ..WorktreeSweep::default()
        };
        assert_eq!(failed_notice("Merged", &[WorktreeSweep::default()]), None);
        assert_eq!(
            failed_notice("Merged", &[failed]).as_deref(),
            Some("Merged worktrees not removed: v1-TICK-001 not removed: locked; notes: no repo")
        );
    }
}
