//! Commands on Pages in the window's Space: read, save, create, move,
//! delete, tasks, templates, pins, links, images and the clipboard.

use super::*;

#[tauri::command]
pub fn read_page(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<String> {
    on_space(&window, &state, &space, |s| s.read_page(&path))
}

/// Saves `text` as the Page at `path` unless it changed on disk since
/// `base`, the text the edits were made from.
#[tauri::command]
pub fn save_page(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    base: String,
    text: String,
) -> CommandResult<Saved> {
    on_space(&window, &state, &space, |s| {
        s.save_page(&path, &base, &text)
    })
}

#[tauri::command]
pub fn toggle_task(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    line: usize,
    text: String,
) -> CommandResult<ToggledTask> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| {
        s.toggle_task(&path, line, &text, today)
    })
}

#[tauri::command]
pub fn create_page(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<()> {
    on_space(&window, &state, &space, |s| s.create_page(&path))
}

#[tauri::command]
pub fn move_page(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    from: String,
    to: String,
) -> CommandResult<()> {
    on_space(&window, &state, &space, |s| s.move_page(&from, &to))
}

/// Deletes a Page, keeping a copy in the Space's cache folder; returns where.
#[tauri::command]
pub fn delete_page(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<PathBuf> {
    let now = state.clock.now();
    on_space(&window, &state, &space, |s| s.delete_page(&path, now))
}

#[tauri::command]
pub fn create_folder(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<()> {
    on_space(&window, &state, &space, |s| s.create_folder(&path))
}

/// Keeps the losing side of a conflict on `path` in the Space's cache
/// folder before it is dropped; returns the file's path.
#[tauri::command]
pub fn keep_conflict(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    text: String,
) -> CommandResult<PathBuf> {
    let now = state.clock.now();
    on_space(&window, &state, &space, |s| {
        s.keep_conflict(&path, &text, now)
    })
}

/// The grill round in a Page's text (the open Page as typed), for
/// WRITE's grill form; null when the text isn't a grill round.
#[tauri::command]
pub fn grill_round(text: String) -> Option<GrillRoundView> {
    super::grill_round(&text)
}

/// The open Cards and grill questions in a Page's text, for the status bar.
#[tauri::command]
pub fn page_counts(path: String, text: String) -> OpenCounts {
    slate_core::cards::open_counts(&path, &text)
}

#[tauri::command]
pub async fn clipboard_text() -> CommandResult<String> {
    super::clipboard_text()
}

#[tauri::command]
pub async fn set_clipboard_text(text: String) -> CommandResult<()> {
    super::set_clipboard_text(&text)
}

#[tauri::command]
pub fn templates(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<Vec<TemplateView>> {
    on_space(&window, &state, &space, |s| s.templates())
}

#[tauri::command]
pub fn create_from_template(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    template: String,
    title: String,
    path: Option<String>,
) -> CommandResult<String> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| {
        s.create_from_template(&template, &title, path, today)
    })
}

#[tauri::command]
pub fn create_template(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    name: String,
) -> CommandResult<String> {
    on_space(&window, &state, &space, |s| s.create_template(&name))
}

/// The Space's Harpoon pins, in order.
#[tauri::command]
pub fn pins(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<Vec<String>> {
    on_space(&window, &state, &space, |s| s.pins())
}

/// Pins the Page at `path` after the others (at most four); returns the pins.
#[tauri::command]
pub fn pin_page(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<Vec<String>> {
    on_space(&window, &state, &space, |s| s.pin_page(&path))
}

/// Replaces the Space's pins (reordered or some removed); returns them.
#[tauri::command]
pub fn set_pins(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    pins: Vec<String>,
) -> CommandResult<Vec<String>> {
    on_space(&window, &state, &space, |s| s.set_pins(&pins))
}

#[tauri::command]
pub fn copy_link(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<String> {
    on_space(&window, &state, &space, |s| s.copy_link(&path))
}

#[tauri::command]
pub fn for_claude(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<String> {
    let held = uncommitted(&state, &space);
    on_space(&window, &state, &space, |s| {
        s.with_uncommitted(held).for_claude(&path)
    })
}

#[tauri::command]
pub fn save_image(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    ext: String,
    data: String,
) -> CommandResult<String> {
    on_space(&window, &state, &space, |s| {
        s.save_image(&path, &ext, &data)
    })
}

#[tauri::command]
pub fn page_image(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    link: String,
) -> CommandResult<String> {
    on_space(&window, &state, &space, |s| s.page_image(&path, &link))
}

/// Opens a `slate://` link (from the preview) as a link clicked anywhere does.
#[tauri::command]
pub async fn open_link(app: tauri::AppHandle, link: String) -> CommandResult<()> {
    super::open_link(&app, &link)
}

/// Opens an http(s) or mailto link in the default browser or mail app.
#[tauri::command]
pub async fn open_external(app: tauri::AppHandle, url: String) -> CommandResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let url = external_url(&url)?;
    app.opener().open_url(url, None::<&str>).map_err(message)
}
