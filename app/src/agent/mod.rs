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
pub(crate) mod fake;
mod models;
mod process;
mod runs;
mod sw_install;
mod t3_models;

pub use connect::*;
pub use models::*;
pub use process::*;
pub use runs::*;
pub use sw_install::*;

use slate_core::sync::Locked;
