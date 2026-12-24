//! App settings: `[appearance]`, `[editor]`, `[preview]`, `[startup]` and `[keys]` in the same
//! `config.toml` as the Spaces (see `spaces`). Every key is optional; a
//! missing file or key takes the default. Saving rewrites only these
//! sections.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::spaces::SpacesConfig;

/// The CSS generic family for the system's monospace font (SF Mono on macOS).
pub const SYSTEM_MONOSPACE: &str = "ui-monospace";

/// Families tried, in order, for the default font before `SYSTEM_MONOSPACE`.
const PREFERRED_FONTS: [&str; 2] = ["Monaspace Neon NF", "Monaspace Neon"];

const FONT_SIZES: std::ops::RangeInclusive<u16> = 8..=48;
const LINE_COLUMNS: std::ops::RangeInclusive<u16> = 40..=240;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub appearance: Appearance,
    #[serde(default)]
    pub editor: Editor,
    #[serde(default)]
    pub preview: Preview,
    #[serde(default)]
    pub startup: Startup,
    #[serde(default)]
    pub keys: Keys,
}

/// What a leader binding does. The UI holds each one's label and whether
/// its feature is built yet; the remap screen lists them all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LeaderAction {
    ToggleTree,
    QuickSwitcher,
    Search,
    RecentPages,
    ResumeSearch,
    History,
    ClosePage,
    Board,
    Today,
    TogglePreview,
    CopyForClaude,
    /// Switch the window to an app mode (`session::AppMode`).
    ModeWrite,
    ModePlan,
    ModeReview,
    ModeInsights,
    ModeToday,
    /// Zen: the sidebar down to its rail, the buffer centred.
    Zen,
}

impl LeaderAction {
    pub const ALL: [Self; 17] = [
        Self::ToggleTree,
        Self::QuickSwitcher,
        Self::Search,
        Self::RecentPages,
        Self::ResumeSearch,
        Self::History,
        Self::ClosePage,
        Self::Board,
        Self::Today,
        Self::TogglePreview,
        Self::CopyForClaude,
        Self::ModeWrite,
        Self::ModePlan,
        Self::ModeReview,
        Self::ModeInsights,
        Self::ModeToday,
        Self::Zen,
    ];

    /// The name in config.toml and over IPC.
    pub fn name(self) -> &'static str {
        match self {
            Self::ToggleTree => "toggle-tree",
            Self::QuickSwitcher => "quick-switcher",
            Self::Search => "search",
            Self::RecentPages => "recent-pages",
            Self::ResumeSearch => "resume-search",
            Self::History => "history",
            Self::ClosePage => "close-page",
            Self::Board => "board",
            Self::Today => "today",
            Self::TogglePreview => "toggle-preview",
            Self::CopyForClaude => "copy-for-claude",
            Self::ModeWrite => "mode-write",
            Self::ModePlan => "mode-plan",
            Self::ModeReview => "mode-review",
            Self::ModeInsights => "mode-insights",
            Self::ModeToday => "mode-today",
            Self::Zen => "zen",
        }
    }

    /// The keys after the leader, as in the user's Neovim setup.
    pub fn default_keys(self) -> &'static str {
        match self {
            Self::ToggleTree => "e",
            Self::QuickSwitcher => "ff",
            Self::Search => "fg",
            Self::RecentPages => "fb",
            Self::ResumeSearch => "fr",
            Self::History => "gg",
            Self::ClosePage => "q",
            Self::Board => "bb",
            Self::Today => "bt",
            Self::TogglePreview => "p",
            Self::CopyForClaude => "c",
            Self::ModeWrite => "1",
            Self::ModePlan => "2",
            Self::ModeReview => "3",
            Self::ModeInsights => "4",
            Self::ModeToday => "5",
            Self::Zen => "z",
        }
    }
}

/// Keybindings: the leader (`"space"` or one character, pressed in Vim
/// normal mode) and the keys typed after it for each action. Every action
/// is always present: one left out of config.toml takes its default, and
/// `""` unbinds it. No binding may be the start of another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Keys {
    pub leader: String,
    pub leader_bindings: BTreeMap<LeaderAction, String>,
}

