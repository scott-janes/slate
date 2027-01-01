//! Quick capture (the system-wide shortcut and its window) and
//! notifications (Awaiting you and finished agent runs; a click opens the
//! Page).

use slate_core::platform::Os;

use super::*;

/// Where quick capture saves: a Space and a Page in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CaptureTarget {
    pub space: String,
    pub path: String,
}

/// Where `capture` would be saved: the default Space's `todo.md`, or the
/// note's free name in its Inbox.
pub fn capture_target(config: &SpacesConfig, capture: &Capture) -> CommandResult<CaptureTarget> {
    let (space, path) = load(config)?.capture_target(capture).map_err(message)?;
    Ok(CaptureTarget { space, path })
}

/// Saves `capture` into the default Space, as slate's own write.
pub fn capture(
    config: &SpacesConfig,
    watcher: impl FnOnce(&str) -> Option<Arc<Watcher>>,
    capture: &Capture,
    today: Date,
) -> CommandResult<CaptureTarget> {
    let space = load(config)?.default_space().name().to_string();
    let watcher = watcher(&space);
    let target = WindowSpace::new(config, &space, watcher.as_deref());
    let written = target.with(|s| s.capture(capture, Author::User, today).map_err(message))?;
    target.wrote(&written);
    Ok(CaptureTarget {
        space,
        path: written.path().to_string(),
    })
}

/// The window quick capture opens in: the focused one, else the one
/// showing the default Space, else the first.
pub fn capture_window(
    windows: &Windows,
    focused: Option<&str>,
    default_space: &str,
) -> Option<String> {
    focused
        .filter(|l| windows.space_of(l).is_some())
        .or_else(|| windows.showing(default_space))
        .or_else(|| windows.first())
        .map(str::to_string)
}

/// A run that has ended, as the notifier takes it; `None` while it runs.
pub fn finished_run(run: &crate::agent::RunRecord) -> Option<FinishedRun> {
    if run.running || run.ended.is_none() {
        return None;
    }
    Some(FinishedRun {
        id: run.id,
        space: run.space.clone(),
        page: run.page.clone(),
        agent: run.agent.label().to_string(),
        exit_code: run.exit_code,
    })
}

/// The link a notification's click opens.
pub(super) fn notification_link(note: &Notification) -> String {
    Link::open(&note.space, &note.path).to_string()
}

/// Shows `notes` as system notifications; a click opens the Page.
pub(super) fn show_notifications<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    notes: Vec<Notification>,
) {
    use tauri::Manager;
    use tauri_plugin_notification::NotificationExt;
    static NEXT_ID: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);
    let state = app.state::<State>();
    for note in notes {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        state.notified.locked().insert(id, notification_link(&note));
        if let Err(e) = app
            .notification()
            .builder()
            .id(id)
            .title(&note.title)
            .body(&note.body)
            .show()
        {
            eprintln!("slate: couldn't show a notification: {e}");
        }
    }
}

/// After a batch with outside changes: notify of Cards new to Awaiting you.
pub(super) fn notify_awaiting<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;
    let state = app.state::<State>();
    let Ok(today) = today(&state.config, state.clock.today()) else {
        return;
    };
    let settings = state.config.load_settings().unwrap_or_default();
    let notes =
        state
            .notifier
            .locked()
            .awaiting(&today, &settings.notifications, state.clock.now().time());
    show_notifications(app, notes);
}

/// An agent run changed: notify once it has finished.
pub(super) fn notify_run<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    run: &crate::agent::RunRecord,
) {
    use tauri::Manager;
    let Some(finished) = finished_run(run) else {
        return;
    };
    let state = app.state::<State>();
    let settings = state.config.load_settings().unwrap_or_default();
    let note = state.notifier.locked().run_finished(
        &finished,
        &settings.notifications,
        state.clock.now().time(),
    );
    show_notifications(app, note.into_iter().collect());
}

/// `shortcut` as the global-shortcut plugin takes it: slate's `cmd` is the
/// Ctrl key off macOS (the plugin's would be the Super or Windows key).
pub(super) fn system_shortcut(os: Os, shortcut: &str) -> String {
    match (os, shortcut.strip_prefix("cmd+")) {
        (Os::Mac, _) | (_, None) => shortcut.to_string(),
        (_, Some(rest)) => format!("ctrl+{}", rest.strip_prefix("ctrl+").unwrap_or(rest)),
    }
}

/// Registers `[keys.shortcuts] quick-capture` system-wide (from any app),
/// replacing the one registered before; an empty one registers nothing.
pub(super) fn register_capture_shortcut<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    settings: &Settings,
) {
    use tauri::Manager;
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
    let state = app.state::<State>();
    let wanted = settings
        .keys
        .shortcuts
        .get(&slate_core::settings::GlobalAction::QuickCapture)
        .filter(|s| !s.is_empty())
        .map(|s| system_shortcut(Os::HERE, s));
    let mut current = state.capture_shortcut.locked();
    if *current == wanted {
        return;
    }
    if let Some(old) = current.take() {
        let _ = app.global_shortcut().unregister(old.as_str());
    }
    let Some(shortcut) = wanted else {
        return;
    };
    let registered = app
        .global_shortcut()
        .on_shortcut(shortcut.as_str(), |app, _, event| {
            if event.state == ShortcutState::Pressed {
                open_capture(app);
            }
        });
    match registered {
        Ok(()) => *current = Some(shortcut),
        Err(e) => eprintln!("slate: couldn't register {shortcut} for quick capture: {e}"),
    }
}

/// The quick-capture shortcut, pressed anywhere: a window comes forward
/// (see [`capture_window`]) and opens quick capture.
pub(super) fn open_capture<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::{Emitter, EventTarget, Manager};
    let state = app.state::<State>();
    let focused = app
        .webview_windows()
        .into_iter()
        .find(|(_, w)| w.is_focused().unwrap_or(false))
        .map(|(l, _)| l);
    let default_space = state
        .config
        .load()
        .map(|s| s.default_space().name().to_string())
        .unwrap_or_default();
    let label = capture_window(&state.windows.locked(), focused.as_deref(), &default_space);
    let Some(window) = label.and_then(|l| app.get_webview_window(&l)) else {
        return;
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    let _ = app.emit_to(
        EventTarget::webview_window(window.label()),
        QUICK_CAPTURE,
        (),
    );
}
