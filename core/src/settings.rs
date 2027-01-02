//! App settings: `[appearance]`, `[editor]`, `[preview]`, `[startup]`, `[keys]`, `[agents]`, `[notifications]`, `[history]`, `[semantic]`, `[updates]` and `[code_review]` in the same
//! `config.toml` as the Spaces (see `spaces`). Every key is optional; a
//! missing file or key takes the default. Saving rewrites only these
//! sections.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::platform::Os;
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
    #[serde(default)]
    pub agents: crate::agents::AgentsSettings,
    #[serde(default)]
    pub notifications: crate::notify::NotificationSettings,
    #[serde(default)]
    pub history: History,
    #[serde(default)]
    pub semantic: crate::semantic::SemanticSettings,
    #[serde(default)]
    pub updates: Updates,
    #[serde(default)]
    pub code_review: crate::code_review::CodeReviewSettings,
}

/// `[updates]`: looking for a newer slate (`crate::update`), once a day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    /// The app says when there is one. It installs it only when told to.
    pub check: bool,
    /// `slate mcp` installs it itself, in the background and for the next
    /// session: only the slate of a server, which has no app to ask.
    pub install_without_app: bool,
}

impl Default for Updates {
    fn default() -> Self {
        Self {
            check: true,
            install_without_app: true,
        }
    }
}

/// `[history]`: auto-commit. Each Space's Pages are committed once no
/// change has come for `quiet_seconds` (at least 5), unless the Space is in
/// `off`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub quiet_seconds: u32,
    /// Spaces (by name) slate never commits.
    pub off: Vec<String>,
    /// Spaces (by name) slate syncs by itself: after it commits, at start
    /// and every few minutes. None until you ask, since a sync pushes the
    /// whole branch. (An older slate's `auto_sync = true` is ignored.)
    pub auto_sync_spaces: Vec<String>,
    /// `slate mcp` syncs those Spaces itself, in the background: for a
    /// computer where the app isn't open to do it (a server). Off elsewhere,
    /// where `slate mcp` never asks a remote for anything.
    pub sync_without_app: bool,
}

impl Default for History {
    fn default() -> Self {
        Self {
            quiet_seconds: crate::history::DEFAULT_QUIET.as_secs() as u32,
            off: Vec::new(),
            auto_sync_spaces: Vec::new(),
            sync_without_app: false,
        }
    }
}

impl History {
    /// The quiet period, at least 5 seconds.
    pub fn quiet(&self) -> std::time::Duration {
        std::time::Duration::from_secs(u64::from(self.quiet_seconds.max(5)))
    }

    /// Whether slate syncs the Space `space` with its remote by itself.
    pub fn auto_sync(&self, space: &str) -> bool {
        self.auto_sync_spaces.iter().any(|s| s == space)
    }

    /// Whether slate commits the Space `space`'s Pages.
    pub fn auto_commit(&self, space: &str) -> bool {
        !self.off.iter().any(|s| s == space)
    }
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
    /// Sync the Space's branch with its remote (pull ff-only, then push).
    Sync,
    ClosePage,
    Board,
    Today,
    TogglePreview,
    CopyForClaude,
    /// "Copy link": the open Page's stable `slate://` link.
    CopyLink,
    /// `<absolute path>#L<line>` (a range in visual mode), for an agent.
    CopyFileRef,
    /// The visual selection as a fenced block headed `<path>:<a>-<b>`.
    CopyCode,
    /// Switch the window to an app mode (`session::AppMode`).
    ModeWrite,
    ModePlan,
    ModeReview,
    /// INSIGHTS: a mode, but not a mode tab (`SPC t i`, the palette, Settings).
    ModeInsights,
    ModeToday,
    /// Zen: the sidebar down to its rail, the buffer centred.
    Zen,
    CommandPalette,
    /// Harpoon: pin the open Page, open the pin menu, jump to pin 1-4.
    HarpoonAdd,
    HarpoonMenu,
    #[serde(rename = "harpoon-1")]
    Harpoon1,
    #[serde(rename = "harpoon-2")]
    Harpoon2,
    #[serde(rename = "harpoon-3")]
    Harpoon3,
    #[serde(rename = "harpoon-4")]
    Harpoon4,
    NewFromTemplate,
    NewTemplate,
    /// Open Settings (`SPC ,`).
    Settings,
    /// Open Help, the bundled docs (`SPC ?`; also F1).
    Help,
    /// Run the open Page's next sw step with the default agent (`SPC a a`).
    AgentRun,
    /// Pick the agent, then run (`SPC a s`).
    AgentPick,
    /// Run with options… on a plan: pick its tickets, mode, agent and
    /// session (`SPC a o`).
    AgentRunOptions,
    /// Show or hide the Agent panel (`SPC a p`).
    AgentPanel,
    /// REVIEW's diff side by side or inline (`SPC g d`).
    DiffInline,
    /// A code review's next style: Diff, Hunks, Tour (`SPC g v`).
    ReviewStyle,
    /// Write (or open) this week's review page (`SPC t w`).
    WeeklyReview,
    /// Tidy the open Page with prettier's markdown formatter (`SPC =`).
    Format,
}

