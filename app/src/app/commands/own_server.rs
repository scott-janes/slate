//! Commands behind "Set up my server". They wait on the network for as long
//! as it takes, so each runs off the async runtime and holds no lock the
//! windows wait on.

use super::*;
use tauri::Emitter;

/// Runs `work`, which reports its steps to this window, on a thread of its own.
async fn stepping<T: Send + 'static>(
    window: WebviewWindow,
    work: impl FnOnce(&State, &mut dyn FnMut(&str)) -> CommandResult<T> + Send + 'static,
) -> CommandResult<T> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = window.state::<State>();
        work(&state, &mut |step| {
            let _ = window.emit_to(window.label(), SERVER_STEP_EVENT, step);
        })
    })
    .await
    .map_err(message)?
}

/// The fingerprint of the server at `address`, for the user to confirm.
#[tauri::command]
pub async fn server_key(window: WebviewWindow, address: String) -> CommandResult<super::ServerKey> {
    stepping(window, move |state, _| {
        super::server_key(&state.config, &address)
    })
    .await
}

/// Sets the server up and makes it `space`'s remote.
#[tauri::command]
pub async fn upload_to_server(
    window: WebviewWindow,
    space: String,
    login: super::ServerLogin,
    open_web: bool,
) -> CommandResult<()> {
    stepping(window.clone(), move |state, step| {
        let done =
            super::upload_to_server(&state.config, &state.syncs, &space, login, open_web, step);
        // Another computer may get it from there now: what is reviewed goes too.
        state.reviewed.locked().insert(space.clone());
        let _ = window.emit(HISTORY_EVENT, &space);
        done
    })
    .await
}

/// Brings `from` off the server to `folder`, as the new Space `name`.
#[tauri::command]
pub async fn get_new_from_server(
    window: WebviewWindow,
    name: String,
    folder: String,
    from: String,
    login: super::ServerLogin,
) -> CommandResult<Vec<SpaceInfo>> {
    stepping(window.clone(), move |state, step| {
        let folder = std::path::Path::new(&folder);
        let spaces = super::get_new_from_server(&state.config, &name, folder, &from, login, step)?;
        sync_watchers(window.app_handle());
        Ok(spaces)
    })
    .await
}

/// Brings `from` off the server as this window's missing Space, then
/// watches it.
#[tauri::command]
pub async fn get_from_server(
    window: WebviewWindow,
    from: String,
    login: super::ServerLogin,
) -> CommandResult<SpaceView> {
    stepping(window.clone(), move |state, step| {
        let name = state.space_of(window.label())?;
        super::get_from_server(&state.config, &name, &from, login, step)?;
        sync_watchers(window.app_handle());
        let mode = state.windows.locked().mode_of(window.label());
        super::space(&state.config, &name, None, mode)
    })
    .await
}
