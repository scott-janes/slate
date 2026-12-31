//! Commands behind Settings and quick capture.

use super::*;

#[tauri::command]
pub fn settings(state: tauri::State<'_, State>) -> CommandResult<SettingsView> {
    super::settings(&state.config, state.fonts())
}

#[tauri::command]
pub fn save_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, State>,
    settings: Settings,
) -> CommandResult<SettingsView> {
    let before = state.config.load_settings().ok();
    let view = super::save_settings(&state.config, state.fonts(), settings)?;
    super::register_capture_shortcut(&app, &view.settings);
    // Another embedder model: forget the loaded one and the vectors, so
    // the next search loads the new model and re-embeds every Page.
    if before.map(|s| s.semantic.model) != Some(view.settings.semantic.model.clone()) {
        state.semantic.reset();
    }
    Ok(view)
}

/// Whether slate was started by `slate capture`: true once, for the first
/// window that asks.
#[tauri::command]
pub fn take_capture(state: tauri::State<'_, State>) -> bool {
    state.capture_asked.swap(false, Ordering::SeqCst)
}

/// Where quick capture would save `capture` (the default Space).
#[tauri::command]
pub fn capture_target(
    state: tauri::State<'_, State>,
    capture: Capture,
) -> CommandResult<super::CaptureTarget> {
    super::capture_target(&state.config, &capture)
}

/// Saves `capture` into the default Space; returns where it went.
#[tauri::command]
pub fn capture(
    state: tauri::State<'_, State>,
    capture: Capture,
) -> CommandResult<super::CaptureTarget> {
    let watchers = state.watchers.locked();
    super::capture(&state.config, &watchers, &capture, state.clock.today())
}
