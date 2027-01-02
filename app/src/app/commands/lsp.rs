//! Commands behind hover and go to definition in code reviews, and Settings'
//! Language servers. A server may take seconds to answer, so what waits for
//! one has a thread of its own.

use slate_core::lsp::{CodeServers, Definition, HoverPart, Position, ServerRow};

use super::*;

/// Runs `f`, which waits for other programs, off the async commands' threads.
async fn waiting<T: Send + 'static>(
    f: impl FnOnce() -> CommandResult<T> + Send + 'static,
) -> CommandResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(message)?
}

/// Starts the language servers for the code review of the Page at `path`,
/// which this window now shows: the files they answer for, which servers are
/// missing, and whether there is a checkout to run them in.
#[tauri::command]
pub async fn open_code_servers(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    whole: bool,
) -> CommandResult<CodeServers> {
    let label = window.label().to_string();
    let turn = state.servers.turn(&label);
    state.windows.locked().space_checked(&label, &space)?;
    let (config, servers) = (state.config.clone(), state.servers.clone());
    let env = state.agent_env.clone();
    waiting(move || {
        let runner = slate_core::runner::SystemRunner::new(env.extra.clone());
        WindowSpace::new(&config, &space, None).open_code_servers(
            (&label, turn),
            &path,
            whole,
            &servers,
            &env,
            &runner,
        )
    })
    .await
}

/// This window shows no code review any more: its servers stop.
#[tauri::command]
pub fn close_code_servers(window: WebviewWindow, state: tauri::State<'_, State>) {
    state.servers.close(window.label());
}

/// What the language server says at a place of the file at `path` as it is at
/// the review's last commit: `line` from 1, `column` from 0 in UTF-16 units.
/// The file is one of the open review's, or was opened from it by
/// [`code_definition`], else there is nothing.
#[tauri::command]
pub async fn code_hover(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    path: String,
    line: u32,
    column: u32,
) -> CommandResult<Vec<HoverPart>> {
    let label = window.label().to_string();
    let servers = state.servers.clone();
    waiting(move || {
        servers
            .hover(&label, &path, Position { line, column })
            .map_err(message)
    })
    .await
}

/// Where the symbol at that place is defined, with the text of its file as it
/// is at the review's last commit. Only ever a file of the repository.
#[tauri::command]
pub async fn code_definition(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    path: String,
    line: u32,
    column: u32,
) -> CommandResult<Definition> {
    let label = window.label().to_string();
    let (servers, env) = (state.servers.clone(), state.agent_env.clone());
    waiting(move || {
        let runner = slate_core::runner::SystemRunner::new(env.extra.clone());
        servers
            .definition(&label, &path, Position { line, column }, &runner)
            .map_err(message)
    })
    .await
}

/// Settings → Agents → Language servers: what slate knows and has found.
#[tauri::command]
pub async fn language_servers(state: tauri::State<'_, State>) -> CommandResult<Vec<ServerRow>> {
    super::language_servers(&state.config, &state.agent_env)
}