impl Default for Keys {
    fn default() -> Self {
        Self {
            leader: "space".to_string(),
            leader_bindings: LeaderAction::ALL
                .iter()
                .map(|a| (*a, a.default_keys().to_string()))
                .collect(),
        }
    }
}

impl Keys {
    fn check(&self) -> Result<(), String> {
        if self.leader != "space" && self.leader.chars().count() != 1 {
            return Err(format!(
                "leader must be \"space\" or one character, not \"{}\"",
                self.leader
            ));
        }
        let bound: Vec<(&LeaderAction, &String)> = self
            .leader_bindings
            .iter()
            .filter(|(_, k)| !k.is_empty())
            .collect();
        for (i, (a, ka)) in bound.iter().enumerate() {
            for (b, kb) in &bound[i + 1..] {
                if ka == kb {
                    return Err(format!(
                        "leader bindings {} and {} are both \"{ka}\"",
                        a.name(),
                        b.name()
                    ));
                }
                let (short, long) = if ka.len() < kb.len() {
                    ((a, ka), (b, kb))
                } else {
                    ((b, kb), (a, ka))
                };
                if long.1.starts_with(short.1.as_str()) {
                    return Err(format!(
                        "leader binding {} (\"{}\") is the start of {} (\"{}\"), which could never be typed",
                        short.0.name(),
                        short.1,
                        long.0.name(),
                        long.1
                    ));
                }
            }
        }
        Ok(())
    }
}

impl<'de> Deserialize<'de> for Keys {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            leader: Option<String>,
            #[serde(default)]
            leader_bindings: BTreeMap<LeaderAction, String>,
        }
        let raw = Raw::deserialize(d)?;
        let mut keys = Keys::default();
        if let Some(leader) = raw.leader {
            keys.leader = leader;
        }
        keys.leader_bindings.extend(raw.leader_bindings);
        keys.check().map_err(serde::de::Error::custom)?;
        Ok(keys)
    }
}

/// What opens when slate starts (see `session::startup_windows`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Startup {
    /// The Space that opens first; `None` means the default Space.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space: Option<String>,
    /// Reopen the last session's windows and their open Pages.
    pub restore_session: bool,
    /// The app mode a window opened fresh (not restored) starts in.
    pub mode: crate::session::AppMode,
}

impl Default for Startup {
    fn default() -> Self {
        Self {
            space: None,
            restore_session: true,
            mode: crate::session::AppMode::Today,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: Theme,
    /// The chosen font family; `None` means the default (see `default_font`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    /// In points, 8 to 48.
    #[serde(deserialize_with = "font_size")]
    pub font_size: u16,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            font_family: None,
            font_size: 14,
        }
    }
}

impl Appearance {
    /// The font to use: the chosen family while it is installed (or is
    /// `SYSTEM_MONOSPACE`), otherwise `default_font(installed)`.
    pub fn font(&self, installed: &[impl AsRef<str>]) -> String {
        match &self.font_family {
            Some(family)
                if family == SYSTEM_MONOSPACE || installed.iter().any(|i| i.as_ref() == family) =>
            {
                family.clone()
            }
            _ => default_font(installed),
        }
    }
}

/// The first installed of Monaspace Neon NF and Monaspace Neon, otherwise
/// the system monospace font.
pub fn default_font(installed: &[impl AsRef<str>]) -> String {
    PREFERRED_FONTS
        .iter()
        .find(|want| installed.iter().any(|i| i.as_ref() == **want))
        .copied()
        .unwrap_or(SYSTEM_MONOSPACE)
        .to_string()
}

