//! Cleaning up done plans' sessions (`Space::clean_up_sessions`) from the
//! app: at start and once a day on the idle timer's thread, every Space,
//! with `[agents] cleanup_days` (0: never) and the app's clock, off that
//! thread. What went is one toast, what couldn't go another.

use slate_core::cleanup::Cleanup;

use super::{AGENT_EVENT, State};

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The toast for what a cleanup removed, or none when it removed nothing.
pub fn cleaned_notice(done: &Cleanup, days: u32) -> Option<String> {
    if done.plans.is_empty() {
        return None;
    }
    let claude = done
        .trashed
        .iter()
        .filter(|f| f.extension().is_some_and(|e| e == "jsonl"))
        .count();
    let mut parts = Vec::new();
    if claude > 0 {
        parts.push(format!(
            "{} moved to the Trash",
            plural(claude, "Claude session", "Claude sessions")
        ));
    }
    if !done.opencode.is_empty() {
        parts.push(format!(
            "{} removed",
            plural(done.opencode.len(), "OpenCode session", "OpenCode sessions")
        ));
    }
    if done.logs > 0 {
        parts.push(format!(
            "{} deleted",
            plural(done.logs, "run file", "run files")
        ));
    }
    Some(format!(
        "Cleaned up {} done over {days} days: {}",
        plural(done.plans.len(), "plan", "plans"),
        parts.join(", ")
    ))
}

/// The toast for what a cleanup couldn't remove (the first three, then how
/// many more), or none.
pub fn skipped_notice(done: &Cleanup) -> Option<String> {
    let n = done.skipped.len();
    (n > 0).then(|| {
        let shown = done.skipped[..n.min(3)].join("; ");
        match n {
            0..=3 => format!("Not cleaned up (tried again tomorrow): {shown}"),
            _ => format!(
                "Not cleaned up (tried again tomorrow): {shown}; and {} more",
                n - 3
            ),
        }
    })
}

/// Set while a cleanup runs: one at a time.
static CLEANING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Clears `CLEANING` however the cleanup ends (a panic too).
struct Cleaning;

impl Drop for Cleaning {
    fn drop(&mut self) {
        CLEANING.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Cleans up every Space's done plans off this thread; its toasts.
pub fn clean_up_soon<R: tauri::Runtime>(handle: &tauri::AppHandle<R>) {
    use tauri::{Emitter, Manager};
    if CLEANING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let handle = handle.clone();
    std::thread::spawn(move || {
        let _cleaning = Cleaning;
        let state = handle.state::<State>();
        // Settings that don't read: no cleanup (they may say never).
        let days = match state.config.load_settings() {
            Ok(s) => s.agents.cleanup_days,
            Err(e) => {
                let text = format!("Sessions not cleaned up: can't read Settings: {e}");
                let _ = handle.emit(
                    AGENT_EVENT,
                    crate::agent::AgentEvent::Notice { text, error: true },
                );
                return;
            }
        };
        let runner = slate_core::runner::SystemRunner::new(state.agent_env.extra.clone());
        let trash = slate_core::cleanup::SystemTrash(&runner);
        let log = slate_core::runs::RunLog::new(state.config.runs_dir());
        let today = state.clock.today();
        let mut done = Cleanup::default();
        match state.config.load() {
            Ok(spaces) => {
                for space in spaces.list() {
                    let one = space.clean_up_sessions(
                        days,
                        today,
                        &log,
                        &state.agent_env.home,
                        &runner,
                        &trash,
                    );
                    done.plans.extend(one.plans);
                    done.trashed.extend(one.trashed);
                    done.opencode.extend(one.opencode);
                    done.logs += one.logs;
                    done.skipped.extend(one.skipped);
                }
            }
            Err(e) => done.skipped.push(e.to_string()),
        }
        let notices = [
            (cleaned_notice(&done, days), false),
            (skipped_notice(&done), true),
        ];
        for (text, error) in notices {
            if let Some(text) = text {
                let event = crate::agent::AgentEvent::Notice { text, error };
                let _ = handle.emit(AGENT_EVENT, event);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn what_a_cleanup_removed_is_one_toast() {
        assert_eq!(cleaned_notice(&Cleanup::default(), 7), None);
        let done = Cleanup {
            plans: vec!["a/plan.md".into(), "b/plan.md".into()],
            trashed: vec![
                PathBuf::from("/h/.claude/projects/x/s1.jsonl"),
                PathBuf::from("/h/.claude/projects/x/s1"),
                PathBuf::from("/h/.claude/projects/y/s2.jsonl"),
            ],
            opencode: vec!["oc-1".into()],
            logs: 3,
            skipped: vec![],
        };
        assert_eq!(
            cleaned_notice(&done, 7).as_deref(),
            Some(
                "Cleaned up 2 plans done over 7 days: 2 Claude sessions moved to the Trash, 1 OpenCode session removed, 3 run files deleted"
            )
        );
        let logs_only = Cleanup {
            plans: vec!["a/plan.md".into()],
            logs: 1,
            ..Cleanup::default()
        };
        assert_eq!(
            cleaned_notice(&logs_only, 10).as_deref(),
            Some("Cleaned up 1 plan done over 10 days: 1 run file deleted")
        );
    }

    #[test]
    fn what_a_cleanup_skipped_is_an_error_toast() {
        assert_eq!(skipped_notice(&Cleanup::default()), None);
        let done = Cleanup {
            skipped: vec!["OpenCode session oc-1 not removed: opencode isn't installed".into()],
            ..Cleanup::default()
        };
        assert_eq!(
            skipped_notice(&done).as_deref(),
            Some(
                "Not cleaned up (tried again tomorrow): OpenCode session oc-1 not removed: opencode isn't installed"
            )
        );
        let many = Cleanup {
            skipped: (1..=5).map(|n| format!("s{n}")).collect(),
            ..Cleanup::default()
        };
        assert_eq!(
            skipped_notice(&many).as_deref(),
            Some("Not cleaned up (tried again tomorrow): s1; s2; s3; and 2 more")
        );
    }
}