impl LeaderAction {
    pub const ALL: [Self; 40] = [
        Self::ToggleTree,
        Self::QuickSwitcher,
        Self::Search,
        Self::RecentPages,
        Self::ResumeSearch,
        Self::History,
        Self::Sync,
        Self::ClosePage,
        Self::Board,
        Self::Today,
        Self::TogglePreview,
        Self::CopyForClaude,
        Self::CopyLink,
        Self::CopyFileRef,
        Self::CopyCode,
        Self::ModeWrite,
        Self::ModePlan,
        Self::ModeReview,
        Self::ModeInsights,
        Self::ModeToday,
        Self::Zen,
        Self::CommandPalette,
        Self::HarpoonAdd,
        Self::HarpoonMenu,
        Self::Harpoon1,
        Self::Harpoon2,
        Self::Harpoon3,
        Self::Harpoon4,
        Self::NewFromTemplate,
        Self::NewTemplate,
        Self::Settings,
        Self::Help,
        Self::AgentRun,
        Self::AgentPick,
        Self::AgentRunOptions,
        Self::AgentPanel,
        Self::DiffInline,
        Self::ReviewStyle,
        Self::WeeklyReview,
        Self::Format,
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
            Self::Sync => "sync",
            Self::ClosePage => "close-page",
            Self::Board => "board",
            Self::Today => "today",
            Self::TogglePreview => "toggle-preview",
            Self::CopyForClaude => "copy-for-claude",
            Self::CopyLink => "copy-link",
            Self::CopyFileRef => "copy-file-ref",
            Self::CopyCode => "copy-code",
            Self::ModeWrite => "mode-write",
            Self::ModePlan => "mode-plan",
            Self::ModeReview => "mode-review",
            Self::ModeInsights => "mode-insights",
            Self::ModeToday => "mode-today",
            Self::Zen => "zen",
            Self::CommandPalette => "command-palette",
            Self::HarpoonAdd => "harpoon-add",
            Self::HarpoonMenu => "harpoon-menu",
            Self::Harpoon1 => "harpoon-1",
            Self::Harpoon2 => "harpoon-2",
            Self::Harpoon3 => "harpoon-3",
            Self::Harpoon4 => "harpoon-4",
            Self::NewFromTemplate => "new-from-template",
            Self::NewTemplate => "new-template",
            Self::Settings => "settings",
            Self::Help => "help",
            Self::AgentRun => "agent-run",
            Self::AgentPick => "agent-pick",
            Self::AgentRunOptions => "agent-run-options",
            Self::AgentPanel => "agent-panel",
            Self::DiffInline => "diff-inline",
            Self::ReviewStyle => "review-style",
            Self::WeeklyReview => "weekly-review",
            Self::Format => "format",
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
            Self::Sync => "gs",
            Self::ClosePage => "q",
            Self::Board => "bb",
            Self::Today => "bt",
            Self::TogglePreview => "p",
            Self::CopyForClaude => "c",
            Self::CopyLink => "yy",
            Self::CopyFileRef => "yf",
            Self::CopyCode => "yc",
            Self::ModeWrite => "1",
            Self::ModePlan => "2",
            Self::ModeReview => "3",
            Self::ModeInsights => "ti",
            Self::ModeToday => "4",
            Self::Zen => "z",
            Self::CommandPalette => ":",
            Self::HarpoonAdd => "ha",
            Self::HarpoonMenu => "hh",
            Self::Harpoon1 => "h1",
            Self::Harpoon2 => "h2",
            Self::Harpoon3 => "h3",
            Self::Harpoon4 => "h4",
            Self::NewFromTemplate => "nt",
            Self::NewTemplate => "nT",
            Self::Settings => ",",
            Self::Help => "?",
            Self::AgentRun => "aa",
            Self::AgentPick => "as",
            Self::AgentRunOptions => "ao",
            Self::AgentPanel => "ap",
            Self::DiffInline => "gd",
            Self::ReviewStyle => "gv",
            Self::WeeklyReview => "tw",
            Self::Format => "=",
        }
    }
}

