//! Starting the app: the windows to open (`startup_windows`), the
//! plugins, the background threads (idle agents, auto-commit), deep links
//! and the command list (`run`).

use super::*;

/// The windows to open on start: the last session's or the startup Space
/// (see `slate_core::session::startup_windows`). With a broken config, one
/// window on whatever Space the config falls back to, which shows the error.
pub(super) fn startup_windows(config: &SpacesConfig) -> Vec<SessionWindow> {
    let Ok(spaces) = config.load() else {
        return vec![SessionWindow {
            space: String::new(),
            page: None,
            mode: None,
            density: None,
        }];
    };
    let startup = config.load_settings().unwrap_or_default().startup;
    let last = config.load_session().unwrap_or_else(|e| {
        eprintln!("slate: starting a new session: {e}");
        Session::default()
    });
    slate_core::session::startup_windows(&spaces, &startup, &last)
}

/// Puts `slate` in `~/.local/bin` for a slate nothing else put on the `PATH`
/// (`slate_core::launcher`). Not a development build's.
fn install_launcher(home: &std::path::Path) {
    use slate_core::{launcher, platform::Os};
    if cfg!(debug_assertions) {
        return;
    }
    let appimage = std::env::var_os("APPIMAGE")
        .filter(|i| !i.is_empty())
        .map(PathBuf::from);
    let target = std::env::current_exe()
        .ok()
        .and_then(|exe| launcher::target(Os::HERE, &exe, appimage.as_deref()));
    if let Some(target) = target
        && let Err(e) = launcher::install(Os::HERE, home, &target)
    {
        eprintln!("slate: couldn't put slate in ~/.local/bin: {e}");
    }
}

