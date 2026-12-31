//! Commands behind the history (git) and REVIEW.

use super::*;

/// This window's Space's git branch and uncommitted Pages, for the status bar.
#[tauri::command]
pub async fn git_state(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
) -> CommandResult<Option<GitState>> {
    let space = state.space_of(window.label())?;
    WindowSpace::new(&state.config, &space, None).git_state()
}

/// Whether the Space is a repository, has a remote, and is auto-committed.
#[tauri::command]
pub fn history_info(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<HistoryInfo> {
    on_space(&window, &state, &space, |s| s.history_info())
}

/// `git init` in a Space that isn't a repository yet.
#[tauri::command]
pub fn git_init(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<()> {
    on_space(&window, &state, &space, |s| s.git_init())
}

/// Pushes the Space's branch (off the main thread: it can take a while).
#[tauri::command]
pub async fn push(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<()> {
    state
        .windows
        .locked()
        .space_checked(window.label(), &space)?;
    with_space(&state.config, &space, |s| s.push().map_err(message))
}

/// Sync: fast-forward pull, then push (off the main thread, like `push`).
#[tauri::command]
pub async fn sync(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<SyncOutcome> {
    state
        .windows
        .locked()
        .space_checked(window.label(), &space)?;
    let watchers = state.watchers.locked();
    WindowSpace::new(&state.config, &space, watchers.get(&space)).sync()
}

/// The Space's remote URL, for Settings' Sync row (null: no remote).
/// Settings names the Space itself (like `set_mcp_access`), so this works
/// for any configured Space, not just the window's own.
#[tauri::command]
pub fn space_remote(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<Option<String>> {
    let _ = window;
    WindowSpace::new(&state.config, &space, None).remote()
}

/// Points the Space's remote at `url` (creating it when there is none).
#[tauri::command]
pub fn set_space_remote(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    url: String,
) -> CommandResult<()> {
    let _ = window;
    WindowSpace::new(&state.config, &space, None).set_remote(&url)
}

/// Is `url` reachable (`git ls-remote`)? Ok is a toast, Err an error one.
#[tauri::command]
pub fn test_space_remote(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    url: String,
) -> CommandResult<()> {
    let _ = window;
    WindowSpace::new(&state.config, &space, None).test_remote(&url)
}

/// Clones `url` into `folder` and adds it as the Space `name`
/// (off the main thread: a clone can take a while).
#[tauri::command]
pub async fn clone_space(
    app: tauri::AppHandle,
    name: String,
    folder: String,
    url: String,
) -> CommandResult<Vec<SpaceInfo>> {
    let state = app.state::<State>();
    let folder = std::path::PathBuf::from(folder);
    let added = super::clone_space(&state.config, &name, &folder, &url)?;
    sync_watchers(&app);
    Ok(added)
}

#[tauri::command]
pub fn page_history(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<Vec<Commit>> {
    on_space(&window, &state, &space, |s| s.page_history(&path))
}

#[tauri::command]
pub fn space_history(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<Vec<LogEntry>> {
    on_space(&window, &state, &space, |s| s.space_history())
}

#[tauri::command]
pub fn commit_diff(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    hash: String,
) -> CommandResult<CommitDiff> {
    on_space(&window, &state, &space, |s| s.commit_diff(&path, &hash))
}

#[tauri::command]
pub fn page_head(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<Option<String>> {
    on_space(&window, &state, &space, |s| s.page_head(&path))
}

#[tauri::command]
pub fn page_blame(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<Vec<LineBlame>> {
    on_space(&window, &state, &space, |s| s.page_blame(&path))
}

#[tauri::command]
pub fn restore_page(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    hash: String,
) -> CommandResult<Commit> {
    on_space(&window, &state, &space, |s| s.restore_page(&path, &hash))
}

#[tauri::command]
pub fn review_list(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<Vec<ReviewEntry>> {
    let held = uncommitted(&state, &space);
    let now = slate_core::presence::now_seconds();
    on_space(&window, &state, &space, |s| s.review_list(now, &held))
}

/// Conflict Compare: the one line diff (slate-core `diff::diff`) of the
/// disk's text (`old`) against the editor's (`new`). Reads and writes nothing.
#[tauri::command]
pub fn diff_texts(old: String, new: String) -> Vec<slate_core::diff::Hunk> {
    slate_core::diff::diff(&old, &new)
}

#[tauri::command]
pub fn review_diff(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<ReviewDiff> {
    let held = uncommitted(&state, &space);
    let now = slate_core::presence::now_seconds();
    on_space(&window, &state, &space, |s| {
        s.review_diff(&path, now, &held)
    })
}

/// `ga` on hunk `hunk` (0-based), or `gA` the file (`hunk` null).
#[tauri::command]
pub fn review_accept(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    hunk: Option<usize>,
) -> CommandResult<ReviewDiff> {
    let held = uncommitted(&state, &space);
    let now = slate_core::presence::now_seconds();
    on_space(&window, &state, &space, |s| {
        s.review_accept(&path, hunk, now, &held)
    })
}

/// `gr` on hunk `hunk` (0-based), or the whole file (`hunk` null), of
/// the change shown when the Page read `reviewed`.
#[tauri::command]
pub fn review_revert(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    hunk: Option<usize>,
    reviewed: String,
) -> CommandResult<ReviewDiff> {
    let held = uncommitted(&state, &space);
    let now = slate_core::presence::now_seconds();
    on_space(&window, &state, &space, |s| {
        s.review_revert(&path, &reviewed, hunk, now, &held)
    })
}