/// The built-in themes. Their colours live with the UI (`app/ui`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    #[default]
    TokyoNightMoon,
    TokyoNightStorm,
    TokyoNightNight,
    TokyoNightDay,
    CatppuccinMocha,
    CatppuccinLatte,
    SlateDark,
    SlateLight,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Editor {
    pub vim: bool,
    pub line_width: LineWidth,
    pub line_numbers: LineNumbers,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            vim: true,
            line_width: LineWidth::Full,
            line_numbers: LineNumbers::Relative,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preview {
    pub layout: PreviewLayout,
    /// The preview follows the editor's scroll position.
    pub scroll_sync: bool,
}

impl Default for Preview {
    fn default() -> Self {
        Self {
            layout: PreviewLayout::SideBySide,
            scroll_sync: true,
        }
    }
}

/// How the rendered Page shows beside the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PreviewLayout {
    /// Editor and preview side by side.
    #[default]
    SideBySide,
    /// The editor alone.
    Hidden,
    /// The preview alone.
    PreviewOnly,
}

/// Where editor lines wrap: at the window edge (`"full"`), or at a column
/// (40 to 240), written as the number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineWidth {
    #[default]
    Full,
    Column(u16),
}

impl Serialize for LineWidth {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Full => s.serialize_str("full"),
            Self::Column(n) => s.serialize_u16(*n),
        }
    }
}

impl<'de> Deserialize<'de> for LineWidth {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Column(i64),
            Word(String),
        }
        let bad = |given: String| {
            serde::de::Error::custom(format!(
                "line_width must be \"full\" or a column from {} to {}, not {given}",
                LINE_COLUMNS.start(),
                LINE_COLUMNS.end()
            ))
        };
        match Raw::deserialize(d).map_err(|_| bad("that".to_string()))? {
            Raw::Word(w) if w == "full" => Ok(Self::Full),
            Raw::Word(w) => Err(bad(format!("\"{w}\""))),
            Raw::Column(n) => u16::try_from(n)
                .ok()
                .filter(|n| LINE_COLUMNS.contains(n))
                .map(Self::Column)
                .ok_or_else(|| bad(n.to_string())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LineNumbers {
    Absolute,
    #[default]
    Relative,
    Off,
}

fn font_size<'de, D: Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let size = i64::deserialize(d)?;
    u16::try_from(size)
        .ok()
        .filter(|s| FONT_SIZES.contains(s))
        .ok_or_else(|| {
            serde::de::Error::custom(format!(
                "font_size must be from {} to {}, not {size}",
                FONT_SIZES.start(),
                FONT_SIZES.end()
            ))
        })
}

impl SpacesConfig {
    /// Reads `[appearance]`, `[editor]`, `[preview]`, `[startup]` and `[keys]`; a missing file gives
    /// the defaults.
    pub fn load_settings(&self) -> Result<Settings, SettingsError> {
        let file = self.file();
        let Some(text) = self.read_text().map_err(|source| SettingsError::Read {
            file: file.clone(),
            source,
        })?
        else {
            return Ok(Settings::default());
        };
        toml::from_str(&text).map_err(|source| SettingsError::Parse { file, source })
    }

    /// Writes `[appearance]`, `[editor]`, `[preview]`, `[startup]` and `[keys]`, keeping everything else in the
    /// config file (the Spaces), creating the config directory if needed.
    pub fn save_settings(&self, settings: &Settings) -> Result<(), SettingsError> {
        let file = self.file();
        let _lock = self.lock().map_err(|source| SettingsError::Write {
            file: file.clone(),
            source,
        })?;
        let mut table = self.read_table().map_err(|e| match e {
            crate::spaces::TableError::Read(source) => SettingsError::Read {
                file: file.clone(),
                source,
            },
            crate::spaces::TableError::Parse(source) => SettingsError::Parse {
                file: file.clone(),
                source,
            },
        })?;
        let ours = toml::Table::try_from(settings).expect("settings always serialise");
        table.extend(ours);
        self.write_table(&table)
            .map_err(|source| SettingsError::Write { file, source })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("can't read the slate config {}: {source}", file.display())]
    Read {
        file: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("the settings in {} are invalid: {source}", file.display())]
    Parse {
        file: std::path::PathBuf,
        source: toml::de::Error,
    },
    #[error("can't write the slate config {}: {source}", file.display())]
    Write {
        file: std::path::PathBuf,
        source: std::io::Error,
    },
}
