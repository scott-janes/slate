//! Settings as the Settings screen shows them (`SettingsView`, with the
//! core's leader actions, groups and reserved shortcuts), saving them,
//! the installed fonts and the clipboard.

use super::*;

/// The settings with what the Settings screen needs to show them.
#[derive(Debug, Serialize)]
pub struct SettingsView {
    pub settings: Settings,
    /// The installed font families, sorted.
    pub fonts: Vec<String>,
    /// The font in use: the chosen one if installed, else the default.
    pub font: String,
    /// The font used when none is chosen.
    pub default_font: String,
    /// The keybindings' defaults, for the Keybindings screen's resets.
    pub default_keys: slate_core::settings::Keys,
    /// Every setting as slate ships it, for Settings' "Reset to defaults".
    pub defaults: Settings,
    /// Every leader action, in order: its name, label and default keys.
    pub leader_actions: Vec<LeaderActionView>,
    /// Names for the first keys of multi-key leader bindings.
    pub leader_groups: Vec<LeaderGroupView>,
    /// The shortcuts no global shortcut may take, and what each does.
    pub reserved_shortcuts: Vec<ReservedShortcut>,
}

/// A leader action as the UI lists it (slate-core `LeaderAction`).
#[derive(Debug, Serialize)]
pub struct LeaderActionView {
    pub name: &'static str,
    pub label: &'static str,
    /// Its default keys after the leader.
    pub keys: &'static str,
}

#[derive(Debug, Serialize)]
pub struct LeaderGroupView {
    pub prefix: &'static str,
    pub label: &'static str,
}

#[derive(Debug, Serialize)]
pub struct ReservedShortcut {
    pub shortcut: &'static str,
    pub what: &'static str,
}

/// The system clipboard, opened once and kept: on Linux the text is served
/// by the program that copied it, so letting go of it would lose the copy.
fn clipboard<T>(
    f: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
) -> Result<T, arboard::Error> {
    static OPEN: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);
    let mut open = OPEN.locked();
    let clipboard = match open.as_mut() {
        Some(clipboard) => clipboard,
        None => open.insert(arboard::Clipboard::new()?),
    };
    f(clipboard)
}

/// The system clipboard's text (empty when it holds none).
pub(super) fn clipboard_text() -> CommandResult<String> {
    match clipboard(|c| c.get_text()) {
        Err(arboard::Error::ContentNotAvailable) => Ok(String::new()),
        text => text.map_err(|e| format!("can't read the clipboard: {e}")),
    }
}

/// Puts `text` on the system clipboard.
pub(super) fn set_clipboard_text(text: &str) -> CommandResult<()> {
    clipboard(|c| c.set_text(text)).map_err(|e| format!("can't write the clipboard: {e}"))
}

pub fn settings(config: &SpacesConfig, fonts: &[String]) -> CommandResult<SettingsView> {
    let settings = config.load_settings().map_err(message)?;
    Ok(SettingsView {
        font: settings.appearance.font(fonts),
        default_font: slate_core::settings::default_font(fonts),
        default_keys: slate_core::settings::Keys::default(),
        defaults: Settings::default(),
        leader_actions: slate_core::settings::LeaderAction::ALL
            .iter()
            .map(|a| LeaderActionView {
                name: a.name(),
                label: a.label(),
                keys: a.default_keys(),
            })
            .collect(),
        leader_groups: slate_core::settings::LEADER_GROUPS
            .iter()
            .map(|(prefix, label)| LeaderGroupView { prefix, label })
            .collect(),
        reserved_shortcuts: slate_core::settings::RESERVED_SHORTCUTS
            .iter()
            .map(|(shortcut, what)| ReservedShortcut { shortcut, what })
            .collect(),
        fonts: fonts.to_vec(),
        settings,
    })
}

/// Saves the settings the UI sends, except `[semantic]`: that is turned
/// on and off only by `SpaceSemantic` (turning it on downloads the model).
pub fn save_settings(
    config: &SpacesConfig,
    fonts: &[String],
    mut new: Settings,
) -> CommandResult<SettingsView> {
    new.semantic = config.load_settings().map_err(message)?.semantic;
    config.save_settings(&new).map_err(message)?;
    settings(config, fonts)
}

/// The font families installed on this computer, sorted and without duplicates.
pub(super) fn installed_fonts() -> Vec<String> {
    let mut families = font_kit::source::SystemSource::new()
        .all_families()
        .unwrap_or_default();
    families.retain(|f| !f.starts_with('.'));
    families.sort_by_key(|f| f.to_lowercase());
    families.dedup();
    families
}
