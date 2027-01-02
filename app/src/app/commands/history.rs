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
pub async fn history_info(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<HistoryInfo> {
    state
        .windows
        .locked()
        .space_checked(window.label(), &space)?;
    WindowSpace::new(&state.config, &space, None).history_info()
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

/// Pushes the Space's branch, what waits to be committed included (off the
/// main thread: it can take a while).
#[tauri::command]
pub async fn push(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<()> {
    state
        .windows
        .locked()
        .space_checked(window.label(), &space)?;
    use tauri::Emitter;
    commit_waiting(&state, &space)?;
    let pushed = with_space(&state.config, &space, |s| s.push().map_err(message));
    let _ = app.emit(HISTORY_EVENT, &space);
    pushed
}

/// Commits what waits in `space`, for the push or sync asked for.
fn commit_waiting(state: &State, space: &str) -> CommandResult<()> {
    let watcher = state.watchers.locked().share(space);
    super::super::sync::commit_waiting(&state.config, &state.history, watcher.as_deref(), space)
}

/// Sync: commits what waits, pulls, then pushes. This and the commands below run off
/// the main thread and hold no lock a window's other commands wait on, since
/// a remote can take its time. Settings names the Space (like
/// `set_mcp_access`), so they work for any Space, not just the window's.
#[tauri::command]
pub async fn sync(
    app: tauri::AppHandle,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<slate_core::history::SyncOutcome> {
    use tauri::Emitter;
    let synced =
        commit_waiting(&state, &space).and_then(|()| state.syncs.sync(&state.config, &space));
    // Refused or not, the counts may have moved: the badge reads them again.
    let _ = app.emit(HISTORY_EVENT, &space);
    synced
}

/// The Space's remote URL, for Settings' Sync row (null: no remote).
#[tauri::command]
pub async fn space_remote(
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<Option<String>> {
    with_space(&state.config, &space, |s| Ok(s.remote()))
}

/// Points the Space's remote at `url` (creating it when there is none).
#[tauri::command]
pub async fn set_space_remote(
    app: tauri::AppHandle,
    state: tauri::State<'_, State>,
    space: String,
    url: String,
) -> CommandResult<()> {
    use tauri::Emitter;
    with_space(&state.config, &space, |s| {
        s.set_remote(&url).map_err(message)
    })?;
    state.reviewed.locked().insert(space.clone());
    let _ = app.emit(HISTORY_EVENT, &space);
    Ok(())
}

/// Is `url` reachable (`git ls-remote`)? Ok is a toast, Err an error one.
#[tauri::command]
pub async fn test_space_remote(
    state: tauri::State<'_, State>,
    space: String,
    url: String,
) -> CommandResult<()> {
    with_space(&state.config, &space, |s| {
        s.test_remote(&url).map_err(message)
    })
}

/// The Space's projects, and which stay on this computer.
#[tauri::command]
pub async fn project_privacy(
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<Vec<slate_core::history::ProjectPrivacy>> {
    with_space(&state.config, &space, |s| {
        s.project_privacy().map_err(message)
    })
}

/// Keeps a project on this computer, or shares it again.
#[tauri::command]
pub async fn set_project_private(
    app: tauri::AppHandle,
    state: tauri::State<'_, State>,
    space: String,
    project: String,
    on: bool,
) -> CommandResult<Vec<slate_core::history::ProjectPrivacy>> {
    use tauri::Emitter;
    let done = super::set_project_private(&state.config, &state.syncs, &space, &project, on);
    let _ = app.emit(HISTORY_EVENT, &space);
    done
}

/// Clones `url` into `folder` and adds it as the Space `name`.
#[tauri::command]
pub async fn clone_space(
    app: tauri::AppHandle,
    name: String,
    folder: String,
    url: String,
) -> CommandResult<Vec<SpaceInfo>> {
    let state = app.state::<State>();
    let added = super::clone_space(&state.config, &name, std::path::Path::new(&folder), &url)?;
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

#[tauri::command(async)]
pub fn restore_page(
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    hash: String,
) -> CommandResult<Commit> {
    on_space_writing(&state, &space, |s| s.restore_page(&path, &hash))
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
#[tauri::command(async)]
pub fn review_accept(
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    hunk: Option<usize>,
) -> CommandResult<ReviewDiff> {
    let held = uncommitted(&state, &space);
    let now = slate_core::presence::now_seconds();
    let left = on_space_writing(&state, &space, |s| s.review_accept(&path, hunk, now, &held))?;
    state.reviewed.locked().insert(space);
    Ok(left)
}

/// `gr` on hunk `hunk` (0-based), or the whole file (`hunk` null), of
/// the change shown when the Page read `reviewed`.
#[tauri::command(async)]
pub fn review_revert(
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    hunk: Option<usize>,
    reviewed: String,
) -> CommandResult<ReviewDiff> {
    let held = uncommitted(&state, &space);
    let now = slate_core::presence::now_seconds();
    let left = on_space_writing(&state, &space, |s| {
        s.review_revert(&path, &reviewed, hunk, now, &held)
    })?;
    state.reviewed.locked().insert(space);
    Ok(left)
}
