//! The agent runner: slate starts Claude Code or OpenCode itself, so the
//! user needn't paste commands (Copy for Claude still works; this is the
//! other way). One agent session per plan: a headless Claude session is
//! one long-lived stream-json process while slate is open, and every later
//! message for the plan ("Send answers", spec, tickets) goes to its stdin;
//! it ends when idle too long, on Stop, or when slate quits, and the next
//! run resumes it by id. OpenCode has no streamed input, so each message
//! is a run of its own in the plan's session. Terminal runs open a
//! terminal window running the interactive command.
//!
//! Processes are started through [`ProcessRunner`], which tests fake: no
//! real CLI runs in tests.

mod connect;
#[cfg(test)]
mod fake;
mod process;
mod runs;

pub use connect::*;
pub use process::*;
pub use runs::*;

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Locks `m`, recovering it if a thread panicked while holding it: the
/// runs' bookkeeping stays usable, so one failed run doesn't stop every
/// later one.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
