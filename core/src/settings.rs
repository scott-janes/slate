//! App settings: `[appearance]`, `[editor]`, `[preview]` and `[startup]` in the same
//! `config.toml` as the Spaces (see `spaces`). Every key is optional; a
//! missing file or key takes the default. Saving rewrites only these
//! sections.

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
}

impl Default for Startup {
    fn default() -> Self {
        Self {
            space: None,
            restore_session: true,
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
    /// Reads `[appearance]`, `[editor]`, `[preview]` and `[startup]`; a missing file gives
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

    /// Writes `[appearance]`, `[editor]`, `[preview]` and `[startup]`, keeping everything else in the
    /// config file (the Spaces), creating the config directory if needed.
    pub fn save_settings(&self, settings: &Settings) -> Result<(), SettingsError> {
        let file = self.file();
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