/// Opens the windows, then what `args` asks for (`slate://` links, or quick
/// capture), and runs until the last one closes. A second `slate` launch hands
/// its arguments to this one and exits; links clicked anywhere arrive through
/// the `slate://` scheme (`tauri.conf.json`).
pub fn run(
    config: SpacesConfig,
    clock: Arc<dyn Clock>,
    args: Vec<String>,
) -> Result<(), tauri::Error> {
    install_launcher(config.home());
    let first = startup_windows(&config);
    let handle: Arc<OnceLock<tauri::AppHandle>> = Arc::new(OnceLock::new());
    let agents = crate::agent::AgentRuns::new(
        Arc::new(crate::agent::RealRunner),
        {
            let handle = handle.clone();
            Arc::new(move |event| {
                use tauri::Emitter;
                if let Some(app) = handle.get() {
                    if let crate::agent::AgentEvent::Run { run } = &event {
                        notify_run(app, run);
                    }
                    let _ = app.emit(AGENT_EVENT, event);
                }
            })
        },
        Arc::new(slate_core::presence::now_seconds),
    )
    .with_log(slate_core::runs::RunLog::new(config.runs_dir()))
    .with_activity(config.presence_dir())
    // A t3 run adopts its server-minted thread id into the same store
    // prepare writes a plan's session to.
    .with_session_store({
        let config = config.clone();
        Arc::new(move |space, page, own, session| {
            let stored = super::load(&config).and_then(|spaces| {
                let space = spaces.get(Some(space)).map_err(|e| e.to_string())?;
                let log = slate_core::runs::RunLog::new(config.runs_dir());
                // A ticket's own session is kept by its own `uid:` (which
                // prepare gave it), as prepare stores it.
                if own {
                    let uid = space
                        .ensure_uid(
                            page,
                            &mut slate_core::links::RandomUids,
                            slate_core::pages::Author::Slate,
                        )
                        .map_err(|e| e.to_string())?
                        .uid;
                    return log
                        .set_current(&uid, Some(&session))
                        .map_err(|e| e.to_string());
                }
                space
                    .set_agent_session(
                        page,
                        Some(&session),
                        &log,
                        &mut slate_core::links::RandomUids,
                        slate_core::pages::Author::Slate,
                    )
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            });
            if let Err(e) = stored {
                eprintln!("slate: couldn't store the t3 session: {e}");
            }
        })
    });
    let mut agent_env = AgentEnv::from_config(&config);
    // Agents are given slate's copy of the sw plugin, at this slate's
    // version. A failed copy doesn't stop slate: Connect's skills row says
    // why.
    if let Err(e) = agent_env.sw_plugin.refresh() {
        eprintln!(
            "slate: couldn't copy the sw plugin to {}: {e}",
            agent_env.sw_plugin.copy_dir().display()
        );
        agent_env.sw_plugin_error = Some(e.to_string());
    }
    let repo_runner = Arc::new(slate_core::runner::SystemRunner::new(
        agent_env.extra.clone(),
    ));
    // What is waiting already when slate starts doesn't notify.
    let notifier = Notifier::new(&today(&config, clock.today()).unwrap_or_default());
    let app = tauri::Builder::default()
        // First, so a second launch goes no further. Its links reach
        // `on_open_url` through the deep-link feature only on Windows and
        // Linux (a lone link); `handoff` opens the rest.
        .plugin(tauri_plugin_single_instance::init(
            |app, argv, _cwd| match handoff(&argv, DEEP_LINK_FORWARDS_ARGV) {
                Handoff::Focus => focus_first(app),
                Handoff::Capture => open_capture(app),
                Handoff::Open(links) => open_links(app, &links),
                Handoff::Forwarded => {}
            },
        ))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(State {
            config,
            clock,
            fonts: OnceLock::new(),
            windows: Mutex::new(Windows::default()),
            watchers: Mutex::new(SpaceWatchers::default()),
            links: SpaceLinks::default(),
            search: SpaceSearch::default(),
            semantic: crate::semantic::SpaceSemantic::new(slate_core::embedding::fake_from_env()),
            quitting: AtomicBool::new(false),
            sw_notices_taken: AtomicBool::new(false),
            agents,
            agent_env,
            notifier: Mutex::new(notifier),
            notified: Mutex::new(HashMap::new()),
            capture_shortcut: Mutex::new(None),
            capture_asked: AtomicBool::new(args.first().is_some_and(|a| a == CAPTURE_ARG)),
            history: Mutex::new(AutoCommit::default()),
            reviewed: Mutex::default(),
            syncs: Syncs::default(),
            repo_status: crate::repo::RepoStatusCache::new(
                repo_runner,
                crate::repo::REPO_STATUS_TTL,
            ),
            starting: Mutex::default(),
            ticket_runs: TicketRuns::default(),
            sweeping: AtomicBool::new(false),
            sweep_again: AtomicBool::new(false),
            servers: Arc::default(),
            tours: Tours::default(),
            updates: super::updates::Updates::default(),
        })
        .setup(move |app| {
            use tauri::Manager;
            let _ = handle.set(app.handle().clone());
            let handle = app.handle().clone();
            {
                // Idle agent sessions, and language servers nobody asks
                // anything, end after `[agents] idle_minutes`;
                // merged worktrees and done plans' sessions go at start and
                // once a day.
                let handle = handle.clone();
                std::thread::spawn(move || {
                    super::sweep::sweep_soon(&handle);
                    super::cleanup::clean_up_soon(&handle);
                    let mut swept = std::time::Instant::now();
                    loop {
                        std::thread::sleep(std::time::Duration::from_secs(60));
                        if swept.elapsed() >= super::sweep::SWEEP_EVERY {
                            swept = std::time::Instant::now();
                            super::sweep::sweep_soon(&handle);
                            super::cleanup::clean_up_soon(&handle);
                        }
                        let state = handle.state::<State>();
                        let idle = state
                            .config
                            .load_settings()
                            .map(|s| s.agents.idle_minutes)
                            .unwrap_or(30);
                        state
                            .agents
                            .reap_idle(slate_core::presence::now_seconds(), idle);
                        state.servers.stop_idle(idle);
                    }
                });
            }
            super::sync::auto_sync_forever(&handle);
            super::updates::look_forever(&handle);
            {
                // Auto-commit: Pages go in once their quiet period passes.
                let handle = handle.clone();
                std::thread::spawn(move || {
                    loop {
                        std::thread::sleep(std::time::Duration::from_secs(1));
                        commit_due(&handle, false);
                    }
                });
            }
            let mut windows = first.into_iter();
            if let Some(main) = windows.next() {
                let state = app.state::<State>();
                {
                    let mut windows = state.windows.locked();
                    windows.open(MAIN_WINDOW, &main.space, main.page);
                    windows.set_mode(MAIN_WINDOW, main.mode.unwrap_or_default());
                    windows.set_density(MAIN_WINDOW, main.density.unwrap_or_default());
                }
                if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                    let _ = window.set_title(&title(&main.space));
                }
            }
            for window in windows {
                if let Err(e) = open_window(&handle, &window.space, window.page, window.mode) {
                    eprintln!("slate: couldn't reopen `{}`: {e}", window.space);
                    continue;
                }
                let state = app.state::<State>();
                let mut open = state.windows.locked();
                if let Some(label) = open.showing(&window.space).map(str::to_string) {
                    open.set_density(&label, window.density.unwrap_or_default());
                }
            }
            app.state::<State>().save_session();
            sync_watchers(&handle);
            look_for_tours(&handle);
            {
                // A notification's click opens its Page.
                use tauri_plugin_notification::NotificationExt;
                let clicked = handle.clone();
                let _ = app.notification().on_action(move |performed| {
                    let Some(id) = performed.notification().map(|n| n.id()) else {
                        return;
                    };
                    let state = clicked.state::<State>();
                    let link = state.notified.locked().get(&id).cloned();
                    if let Some(link) = link {
                        open_links(&clicked, &[link]);
                    }
                });
                let settings = app
                    .state::<State>()
                    .config
                    .load_settings()
                    .unwrap_or_default();
                register_capture_shortcut(&handle, &settings);
            }
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let opened = handle.clone();
                // The `.deb` and the Windows installer register `slate://`;
                // an AppImage has no installer, so it registers itself.
                #[cfg(target_os = "linux")]
                if std::env::var_os("APPIMAGE").is_some()
                    && let Err(e) = app.deep_link().register_all()
                {
                    eprintln!("slate: slate:// links won't open here: {e}");
                }
                app.deep_link().on_open_url(move |event| {
                    let urls: Vec<String> = event.urls().iter().map(|u| u.to_string()).collect();
                    open_links(&opened, &urls);
                });
                let mut links: Vec<String> =
                    args.iter().filter(|a| *a != CAPTURE_ARG).cloned().collect();
                if let Ok(Some(urls)) = app.deep_link().get_current() {
                    links.extend(urls.iter().map(|u| u.to_string()));
                }
                open_links(&handle, &links);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            use tauri::Manager;
            if let tauri::WindowEvent::Destroyed = event {
                let state = window.state::<State>();
                state.servers.close(window.label());
                if !state.quitting.load(Ordering::Relaxed) {
                    state.windows.locked().close(window.label());
                    state.save_session();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::spaces::space,
            commands::spaces::spaces,
            commands::spaces::open_space,
            commands::spaces::switch_space,
            commands::spaces::create_space,
            commands::spaces::clone_missing_space,
            commands::spaces::add_space,
            commands::spaces::set_mcp_access,
            commands::spaces::pick_folder,
            commands::spaces::set_open_page,
            commands::spaces::set_mode,
            commands::spaces::board_density,
            commands::spaces::set_board_density,
            commands::pages::read_page,
            commands::search::search,
            commands::search::search_indexing,
            commands::search::semantic_search,
            commands::search::similar_pages,
            commands::search::semantic_status,
            commands::search::enable_semantic,
            commands::search::disable_semantic,
            commands::search::semantic_model_list,
            commands::search::semantic_model_download,
            commands::search::semantic_model_delete,
            commands::pages::save_page,
            commands::pages::toggle_task,
            commands::pages::keep_conflict,
            commands::pages::create_page,
            commands::pages::move_page,
            commands::pages::delete_page,
            commands::board::board,
            commands::board::plans,
            commands::board::no_project,
            commands::board::projects,
            commands::board::file_plan,
            commands::board::recent_pages,
            commands::board::set_task,
            commands::board::set_page,
            commands::board::approve_spec,
            commands::board::set_page_type,
            commands::board::set_page_stage,
            commands::board::add_card,
            commands::board::grill_questions,
            commands::board::answer_grill,
            commands::pages::grill_round,
            commands::board::reopen_grill,
            commands::board::rephrase_grill,
            commands::board::add_task,
            commands::board::today,
            commands::board::todos,
            commands::board::add_todo,
            commands::board::push_todo,
            commands::board::make_plan,
            commands::board::add_ticket,
            commands::board::delete_todo,
            commands::board::add_grill_round,
            commands::board::cycle_state,
            commands::board::today_date,
            commands::pages::create_folder,
            commands::history::git_state,
            commands::history::history_info,
            commands::history::git_init,
            commands::history::push,
            commands::history::sync,
            commands::history::space_remote,
            commands::history::set_space_remote,
            commands::history::test_space_remote,
            commands::history::clone_space,
            commands::history::project_privacy,
            commands::history::set_project_private,
            commands::own_server::server_key,
            commands::own_server::upload_to_server,
            commands::own_server::get_from_server,
            commands::own_server::get_new_from_server,
            commands::code_review::code_reviews,
            commands::code_review::code_review,
            commands::code_review::code_review_commits,
            commands::code_review::code_review_commit,
            commands::code_review::code_review_page,
            commands::code_review::edit_code_review,
            commands::code_review::approve_code_review,
            commands::code_review::request_code_changes,
            commands::code_review::code_tour,
            commands::code_review::write_code_tour,
            commands::lsp::open_code_servers,
            commands::lsp::close_code_servers,
            commands::lsp::code_hover,
            commands::lsp::code_definition,
            commands::lsp::language_servers,
            commands::history::page_history,
            commands::history::space_history,
            commands::history::commit_diff,
            commands::history::page_head,
            commands::history::page_blame,
            commands::history::restore_page,
            commands::history::review_list,
            commands::history::review_diff,
            commands::history::diff_texts,
            commands::history::review_accept,
            commands::history::review_revert,
            commands::pages::page_counts,
            commands::pages::clipboard_text,
            commands::pages::set_clipboard_text,
            commands::settings::settings,
            commands::settings::save_settings,
            commands::pages::templates,
            commands::pages::create_from_template,
            commands::pages::create_template,
            commands::search::backlinks,
            commands::search::unlinked_mentions,
            commands::search::link_mention,
            commands::pages::pins,
            commands::pages::pin_page,
            commands::pages::set_pins,
            commands::pages::copy_link,
            commands::pages::save_image,
            commands::pages::page_image,
            commands::pages::for_claude,
            commands::pages::open_link,
            commands::pages::open_external,
            commands::agents::agents,
            commands::agents::agent_version,
            commands::agents::agent_connect,
            commands::agents::agent_connect_fix,
            commands::agents::sw_plugin_notices,
            commands::agents::agent_run,
            commands::agents::agent_run_worktree,
            commands::agents::ticket_run_plan,
            commands::agents::agent_run_plan,
            commands::agents::agent_model_options,
            commands::agents::ticket_run_options,
            commands::agents::agent_run_options,
            commands::agents::agent_send_answers,
            commands::agents::agent_stop,
            commands::agents::agent_new_session,
            commands::agents::agent_open_terminal,
            commands::agents::agent_history,
            commands::agents::next_step,
            commands::agents::run_place,
            commands::agents::set_run_project,
            commands::agents::project_repos,
            commands::agents::set_project_repo,
            commands::agents::plan_sessions,
            commands::agents::session_make_current,
            commands::agents::session_forget,
            commands::agents::session_transcript,
            commands::agents::live_sessions,
            commands::agents::presence,
            commands::agents::agent_activity,
            commands::updates::update_view,
            commands::updates::check_for_updates,
            commands::updates::install_update,
            commands::updates::pages_saved,
            commands::settings::capture_target,
            commands::settings::capture,
            commands::settings::take_capture,
            commands::board::plan_pipeline,
            commands::board::plan_stack,
            commands::board::repo_status,
            commands::board::insights,
            commands::board::weekly_review,
        ])
        .build(tauri::generate_context!())?;
    app.run(|app, event| {
        use tauri::Manager;
        match event {
            tauri::RunEvent::ExitRequested { .. } => {
                app.state::<State>().quitting.store(true, Ordering::Relaxed);
            }
            // Quitting ends every agent process; the next run resumes by id.
            tauri::RunEvent::Exit => {
                app.state::<State>().agents.stop_all();
                app.state::<State>().servers.stop_all();
                app.state::<State>().tours.stop_all();
                // What waits for its quiet period goes in now.
                commit_due(app, true);
            }
            _ => {}
        }
    });
    Ok(())
}
