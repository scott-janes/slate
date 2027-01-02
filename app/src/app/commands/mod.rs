//! The Tauri commands, one module per area. Each is a thin call into
//! slate-core (mostly through `WindowSpace`, the calling window's Space);
//! the UI calls them by name through `invoke` (`ui/src/lib/api.ts`).

use super::writes::writing;
use super::*;
use tauri::{Manager, WebviewWindow};

pub mod agents;
pub mod board;
pub mod code_review;
pub mod history;
pub mod lsp;
pub mod own_server;
pub mod pages;
pub mod search;
pub mod settings;
pub mod spaces;
pub mod updates;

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
    let windows = state.windows.locked();
    let space = windows.space_checked(window.label(), space)?;
    let watchers = state.watchers.locked();
    f(WindowSpace::new(&state.config, space, watchers.get(space)))
}

/// Runs `f`, which writes, on the Space `space` in its turn, holding no
/// lock a read needs (see `super::writes`): only from a `command(async)`.
/// It is the Space the UI means, whatever its window shows by then, so the
/// save of a window that has just closed still lands.
fn on_space_writing<T>(
    state: &State,
    space: &str,
    f: impl FnOnce(WindowSpace) -> CommandResult<T>,
) -> CommandResult<T> {
    writing(state, || {
        let watcher = state.watchers.locked().share(space);
        f(WindowSpace::new(&state.config, space, watcher.as_deref()))
    })
}

/// [`on_space`] for starting runs, which takes a while: `f` runs with only
/// `State::starting` held, so call it from an async command, off the main
/// thread.
fn on_space_starting<T>(
    window: &WebviewWindow,
    state: &State,
    space: &str,
    f: impl FnOnce(WindowSpace) -> CommandResult<T>,
) -> CommandResult<T> {
    let _starting = state.starting.locked();
    state
        .windows
        .locked()
        .space_checked(window.label(), space)?;
    let watcher = state.watchers.locked().share(space);
    f(WindowSpace::new(&state.config, space, watcher.as_deref()))
}
