//! Commands behind BOARD and TODAY: the Board, plans, Cards, grill
//! rounds, todos, the pipeline and stack, repo status and INSIGHTS.

use super::*;

#[tauri::command]
pub fn board(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    filter: BoardFilter,
) -> CommandResult<PageBoard> {
    let today = state.clock.today();
    let held = uncommitted(&state, &space);
    on_space(&window, &state, &space, |s| {
        s.with_uncommitted(held).board(&filter, today)
    })
}

#[tauri::command]
pub fn set_page(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    edit: PageEdit,
) -> CommandResult<PageCard> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| s.set_page(&path, &edit, today))
}

/// WRITE's type pill.
#[tauri::command]
pub fn set_page_type(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    kind: String,
) -> CommandResult<()> {
    on_space(&window, &state, &space, |s| s.set_page_type(&path, &kind))
}

/// WRITE's stage pill.
#[tauri::command]
pub fn set_page_stage(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    stage: String,
) -> CommandResult<()> {
    on_space(&window, &state, &space, |s| s.set_page_stage(&path, &stage))
}

#[tauri::command]
pub fn approve_spec(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<PageCard> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| s.approve_spec(&path, today))
}

#[tauri::command]
pub fn add_card(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    title: String,
) -> CommandResult<String> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| s.add_page_card(&title, today))
}

/// A plan's pipeline: its stages, idea to done.
#[tauri::command]
pub fn plan_pipeline(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<Pipeline> {
    on_space(&window, &state, &space, |s| s.pipeline(&path))
}

/// A plan's tickets in stack (`blocked_by`) order.
#[tauri::command]
pub fn plan_stack(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<Vec<StackTicket>> {
    on_space(&window, &state, &space, |s| s.stack(&path))
}

/// A ticket's repo status (git, and gh for its PR), off the main
/// thread and kept a short while; `refresh` reads every ticket again.
#[tauri::command]
pub async fn repo_status(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    refresh: Option<bool>,
) -> CommandResult<Option<RepoStatus>> {
    state
        .windows
        .locked()
        .space_checked(window.label(), &space)?;
    if refresh == Some(true) {
        state.repo_status.clear();
    }
    let home = state.config.home().to_path_buf();
    with_space(&state.config, &space, |s| {
        state
            .repo_status
            .get(s, &path, &home, std::time::Instant::now())
    })
}

/// The plans tree, each plan saying whether it is still on the Board with
/// Done window `done` (BOARD's sidebar lists the others apart).
#[tauri::command]
pub fn plans(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    done: Option<DoneWindow>,
) -> CommandResult<Vec<Plan>> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| {
        s.plans_on_board(done.unwrap_or_default(), today)
    })
}

#[tauri::command]
pub fn no_project(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<Vec<Unfiled>> {
    on_space(&window, &state, &space, |s| s.unfiled())
}

#[tauri::command]
pub fn projects(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<Vec<Project>> {
    on_space(&window, &state, &space, |s| s.projects())
}

#[tauri::command]
pub fn file_plan(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    plan: String,
    project: String,
) -> CommandResult<String> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| {
        s.file_plan(&plan, &project, today)
    })
}

#[tauri::command]
pub fn recent_pages(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    limit: usize,
) -> CommandResult<Vec<RecentPage>> {
    on_space(&window, &state, &space, |s| s.recent_pages(limit))
}

#[tauri::command]
pub fn set_task(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    id: String,
    edit: CardEdit,
) -> CommandResult<Card> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| s.set_card(&id, &edit, today))
}

#[tauri::command]
pub fn grill_questions(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<Vec<Question>> {
    on_space(&window, &state, &space, |s| s.grill_questions(&path))
}

#[tauri::command]
pub fn answer_grill(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    question: String,
    answer: Option<String>,
) -> CommandResult<Vec<Question>> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| {
        s.answer_grill(&path, &question, answer.as_deref(), today)
    })
}

#[tauri::command]
pub fn reopen_grill(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    question: String,
) -> CommandResult<Vec<Question>> {
    on_space(&window, &state, &space, |s| {
        s.reopen_grill(&path, &question)
    })
}

#[tauri::command]
pub fn rephrase_grill(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
    question: String,
) -> CommandResult<Vec<Question>> {
    on_space(&window, &state, &space, |s| {
        s.rephrase_grill(&path, &question)
    })
}

#[tauri::command]
pub fn add_task(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    title: String,
) -> CommandResult<String> {
    on_space(&window, &state, &space, |s| s.add_card(&title))
}

#[tauri::command]
pub fn add_todo(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    title: String,
) -> CommandResult<String> {
    on_space(&window, &state, &space, |s| s.add_todo(&title))
}

#[tauri::command]
pub fn push_todo(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    id: String,
) -> CommandResult<Card> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| s.push_todo(&id, today))
}

#[tauri::command]
pub fn make_plan(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    id: String,
) -> CommandResult<String> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| s.make_plan(&id, today))
}

#[tauri::command]
pub fn delete_todo(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    id: String,
) -> CommandResult<()> {
    on_space(&window, &state, &space, |s| s.delete_todo(&id))
}

#[tauri::command]
pub fn add_ticket(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    plan: String,
    title: String,
) -> CommandResult<String> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| {
        s.add_ticket(&plan, &title, today)
    })
}

#[tauri::command]
pub fn add_grill_round(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    plan: String,
) -> CommandResult<String> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| s.add_grill_round(&plan, today))
}

#[tauri::command]
pub fn cycle_state(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
    path: String,
) -> CommandResult<String> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| s.cycle_state(&path, today))
}

/// Today's date from the app's clock (`SLATE_TODAY` fixes it), `YYYY-MM-DD`.
#[tauri::command]
pub fn today_date(state: tauri::State<'_, State>) -> String {
    state.clock.today().to_string()
}

/// Every Space's todos (not only this window's).
#[tauri::command]
pub fn todos(state: tauri::State<'_, State>) -> CommandResult<Vec<TodoList>> {
    super::todos(&state.config, state.clock.today())
}

/// INSIGHTS' numbers over every Space (or `space`) for the last `days`
/// days; git runs off the main thread.
#[tauri::command]
pub async fn insights(
    state: tauri::State<'_, State>,
    days: u32,
    space: Option<String>,
) -> CommandResult<Insights> {
    super::insights(&state.config, days, space, state.clock.today())
}

/// `SPC t w`: this week's review page in the window's Space, written
/// once (never over one that is there).
#[tauri::command]
pub fn weekly_review(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    space: String,
) -> CommandResult<WeeklyReview> {
    let today = state.clock.today();
    on_space(&window, &state, &space, |s| s.weekly_review(today))
}

/// Today across every Space (not only this window's).
#[tauri::command]
pub fn today(state: tauri::State<'_, State>) -> CommandResult<Vec<SpaceToday>> {
    super::today_guarded(&state.config, state.clock.today())
}
