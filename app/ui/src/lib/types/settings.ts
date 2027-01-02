// Settings (slate-core `settings`): appearance, editor, preview, startup,
// keys, notifications and quick capture, and the settings view the app sends.
// Types only, as the app's commands send them; `lib/api.ts` re-exports them.
import type { AgentsSettings } from "./agents";
import type { HistorySettings } from "./history";
import type { ServerSettings } from "./languageServers";

export type ThemeId =
  | "tokyo-night-moon"
  | "tokyo-night-storm"
  | "tokyo-night-night"
  | "tokyo-night-day"
  | "catppuccin-mocha"
  | "catppuccin-latte"
  | "slate-dark"
  | "slate-light";

export type LineWidth = "full" | number;

export type LineNumbers = "absolute" | "relative" | "off";

export type PreviewLayout = "side-by-side" | "hidden" | "preview-only";

/** An action a leader binding runs: a slate-core `LeaderAction` name (`SettingsView.leader_actions`). */
export type LeaderAction = string;

/** A shortcut that works anywhere in the window (slate-core `GlobalAction`). */
export type GlobalAction = "quick-switcher" | "command-palette" | "quick-capture" | "toggle-preview" | "run-agent";

/** What a window shows (slate-core `session::AppMode`); kept per window in the session. */
export type AppMode = "write" | "plan" | "review" | "insights" | "today";

/** How tall the Board's cards are (slate-core `session::Density`); kept per window in the session. */
export type Density = "comfortable" | "compact";

/** How a code review shows the change (slate-core `ReviewStyle`). */
export type ReviewStyle = "diff" | "hunks" | "tour";

/** The `[appearance]`, `[editor]`, `[preview]`, `[startup]` and `[keys]` sections of config.toml. */
export interface Settings {
  appearance: {
    theme: ThemeId;
    /** Left out (or null) for the default font. */
    font_family?: string | null;
    font_size: number;
  };
  editor: {
    vim: boolean;
    line_width: LineWidth;
    line_numbers: LineNumbers;
    /** Show the raw frontmatter in WRITE; off (the default), the header shows it as pills. */
    show_frontmatter: boolean;
  };
  preview: {
    layout: PreviewLayout;
    /** The preview follows the editor's scroll position. */
    scroll_sync: boolean;
  };
  startup: {
    /** The Space that opens first; left out (or null) for the default Space. */
    space?: string | null;
    /** Reopen the last session's windows and their open Pages. */
    restore_session: boolean;
    /** The app mode a window opened fresh (not restored) starts in; TODAY by default. */
    mode?: AppMode;
  };
  keys: {
    /** `"space"` or one character, pressed in Vim normal mode. */
    leader: string;
    /** The keys typed after the leader, by action; `""` is unbound. Every action is present. */
    leader_bindings: Record<LeaderAction, string>;
    /** Global shortcuts such as `"cmd+shift+p"` (modifiers cmd, ctrl, alt, shift in that order); `""` is unbound. */
    shortcuts: Record<GlobalAction, string>;
  };
  /** `[agents]`: the agent runner (slate-core `AgentsSettings`). Left out: the defaults. */
  agents?: AgentsSettings;
  /** `[history]`: auto-commit (slate-core `settings::History`). Left out: the defaults. */
  history?: HistorySettings;
  /** `[notifications]` (slate-core `NotificationSettings`). Left out: the defaults. */
  notifications?: NotificationSettings;
  /** `[semantic]`: `enabled` switched only by `enableSemantic`/`disableSemantic`; `model` saved with the settings (a change re-embeds). */
  semantic?: { enabled: boolean; model: string };
  /** `[updates]` (slate-core `settings::Updates`): the app looks for a newer slate; a server's `slate mcp` installs one. Left out: both on. */
  updates?: { check: boolean; install_without_app: boolean };
  /** `[code_review]` (slate-core `CodeReviewSettings`): how a code review opens (`last_style` is the one to open in when that is `last`; one of over `large` lines opens in the Tour, with `large_in_tour`), whether builds write a tour, and what was changed of the language servers. Left out: the defaults. */
  code_review?: { view: "by-file" | "by-commit"; open_in?: ReviewStyle | "last"; last_style?: ReviewStyle; large_in_tour?: boolean; large?: number; tour?: boolean; servers?: Record<string, ServerSettings> };
}

/** When slate notifies: a Card new to Awaiting you, or an agent run that finished. */
export interface NotificationSettings {
  enabled: boolean;
  /** Spaces that never notify; every other Space does. */
  muted_spaces: string[];
  /** Quiet from `quiet_from` up to `quiet_to` (`HH:MM`, crossing midnight when needed). */
  quiet_hours: boolean;
  quiet_from: string;
  quiet_to: string;
  /** Only priority 1 Cards notify. */
  priority_one_only: boolean;
  /** A finished agent run notifies. */
  agent_runs: boolean;
}

/** Quick capture: a todo onto `todo.md` or a note into the Inbox, of the default Space. */
export interface Capture {
  kind: "todo" | "note";
  text: string;
}

/** Where quick capture saves: a Space and a Page in it. */
export interface CaptureTarget {
  space: string;
  path: string;
}

export interface SettingsView {
  settings: Settings;
  /** Installed font families, sorted. */
  fonts: string[];
  /** The font in use (the chosen one if installed, else the default). */
  font: string;
  /** The font used when none is chosen (Monaspace Neon NF, Monaspace Neon or ui-monospace). */
  default_font: string;
  /** The keybindings' defaults (slate-core `Keys::default`). */
  default_keys: Settings["keys"];
  /** Every setting as slate ships it (slate-core `Settings::default`), for "Reset to defaults". */
  defaults: Settings;
  /** Every leader action, in order: its name, label and default keys. */
  leader_actions: { name: LeaderAction; label: string; keys: string }[];
  /** Names for the first keys of multi-key leader bindings (which-key groups). */
  leader_groups: { prefix: string; label: string }[];
  /** The shortcuts no global shortcut may take (slate's own and macOS's), and what each does. */
  reserved_shortcuts: { shortcut: string; what: string }[];
}
