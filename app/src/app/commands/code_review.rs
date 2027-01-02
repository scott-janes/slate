//! Commands behind REVIEW's code reviews. Those that read every card, or run
//! git on a project's repository, run off the main thread and hold no lock a
//! window's other commands wait on; those that write its own Page wait for the
//! disk in their turn, as any Page's do.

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

/// What changed in the code of the Page at `path`: since the user's last
/// round, when there was one, else (or asked for) the `whole` change.
#[tauri::command]
pub async fn code_review(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    whole: bool,
) -> CommandResult<CodeReview> {
    state
        .windows
        .locked()
        .space_checked(window.label(), &space)?;
    let runner = slate_core::runner::SystemRunner::new(state.agent_env.extra.clone());
    WindowSpace::new(&state.config, &space, None).code_review(&path, whole, &runner)
}

/// The commits of that change, oldest first, and the one each comment (and
/// the line `held`) belongs to.
#[tauri::command]
pub async fn code_review_commits(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    whole: bool,
    held: Option<Held>,
) -> CommandResult<ReviewCommits> {
    state
        .windows
        .locked()
        .space_checked(window.label(), &space)?;
    let runner = slate_core::runner::SystemRunner::new(state.agent_env.extra.clone());
    WindowSpace::new(&state.config, &space, None).code_review_commits(
        &path,
        whole,
        held.as_ref(),
        &runner,
    )
}

/// What the commit `sha` changed: one of [`code_review_commits`], else
/// refused.
#[tauri::command]
pub async fn code_review_commit(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    whole: bool,
    sha: String,
) -> CommandResult<CodeDiff> {
    state
        .windows
        .locked()
        .space_checked(window.label(), &space)?;
    let runner = slate_core::runner::SystemRunner::new(state.agent_env.extra.clone());
    WindowSpace::new(&state.config, &space, None).code_review_commit(&path, whole, &sha, &runner)
}

/// The comments and viewed files of the code review of the Page at `path`,
/// without reading git.
#[tauri::command]
pub fn code_review_page(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<ReviewPage> {
    on_space(&window, &state, &space, |s| s.code_review_page(&path))
}

/// Comments, replies, resolves or ticks a file as viewed in the code review
/// of the Page at `path`; returns its comments and viewed files after.
#[tauri::command(async)]
pub fn edit_code_review(
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    edit: ReviewEdit,
) -> CommandResult<ReviewPage> {
    let today = state.clock.today();
    on_space_writing(&state, &space, |s| s.edit_code_review(&path, &edit, today))
}

/// Approves the code of the Page at `path`, which goes to Done; returns its
/// card after. Refused when there is more to see than `seen`. The worktrees
/// slate made for the review go in the background.
#[tauri::command(async)]
pub fn approve_code_review(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    seen: Seen,
) -> CommandResult<PageCard> {
    let today = state.clock.today();
    let card = on_space_writing(&state, &space, |s| {
        s.approve_code_review(&path, &seen, today)
    })?;
    super::sweep::review_approved(window.app_handle(), space, path);
    Ok(card)
}

/// Sends the code of the Page at `path` back to the agent that built it: the
/// comments and note are saved, the Page goes to Doing, and the agent's
/// session is resumed, or what to paste into it comes back.
#[tauri::command]
pub async fn request_code_changes(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    asked: Asked,
) -> CommandResult<ChangesSent> {
    let today = state.clock.today();
    let sent = on_space_starting(&window, &state, &space, |s| {
        let live = state.agents.live_sessions();
        claiming(s, &state).request_code_changes(
            &path,
            &asked,
            today,
            &state.agent_env,
            &live,
            &|run| state.agents.run(run),
        )
    })?;
    say_claim(&window, &space, sent.claim.clone());
    Ok(sent)
}

/// Whether another model is writing the tour of the code review of the Page at
/// `path`, and why the last one it was asked for isn't there.
#[tauri::command]
pub fn code_tour(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<TourView> {
    on_space(&window, &state, &space, |s| {
        s.code_tour(&path, &state.tours)
    })
}

/// **Write the tour**: asks the model that is set for it, in the background.
#[tauri::command]
pub fn write_code_tour(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<()> {
    let head = on_space(&window, &state, &space, |s| s.review_head(&path))?;
    super::write_tour_soon(window.app_handle(), space, path, head);
    Ok(())
}
