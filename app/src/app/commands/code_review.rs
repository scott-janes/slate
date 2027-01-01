//! Commands behind REVIEW's code reviews. They read every card, or run git
//! on a project's repository, so they run off the main thread and hold no
//! lock a window's other commands wait on.

use super::*;

/// The Pages waiting for a code review.
#[tauri::command]
pub async fn code_reviews(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<Vec<CodeEntry>> {
    state
        .windows
        .locked()
        .space_checked(window.label(), &space)?;
    WindowSpace::new(&state.config, &space, None).code_reviews()
}

/// What changed in the code of the Page at `path`.
#[tauri::command]
pub async fn code_review(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<CodeReview> {
    state
        .windows
        .locked()
        .space_checked(window.label(), &space)?;
    let runner = slate_core::runner::SystemRunner::new(state.agent_env.extra.clone());
    WindowSpace::new(&state.config, &space, None).code_review(&path, &runner)
}