impl LeaderAction {
    /// What the action is called in the which-key popup, the palette and
    /// the Keybindings screen.
    pub fn label(self) -> &'static str {
        match self {
            Self::ToggleTree => "Sidebar",
            Self::QuickSwitcher => "Quick switcher",
            Self::Search => "Search all Pages",
            Self::RecentPages => "Open or recent Pages",
            Self::ResumeSearch => "Resume last search",
            Self::History => "History",
            Self::Sync => "Sync",
            Self::ClosePage => "Close Page",
            Self::Board => "Board",
            Self::Today => "Today",
            Self::TogglePreview => "Toggle preview",
            Self::CopyForClaude => "Copy for Claude",
            Self::CopyLink => "Copy link",
            Self::CopyFileRef => "Copy file:line reference",
            Self::CopyCode => "Copy selection as code block",
            Self::ModeWrite => "WRITE",
            Self::ModePlan => "BOARD",
            Self::ModeReview => "REVIEW",
            Self::ModeInsights => "Insights",
            Self::ModeToday => "TODAY",
            Self::Zen => "Zen",
            Self::CommandPalette => "Command palette",
            Self::HarpoonAdd => "Pin this Page",
            Self::HarpoonMenu => "Pins menu",
            Self::Harpoon1 => "Pin 1",
            Self::Harpoon2 => "Pin 2",
            Self::Harpoon3 => "Pin 3",
            Self::Harpoon4 => "Pin 4",
            Self::NewFromTemplate => "New from template",
            Self::NewTemplate => "New template",
            Self::Settings => "Settings",
            Self::Help => "Help",
            Self::AgentRun => "Run with the default agent",
            Self::AgentPick => "Run with an agent…",
            Self::AgentRunOptions => "Run with options…",
            Self::AgentPanel => "Agent panel",
            Self::DiffInline => "Diff inline / side by side",
            Self::ReviewStyle => "Code review as Diff / Hunks / Tour",
            Self::WeeklyReview => "Weekly review",
            Self::Format => "Format Page",
        }
    }
}

/// Names for the first keys of multi-key leader bindings (which-key
/// groups), by the default bindings.
pub const LEADER_GROUPS: [(&str, &str); 8] = [
    ("a", "Agents"),
    ("f", "Find"),
    ("g", "History"),
    ("b", "Board"),
    ("h", "Harpoon"),
    ("n", "New"),
    ("t", "Insights"),
    ("y", "Copy"),
];

/// Bindings slate once had by default that now clash with a newer one:
/// a saved binding still on one of these reads as the action's default.
/// (`SPC y` was Copy link until it became the Copy group; INSIGHTS was
/// `SPC 4` and TODAY `SPC 5` until INSIGHTS left the mode tabs.)
const RETIRED_DEFAULTS: [(LeaderAction, &str); 3] = [
    (LeaderAction::CopyLink, "y"),
    (LeaderAction::ModeInsights, "4"),
    (LeaderAction::ModeToday, "5"),
];

/// A shortcut that works anywhere in the window (with ⌘, Ctrl or Alt), not
/// after the leader.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GlobalAction {
    QuickSwitcher,
    CommandPalette,
    /// Quick capture: also a system-wide shortcut, from any app.
    QuickCapture,
    TogglePreview,
    /// Run the open Page's next sw step with the default agent.
    RunAgent,
}

impl GlobalAction {
    pub const ALL: [Self; 5] = [
        Self::QuickSwitcher,
        Self::CommandPalette,
        Self::QuickCapture,
        Self::TogglePreview,
        Self::RunAgent,
    ];

    /// The name in config.toml and over IPC.
    pub fn name(self) -> &'static str {
        match self {
            Self::QuickSwitcher => "quick-switcher",
            Self::CommandPalette => "command-palette",
            Self::QuickCapture => "quick-capture",
            Self::TogglePreview => "toggle-preview",
            Self::RunAgent => "run-agent",
        }
    }

    pub fn default_shortcut(self) -> &'static str {
        match self {
            Self::QuickSwitcher => "cmd+p",
            Self::CommandPalette => "cmd+shift+p",
            Self::QuickCapture => "cmd+shift+space",
            Self::TogglePreview => "cmd+\\",
            Self::RunAgent => "cmd+enter",
        }
    }
}

