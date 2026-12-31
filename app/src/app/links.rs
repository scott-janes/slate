//! `slate://` links: `route_link` decides where one opens (the window
//! showing its Space, else a new one), `open_link` acts on it, and
//! `handoff` decides what a second `slate` launch's links do.
//! `external_url` is what may open in the default browser.

use super::*;

/// Where a `slate://` link opens: its Space and Page, in the window
/// showing that Space, or (`window: None`) a new one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkTarget {
    pub space: String,
    pub path: String,
    pub window: Option<String>,
}

/// Where `link` (any of the three `slate://` forms) opens. A link to a
/// Space that isn't configured, or to a Page that isn't there, is an error
/// saying so.
pub fn route_link(
    config: &SpacesConfig,
    windows: &Windows,
    link: &str,
) -> CommandResult<LinkTarget> {
    let parsed = Link::parse(link).map_err(message)?;
    let spaces = load(config)?;
    if let Some(name) = parsed.space()
        && !spaces.list().iter().any(|s| s.name() == name)
    {
        let names: Vec<&str> = spaces.list().iter().map(|s| s.name()).collect();
        return Err(format!(
            "`{link}` is a link to Space `{name}`, which isn't one of your Spaces ({}); \
             add it in Settings to open it",
            names.join(", ")
        ));
    }
    let (space, path) = spaces.locate(link, None).map_err(message)?;
    if !space.path().join(path.as_str()).is_file() {
        return Err(PageError::NotFound {
            space: space.name().to_string(),
            page: path.as_str().to_string(),
        }
        .to_string());
    }
    Ok(LinkTarget {
        space: space.name().to_string(),
        path: path.as_str().to_string(),
        window: windows.showing(space.name()).map(str::to_string),
    })
}

/// `url` if it may open in the default browser or mail app: `http(s)://`
/// and `mailto:` only.
pub fn external_url(url: &str) -> CommandResult<&str> {
    if ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
    {
        Ok(url)
    } else {
        Err(format!(
            "slate opens only http(s) and mailto links outside the app, not `{url}`"
        ))
    }
}

/// Opens `link`: the window showing its Space comes forward and opens the
/// Page in WRITE, otherwise a new window opens on it. The Page and mode are
/// recorded for the window first, so a window whose UI hasn't loaded yet
/// still opens it.
pub(super) fn open_link<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    link: &str,
) -> CommandResult<()> {
    use tauri::{Emitter, EventTarget, Manager};
    let state = app.state::<State>();
    let target = {
        let mut windows = state.windows.locked();
        let target = route_link(&state.config, &windows, link)?;
        if let Some(label) = &target.window {
            windows.set_page(label, Some(target.path.clone()));
            windows.set_mode(label, AppMode::Write);
        }
        target
    };
    match target
        .window
        .as_deref()
        .and_then(|l| app.get_webview_window(l))
    {
        Some(window) => {
            let _ = window.unminimize();
            window.set_focus().map_err(message)?;
            app.emit_to(
                EventTarget::webview_window(window.label()),
                OPEN_LINK,
                &target.path,
            )
            .map_err(message)?;
        }
        None => open_window(
            app,
            &target.space,
            Some(target.path.clone()),
            Some(AppMode::Write),
        )?,
    }
    state.save_session();
    Ok(())
}

/// Opens each `slate://` link the OS (or a second `slate` launch) handed
/// over; one that can't open says why in a dialog, since no window may be
/// ready to show it.
pub(super) fn open_links<R: tauri::Runtime>(app: &tauri::AppHandle<R>, links: &[String]) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
    for link in links.iter().filter(|l| l.starts_with("slate://")) {
        if let Err(e) = open_link(app, link) {
            eprintln!("slate: {e}");
            app.dialog()
                .message(e)
                .title("slate can't open this link")
                .kind(MessageDialogKind::Error)
                .show(|_| {});
        }
    }
}

/// `slate capture`'s argument.
pub const CAPTURE_ARG: &str = "capture";

/// What a second `slate` launch asks of the running app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Handoff {
    /// No links: bring the first window forward.
    Focus,
    /// `slate capture`: open quick capture.
    Capture,
    /// Open these `slate://` links.
    Open(Vec<String>),
    /// The deep-link plugin already passed the one link on to `on_open_url`.
    Forwarded,
}

/// Whether the single-instance plugin's `deep-link` feature passes a
/// second launch's argv on to `on_open_url`: only on Windows and Linux, and
/// only for a lone argument. On macOS links arrive as Apple Events, so
/// `slate slate://…` from a shell would be dropped unless handed over here.
pub(super) const DEEP_LINK_FORWARDS_ARGV: bool = cfg!(any(windows, target_os = "linux"));

/// What a second launch's `argv` (the binary first) asks for. `forwarded`:
/// the deep-link plugin forwards a lone argument (`DEEP_LINK_FORWARDS_ARGV`).
pub fn handoff(argv: &[String], forwarded: bool) -> Handoff {
    let args = argv.get(1..).unwrap_or_default();
    let links: Vec<String> = args
        .iter()
        .filter(|a| a.starts_with("slate://"))
        .cloned()
        .collect();
    if args == [CAPTURE_ARG] {
        Handoff::Capture
    } else if links.is_empty() {
        Handoff::Focus
    } else if forwarded && args.len() == 1 {
        Handoff::Forwarded
    } else {
        Handoff::Open(links)
    }
}
