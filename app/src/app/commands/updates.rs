//! Commands behind Settings → Updates and the notice of a newer slate.

use super::*;
use crate::app::updates::{self, UpdateView};

/// The version running, and a newer one if one was found.
#[tauri::command]
pub fn update_view(state: tauri::State<'_, State>) -> UpdateView {
    state.updates.view()
}

/// Check for updates.
#[tauri::command]
pub async fn check_for_updates(app: tauri::AppHandle) -> CommandResult<UpdateView> {
    updates::check(&app).await
}

/// Restart to update: what the restart would close, if anything (and
/// nothing is done, unless `anyway`).
#[tauri::command]
pub async fn install_update(app: tauri::AppHandle, anyway: bool) -> CommandResult<Option<String>> {
    updates::install(&app, anyway).await
}

/// A window's answer to `save-pages`: `unsaved` is a Page it couldn't save.
#[tauri::command]
pub fn pages_saved(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    asking: u64,
    unsaved: Option<String>,
) {
    state.updates.answer(window.label(), asking, unsaved);
}