/// slate's fixed shortcuts (the app's, the grill's and the picker's) and
/// the system's editing ones, which no global shortcut may take: what each
/// does. The Keybindings screen lists them (`SettingsView`).
pub const RESERVED_SHORTCUTS: [(&str, &str); 26] = [
    ("cmd+,", "Settings"),
    ("cmd+shift+o", "the Space switcher"),
    ("ctrl+h", "focus the pane left"),
    (
        "ctrl+j",
        "focus the pane below, or the picker's next result",
    ),
    (
        "ctrl+k",
        "focus the pane above, or the picker's previous result",
    ),
    ("ctrl+l", "focus the pane right"),
    ("ctrl+o", "jump back"),
    (
        "ctrl+s",
        "save the grill answer, or switch the search picker between text and semantic",
    ),
    ("ctrl+y", "accept the grill suggestion"),
    (
        "ctrl+enter",
        "send a fully answered grill round's answers to its agent",
    ),
    (
        "ctrl+c",
        "ask Claude to rephrase a grill question, stop the Agent panel's run, or close the picker",
    ),
    (
        "ctrl+n",
        "the next grill question, or the picker's next prompt in history",
    ),
    (
        "ctrl+p",
        "the previous grill question, or the picker's previous prompt in history",
    ),
    ("ctrl+v", "the picker's open in place (no splits yet)"),
    ("ctrl+x", "the picker's open in place (no splits yet)"),
    ("ctrl+u", "scroll the picker's preview up"),
    ("ctrl+d", "scroll the picker's preview down"),
    (
        "ctrl+q",
        "open the picker's marked Pages as the Buffers list",
    ),
    ("cmd+q", "Quit"),
    ("cmd+w", "Close window"),
    ("cmd+a", "Select all"),
    ("cmd+c", "Copy"),
    ("cmd+v", "Paste"),
    ("cmd+x", "Cut"),
    ("cmd+z", "Undo"),
    ("cmd+shift+z", "Redo"),
];

const MODIFIERS: [&str; 4] = ["cmd", "ctrl", "alt", "shift"];
const NAMED_KEYS: [&str; 12] = [
    "space",
    "enter",
    "tab",
    "backspace",
    "delete",
    "up",
    "down",
    "left",
    "right",
    "home",
    "end",
    "escape",
];

/// Whether two shortcuts are the same keys on `os`: off macOS `cmd` and
/// `ctrl` are both the Ctrl key.
fn same_keys(os: Os, a: &str, b: &str) -> bool {
    let key = |s: &str| match s.strip_prefix("cmd+") {
        Some(rest) => format!("ctrl+{}", rest.strip_prefix("ctrl+").unwrap_or(rest)),
        None => s.to_string(),
    };
    a == b || (os != Os::Mac && key(a) == key(b))
}

/// Why `shortcut` isn't a valid global shortcut, if it isn't: modifiers
/// from cmd, ctrl, alt, shift in that order (at least one of the first
/// three), then `+` and one key: a character, `space`, `enter`, `tab`, an
/// arrow, … or `f1`–`f12`.
fn shortcut_problem(shortcut: &str) -> Option<String> {
    let parts: Vec<&str> = shortcut.split('+').collect();
    // A `+` key: the last part is empty after a trailing `+`.
    let (mods, key) = match parts.as_slice() {
        [mods @ .., "", ""] => (mods, "+"),
        [mods @ .., key] => (mods, *key),
        [] => return Some("it is empty".to_string()),
    };
    let order: Vec<usize> = mods
        .iter()
        .map(|m| MODIFIERS.iter().position(|x| x == m).unwrap_or(usize::MAX))
        .collect();
    if order.contains(&usize::MAX) {
        return Some("its modifiers must be cmd, ctrl, alt or shift".to_string());
    }
    if order.windows(2).any(|w| w[0] >= w[1]) {
        return Some(
            "write its modifiers once each, in the order cmd, ctrl, alt, shift".to_string(),
        );
    }
    if !order.iter().any(|i| *i < 3) {
        return Some("it needs cmd, ctrl or alt, or it would take a key you type".to_string());
    }
    let one_char =
        key.chars().count() == 1 && !key.chars().any(|c| c.is_uppercase() || c.is_whitespace());
    let function = key
        .strip_prefix('f')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=12).contains(&n));
    if !one_char && !function && !NAMED_KEYS.contains(&key) {
        return Some(format!("`{key}` isn't a key slate knows"));
    }
    None
}

