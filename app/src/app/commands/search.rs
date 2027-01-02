//! Commands behind backlinks, full-text and semantic search.

use super::*;

/// The Pages linking to the Page at `path`.
#[tauri::command]
pub fn backlinks(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<Vec<Backlink>> {
    let windows = state.windows.locked();
    let space = windows.space_checked(window.label(), &space)?;
    state.links.backlinks(&state.config, space, &path)
}

/// The other Pages naming the Page at `path`'s title without linking it.
#[tauri::command]
pub async fn unlinked_mentions(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<UnlinkedMentions> {
    let space = {
        let windows = state.windows.locked();
        windows.space_checked(window.label(), &space)?.to_string()
    };
    state.search.unlinked_mentions(&state.config, &space, &path)
}

/// "link it": one unlinked mention becomes a wiki link to the Page at `target`.
#[tauri::command(async)]
pub fn link_mention(
    state: tauri::State<'_, State>,
    space: String,
    mention: Mention,
    target: String,
) -> CommandResult<()> {
    on_space_writing(&state, &space, |s| s.link_mention(&mention, &target))
}

/// Whether a search of the Space would wait for its full-text index
/// (`semantic`: its vectors) to be built or caught up, so the picker can
/// say "Indexing…". Never waits itself.
#[tauri::command]
pub fn search_indexing(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    semantic: bool,
) -> CommandResult<bool> {
    let space = {
        let windows = state.windows.locked();
        windows.space_checked(window.label(), &space)?.to_string()
    };
    Ok(if semantic {
        state.semantic.indexing(&state.config, &space)
    } else {
        state.search.indexing(&space)
    })
}

/// Full-text search of the Space's Pages (see slate-core `search`).
#[tauri::command]
pub async fn search(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    query: String,
    limit: Option<usize>,
) -> CommandResult<SearchResults> {
    let space = {
        let windows = state.windows.locked();
        windows.space_checked(window.label(), &space)?.to_string()
    };
    state
        .search
        .search(&state.config, &space, &query, limit.unwrap_or(50).min(200))
}

/// Semantic search of the Space's Pages (see slate-core `semantic`);
/// an error while it is off.
#[tauri::command]
pub async fn semantic_search(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    query: String,
    limit: Option<usize>,
) -> CommandResult<SearchResults> {
    let space = {
        let windows = state.windows.locked();
        windows.space_checked(window.label(), &space)?.to_string()
    };
    state
        .semantic
        .search(&state.config, &space, &query, limit.unwrap_or(50).min(200))
}

/// The Pages most like the Page at `path` ("Similar pages").
#[tauri::command]
pub async fn similar_pages(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    limit: Option<usize>,
) -> CommandResult<SearchResults> {
    let space = {
        let windows = state.windows.locked();
        windows.space_checked(window.label(), &space)?.to_string()
    };
    state
        .semantic
        .similar(&state.config, &space, &path, limit.unwrap_or(20).min(100))
}

/// Whether semantic search is on, and the model's size and download.
#[tauri::command]
pub fn semantic_status(state: tauri::State<'_, State>) -> crate::semantic::SemanticStatus {
    state.semantic.status(&state.config)
}

/// Turns semantic search on, downloading the model first if needed
/// (`semantic-progress` events to every window: `[bytes, of]`), then
/// builds the watched Spaces' vectors in the background.
#[tauri::command]
pub async fn enable_semantic(
    app: tauri::AppHandle,
) -> CommandResult<crate::semantic::SemanticStatus> {
    // The download and the first embedding take a while: off the async runtime.
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::{Emitter, Manager};
        let state = app.state::<State>();
        let status = state.semantic.enable(&state.config, &|got, of| {
            let _ = app.emit(SEMANTIC_PROGRESS_EVENT, (got, of));
        })?;
        let watched: Vec<String> = state
            .watchers
            .locked()
            .watched()
            .into_iter()
            .map(str::to_string)
            .collect();
        for name in watched {
            if let Err(e) = state.semantic.warm(&state.config, &name) {
                eprintln!("slate: semantic index of `{name}` not built: {e}");
            }
        }
        Ok(status)
    })
    .await
    .map_err(message)?
}

/// Turns semantic search off (the model stays in the cache).
#[tauri::command(async)]
pub fn disable_semantic(
    state: tauri::State<'_, State>,
) -> CommandResult<crate::semantic::SemanticStatus> {
    super::writes::writing(&state, || state.semantic.disable(&state.config))
}

/// Every embedder model, with its size, download state and which one is
/// active (Settings → Search's model list).
#[tauri::command]
pub fn semantic_model_list(
    state: tauri::State<'_, State>,
) -> Vec<crate::semantic::SemanticModelRow> {
    state.semantic.model_rows(&state.config)
}

/// Downloads an embedder model into the cache (`semantic-progress`
/// events to every window: `[bytes, of]`), like turning semantic search
/// on does. Nothing is saved: `[semantic] model` picks which runs.
#[tauri::command]
pub async fn semantic_model_download(
    app: tauri::AppHandle,
    id: String,
) -> CommandResult<crate::semantic::SemanticStatus> {
    // The download takes a while: off the async runtime.
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::{Emitter, Manager};
        let state = app.state::<State>();
        state
            .semantic
            .download_model(&state.config, &id, &|got, of| {
                let _ = app.emit(SEMANTIC_PROGRESS_EVENT, (got, of));
            })
    })
    .await
    .map_err(message)?
}

/// Deletes an embedder model's files from the cache; the model semantic
/// search uses is refused (its error is the toast).
#[tauri::command(async)]
pub fn semantic_model_delete(
    state: tauri::State<'_, State>,
    id: String,
) -> CommandResult<crate::semantic::SemanticStatus> {
    super::writes::writing(&state, || state.semantic.delete_model(&state.config, &id))
}
