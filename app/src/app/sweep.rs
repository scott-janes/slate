//! Removing merged worktrees (`Space::sweep_worktrees`) from the app: at
//! start, once a day on the idle timer's thread, and after a change to a
//! ticket (its Done is what lets its worktree go), each Space's sweep run
//! off the caller's thread, never two at once. What a sweep kept for its
//! uncommitted changes is one toast; what it removed goes quietly.

use std::sync::atomic::Ordering;

use slate_core::worktrees::WorktreeSweep;

use super::{AGENT_EVENT, State};

/// How often the timer sweeps (besides at start and after a ticket changes).
pub const SWEEP_EVERY: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// The toast for the worktrees sweeps kept for their uncommitted changes
/// (`~/` for `home`), or none when nothing was kept.
pub fn kept_notice(sweeps: &[WorktreeSweep], home: &std::path::Path) -> Option<String> {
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
            "Kept a merged worktree with uncommitted changes: {}",
            kept[0]
        )),
        n => Some(format!(
            "Kept {n} merged worktrees with uncommitted changes: {}",
            kept.join(", ")
        )),
    }
}

/// Sweeps every Space's projects off this thread (skipped while one runs);
/// the worktrees kept are a toast.
pub fn sweep_soon<R: tauri::Runtime>(handle: &tauri::AppHandle<R>) {
    use tauri::{Emitter, Manager};
    let state = handle.state::<State>();
    if state.sweeping.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = handle.clone();
    std::thread::spawn(move || {
        let state = handle.state::<State>();
        let runner = slate_core::runner::SystemRunner::new(state.agent_env.extra.clone());
        let sweeps: Vec<WorktreeSweep> = match state.config.load() {
            Ok(spaces) => spaces
                .list()
                .iter()
                .filter_map(
                    |space| match space.sweep_worktrees(&state.agent_env.home, &runner) {
                        Ok(sweep) => Some(sweep),
                        Err(e) => {
                            eprintln!(
                                "slate: merged worktrees of `{}` not swept: {e}",
                                space.name()
                            );
                            None
                        }
                    },
                )
                .collect(),
            Err(_) => Vec::new(),
        };
        state.sweeping.store(false, Ordering::SeqCst);
        if let Some(text) = kept_notice(&sweeps, &state.agent_env.home) {
            let event = crate::agent::AgentEvent::Notice { text, error: false };
            let _ = handle.emit(AGENT_EVENT, event);
        }
    });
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
        };
        assert_eq!(kept_notice(&[sweep(&[])], home), None);
        assert_eq!(
            kept_notice(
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
}
