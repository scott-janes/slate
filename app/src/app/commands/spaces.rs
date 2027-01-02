//! Commands for a window's Space: show, open, switch, create, add, and
//! the window's open Page, app mode and Board density (the session).

use super::*;

#[tauri::command]
pub fn space(window: WebviewWindow, state: tauri::State<'_, State>) -> CommandResult<SpaceView> {
    let (name, page, mode) = {
        let windows = state.windows.locked();
        let name = windows.space_of(window.label()).map(str::to_string);
        let page = windows.page_of(window.label()).map(str::to_string);
        (name, page, windows.mode_of(window.label()))
    };
    let name = name.ok_or_else(|| format!("window `{}` has no Space", window.label()))?;
    super::space(&state.config, &name, page.as_deref(), mode)
}

#[tauri::command]
pub fn spaces(state: tauri::State<'_, State>) -> CommandResult<Vec<SpaceInfo>> {
    super::spaces(&state.config)
}

/// Opens the Space `name` in its own window: the one already showing
/// it comes forward, otherwise a new window opens.
#[tauri::command]
pub async fn open_space(app: tauri::AppHandle, name: String) -> CommandResult<()> {
    let state = app.state::<State>();
    with_space(&state.config, &name, |_| Ok(()))?;
    let showing = state.windows.locked().showing(&name).map(str::to_string);
    match showing.and_then(|label| app.get_webview_window(&label)) {
        Some(window) => window.set_focus().map_err(message)?,
        None => open_window(&app, &name, None, None)?,
    }
    state.save_session();
    Ok(())
}

/// Shows the Space `name` in this window. If
/// another window shows it already, that one comes forward instead and
/// this returns `None`.
#[tauri::command]
pub async fn switch_space(
    window: WebviewWindow,
    app: tauri::AppHandle,
    name: String,
) -> CommandResult<Option<SpaceView>> {
    let state = app.state::<State>();
    let label = window.label().to_string();
    with_space(&state.config, &name, |_| Ok(()))?;
    // Checked and switched under one lock, so two windows can't both
    // switch to the Space.
    let elsewhere = state.windows.locked().switch(&label, &name);
    if let Some(other) = elsewhere.and_then(|l| app.get_webview_window(&l)) {
        other.set_focus().map_err(message)?;
        return Ok(None);
    }
    state.servers.close(&label);
    let _ = window.set_title(&title(&name));
    sync_watchers(&app);
    state.save_session();
    let mode = state.windows.locked().mode_of(&label);
    super::space(&state.config, &name, None, mode).map(Some)
}

/// Creates this window's Space folder and `git init`s it, then watches it.
#[tauri::command]
pub async fn create_space(
    window: WebviewWindow,
    app: tauri::AppHandle,
) -> CommandResult<SpaceView> {
    let state = app.state::<State>();
    let name = state.space_of(window.label())?;
    super::create_space(&state.config, &name)?;
    sync_watchers(&app);
    let mode = state.windows.locked().mode_of(window.label());
    super::space(&state.config, &name, None, mode)
}

/// Clones the remote `url` as this window's missing Space folder, then
/// watches it.
#[tauri::command]
pub async fn clone_missing_space(
    window: WebviewWindow,
    app: tauri::AppHandle,
    url: String,
) -> CommandResult<SpaceView> {
    let state = app.state::<State>();
    let name = state.space_of(window.label())?;
    super::clone_missing_space(&state.config, &name, &url)?;
    sync_watchers(&app);
    let mode = state.windows.locked().mode_of(window.label());
    super::space(&state.config, &name, None, mode)
}

#[tauri::command(async)]
pub fn add_space(
    app: tauri::AppHandle,
    state: tauri::State<'_, State>,
    name: String,
    path: String,
) -> CommandResult<Vec<SpaceInfo>> {
    let added = super::writes::writing(&state, || super::add_space(&state.config, &name, &path))?;
    sync_watchers(&app);
    Ok(added)
}

#[tauri::command(async)]
pub fn set_mcp_access(
    state: tauri::State<'_, State>,
    name: String,
    access: McpAccess,
) -> CommandResult<Vec<SpaceInfo>> {
    super::writes::writing(&state, || {
        super::set_mcp_access(&state.config, &name, access)
    })
}

/// Asks for a folder with the system dialog titled `title` ("Add a folder
/// as a Space", "Choose the repo for <project>"); `None` if cancelled.
#[tauri::command]
pub async fn pick_folder(window: WebviewWindow, title: String) -> CommandResult<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let picked = window
        .dialog()
        .file()
        .set_parent(&window)
        .set_title(title)
        .blocking_pick_folder();
    picked
        .map(|p| p.into_path().map(|p| p.display().to_string()))
        .transpose()
        .map_err(message)
}

/// Records the Page open in this window, for the session.
#[tauri::command]
pub fn set_open_page(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    path: Option<String>,
) -> CommandResult<()> {
    state.windows.locked().set_page(window.label(), path);
    state.save_session();
    Ok(())
}

/// This window's Board density, from the session.
#[tauri::command]
pub fn board_density(window: WebviewWindow, state: tauri::State<'_, State>) -> Density {
    state.windows.locked().density_of(window.label())
}

/// Records this window's Board density, for the session.
#[tauri::command]
pub fn set_board_density(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    density: Density,
) -> CommandResult<()> {
    state.windows.locked().set_density(window.label(), density);
    state.save_session();
    Ok(())
}

/// Records this window's app mode, for the session.
#[tauri::command]
pub fn set_mode(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    mode: AppMode,
) -> CommandResult<()> {
    state.windows.locked().set_mode(window.label(), mode);
    state.save_session();
    Ok(())
}
