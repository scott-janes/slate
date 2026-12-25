//! The Tauri commands, one module per area. Each is a thin call into
//! slate-core (mostly through `WindowSpace`, the calling window's Space);
//! the UI calls them by name through `invoke` (`ui/src/lib/api.ts`).

use super::*;
use tauri::{Manager, WebviewWindow};

pub mod agents;
pub mod board;
pub mod history;
pub mod pages;
pub mod search;
pub mod settings;
pub mod spaces;

/// Runs `f` on this window's Space, which must be `space` (the UI
/// says which Space it means, so a command sent before a switch can't
/// act on the new one), holding the windows' lock so it can't switch
/// meanwhile.
fn on_space<T>(
    window: &WebviewWindow,
    state: &State,
    space: &str,
    f: impl FnOnce(WindowSpace) -> CommandResult<T>,
) -> CommandResult<T> {
    let windows = state.windows.lock().unwrap();
    let space = windows.space_checked(window.label(), space)?;
    let watchers = state.watchers.lock().unwrap();
    f(WindowSpace::new(&state.config, space, watchers.get(space)))
}
