//! The open windows (`Windows`: each one's Space, Page, app mode and Board
//! density, which is the session) and opening a new one.

use super::*;

/// The open windows: each one's Space and open Page, in the order they
/// opened. The session is this, saved.
#[derive(Debug, Default)]
pub struct Windows {
    open: Vec<(String, SessionWindow)>,
    opened: usize,
}

impl Windows {
    /// Records window `label` showing `space`, with `page` open.
    pub fn open(&mut self, label: &str, space: &str, page: Option<String>) {
        self.opened += 1;
        self.open.retain(|(l, _)| l != label);
        self.open.push((
            label.to_string(),
            SessionWindow {
                space: space.to_string(),
                page,
                mode: None,
                density: None,
            },
        ));
    }

    /// Window `label`'s app mode (WRITE unless set).
    pub fn mode_of(&self, label: &str) -> AppMode {
        self.get(label).and_then(|w| w.mode).unwrap_or_default()
    }

    /// Window `label` now shows `mode`; WRITE, the default, is left out of the session.
    pub fn set_mode(&mut self, label: &str, mode: AppMode) {
        if let Some(w) = self.get_mut(label) {
            w.mode = (mode != AppMode::Write).then_some(mode);
        }
    }

    /// Window `label`'s Board density (comfortable unless set).
    pub fn density_of(&self, label: &str) -> Density {
        self.get(label).and_then(|w| w.density).unwrap_or_default()
    }

    /// Window `label`'s Board is now `density`; comfortable, the default, is left out of the session.
    pub fn set_density(&mut self, label: &str, density: Density) {
        if let Some(w) = self.get_mut(label) {
            w.density = (density != Density::Comfortable).then_some(density);
        }
    }

    /// A label no window has had yet.
    pub fn new_label(&self) -> String {
        let mut n = self.opened + 1;
        loop {
            let label = format!("space-{n}");
            if !self.open.iter().any(|(l, _)| *l == label) {
                return label;
            }
            n += 1;
        }
    }

    pub fn space_of(&self, label: &str) -> Option<&str> {
        self.get(label).map(|w| w.space.as_str())
    }

    pub fn page_of(&self, label: &str) -> Option<&str> {
        self.get(label).and_then(|w| w.page.as_deref())
    }

    /// The window that opened first, if any is open.
    pub fn first(&self) -> Option<&str> {
        self.open.first().map(|(l, _)| l.as_str())
    }

    /// The window showing `space`, if any.
    pub fn showing(&self, space: &str) -> Option<&str> {
        self.open
            .iter()
            .find(|(_, w)| w.space == space)
            .map(|(l, _)| l.as_str())
    }

    /// Window `label` now shows `space`, with no Page open, unless another
    /// window shows it already: then that window's label is returned and
    /// nothing changes.
    pub fn switch(&mut self, label: &str, space: &str) -> Option<String> {
        if let Some(other) = self.showing(space).filter(|l| *l != label) {
            return Some(other.to_string());
        }
        if let Some(w) = self.get_mut(label) {
            w.space = space.to_string();
            w.page = None;
        }
        None
    }

    /// Window `label`'s Space, which must be `space`: a command the UI sent
    /// for the Space it showed before a switch is refused.
    pub fn space_checked(&self, label: &str, space: &str) -> CommandResult<&str> {
        match self.space_of(label) {
            Some(shown) if shown == space => Ok(shown),
            Some(shown) => Err(format!(
                "this window shows Space `{shown}` now, not `{space}`"
            )),
            None => Err(format!("window `{label}` has no Space")),
        }
    }

    pub fn set_page(&mut self, label: &str, page: Option<String>) {
        if let Some(w) = self.get_mut(label) {
            w.page = page;
        }
    }

    /// Forgets a closed window, unless it is the last one: closing the
    /// last window ends the session, which reopens as it was.
    pub fn close(&mut self, label: &str) {
        if self.open.len() > 1 {
            self.open.retain(|(l, _)| l != label);
        }
    }

    pub fn session(&self) -> Session {
        Session {
            windows: self.open.iter().map(|(_, w)| w.clone()).collect(),
        }
    }

    pub(super) fn get(&self, label: &str) -> Option<&SessionWindow> {
        self.open.iter().find(|(l, _)| l == label).map(|(_, w)| w)
    }

    pub(super) fn get_mut(&mut self, label: &str) -> Option<&mut SessionWindow> {
        self.open
            .iter_mut()
            .find(|(l, _)| l == label)
            .map(|(_, w)| w)
    }
}

pub(super) fn title(space: &str) -> String {
    format!("{space} — slate")
}

/// Records a new window on `space` with `page` open in `mode`, then has
/// `build` make it; if that fails, the record is taken back. Returns the
/// new label.
pub(super) fn open_window_with(
    windows: &Mutex<Windows>,
    space: &str,
    page: Option<String>,
    mode: Option<AppMode>,
    build: impl FnOnce(&str) -> CommandResult<()>,
) -> CommandResult<String> {
    let label = {
        let mut windows = windows.locked();
        let label = windows.new_label();
        windows.open(&label, space, page);
        windows.set_mode(&label, mode.unwrap_or_default());
        label
    };
    if let Err(e) = build(&label) {
        windows.locked().close(&label);
        return Err(e);
    }
    Ok(label)
}

/// A window's frame, as the config gives the first one. On macOS
/// (`tauri.macos.conf.json`): the title bar overlaid on the page (the UI
/// draws its own 38px bar, with the traffic lights in its first 78px), no
/// title, and the sidebar's vibrancy behind a transparent webview.
#[cfg(target_os = "macos")]
fn framed<'a, R: tauri::Runtime, M: tauri::Manager<R>>(
    builder: tauri::WebviewWindowBuilder<'a, R, M>,
) -> tauri::WebviewWindowBuilder<'a, R, M> {
    use tauri::utils::config::WindowEffectsConfig;
    use tauri::window::{Effect, EffectState};
    builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(tauri::LogicalPosition::new(16.0, 14.0))
        .transparent(true)
        .effects(WindowEffectsConfig {
            effects: vec![Effect::Sidebar],
            state: Some(EffectState::FollowsWindowActiveState),
            radius: None,
            color: None,
            ..Default::default()
        })
}

/// Elsewhere: the system's own frame and title bar, above the UI's.
#[cfg(not(target_os = "macos"))]
fn framed<'a, R: tauri::Runtime, M: tauri::Manager<R>>(
    builder: tauri::WebviewWindowBuilder<'a, R, M>,
) -> tauri::WebviewWindowBuilder<'a, R, M> {
    builder
}

/// Opens a new window on `space` with `page` open in `mode`.
pub(super) fn open_window<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    space: &str,
    page: Option<String>,
    mode: Option<AppMode>,
) -> CommandResult<()> {
    use tauri::Manager;
    let state = app.state::<State>();
    open_window_with(&state.windows, space, page, mode, |label| {
        framed(tauri::WebviewWindowBuilder::new(
            app,
            label,
            tauri::WebviewUrl::default(),
        ))
        .title(title(space))
        .inner_size(1200.0, 800.0)
        .min_inner_size(600.0, 400.0)
        .build()
        .map(drop)
        .map_err(message)
    })?;
    sync_watchers(app);
    Ok(())
}

/// Brings the first window forward (a second launch with no link).
pub(super) fn focus_first<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;
    let state = app.state::<State>();
    let first = state.windows.locked().first().map(str::to_string);
    if let Some(window) = first.and_then(|l| app.get_webview_window(&l)) {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
