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
    let view = super::save_settings(&state.config, state.fonts(), settings)?;
    super::register_capture_shortcut(&app, &view.settings);
    Ok(view)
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
    let watchers = state.watchers.lock().unwrap();
    super::capture(&state.config, &watchers, &capture, state.clock.today())
}