/// Keybindings: the leader (`"space"` or one character, pressed in Vim
/// normal mode) and the keys typed after it for each action. Every action
/// is always present: one left out of config.toml takes its default, and
/// `""` unbinds it. No binding may be the start of another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Keys {
    pub leader: String,
    pub leader_bindings: BTreeMap<LeaderAction, String>,
    /// The global shortcuts (`[keys.shortcuts]`), e.g. `"cmd+shift+p"`;
    /// `""` unbinds one.
    pub shortcuts: BTreeMap<GlobalAction, String>,
}

impl Default for Keys {
    fn default() -> Self {
        Self {
            leader: "space".to_string(),
            leader_bindings: LeaderAction::ALL
                .iter()
                .map(|a| (*a, a.default_keys().to_string()))
                .collect(),
            shortcuts: GlobalAction::ALL
                .iter()
                .map(|a| (*a, a.default_shortcut().to_string()))
                .collect(),
        }
    }
}

impl Keys {
    /// Refuses keys that couldn't all be typed: a bad leader, two actions
    /// on the same keys or one binding the start of another, a malformed
    /// global shortcut, two on the same keys, or one slate or the
    /// system already uses. The message names the actions.
    pub fn validate(&self) -> Result<(), String> {
        self.validate_on(Os::HERE)
    }

    /// [`Self::validate`] on `os`: off macOS `cmd` is the Ctrl key, so `cmd+j`
    /// takes `ctrl+j`'s keys. The defaults may share a key with a view's own
    /// (Ctrl+P in the picker), which the view keeps.
    pub fn validate_on(&self, os: Os) -> Result<(), String> {
        self.check()?;
        let bound: Vec<(&GlobalAction, &String)> = self
            .shortcuts
            .iter()
            .filter(|(_, k)| !k.is_empty())
            .collect();
        for (i, (a, ka)) in bound.iter().enumerate() {
            if let Some(problem) = shortcut_problem(ka) {
                return Err(format!(
                    "shortcut {} (\"{ka}\") isn't valid: {problem}",
                    a.name()
                ));
            }
            if let Some((_, what)) = RESERVED_SHORTCUTS.iter().find(|(k, _)| {
                same_keys(os, k, ka) && (os == Os::Mac || ka.as_str() != a.default_shortcut())
            }) {
                return Err(format!(
                    "shortcut {} (\"{ka}\") is already {what}",
                    a.name()
                ));
            }
            if let Some((b, _)) = bound[i + 1..].iter().find(|(_, kb)| same_keys(os, kb, ka)) {
                return Err(format!(
                    "shortcuts {} and {} are both \"{ka}\"",
                    a.name(),
                    b.name()
                ));
            }
        }
        Ok(())
    }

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
            #[serde(default)]
            shortcuts: BTreeMap<GlobalAction, String>,
        }
        let raw = Raw::deserialize(d)?;
        let mut keys = Keys::default();
        if let Some(leader) = raw.leader {
            keys.leader = leader;
        }
        keys.leader_bindings.extend(
            raw.leader_bindings
                .into_iter()
                .filter(|(action, k)| !RETIRED_DEFAULTS.contains(&(*action, k.as_str()))),
        );
        keys.shortcuts.extend(raw.shortcuts);
        // As a Mac has them, so a config from (or for) one still loads; saving is checked for this system.
        keys.validate_on(Os::Mac)
            .map_err(serde::de::Error::custom)?;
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
    /// Show a Page's raw frontmatter in WRITE; off, the header shows it
    /// as pills and the YAML is a click (or `zf`) away.
    pub show_frontmatter: bool,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            vim: true,
            line_width: LineWidth::Full,
            line_numbers: LineNumbers::Relative,
            show_frontmatter: false,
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
    /// Keys that don't pass [`Keys::validate`] are refused, writing nothing.
    pub fn save_settings(&self, settings: &Settings) -> Result<(), SettingsError> {
        settings.keys.validate().map_err(SettingsError::Keys)?;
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
    #[error("{0}")]
    Keys(String),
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
