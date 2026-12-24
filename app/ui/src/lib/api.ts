// The app's Tauri commands (app/src/app.rs), typed. Everything the UI asks
// of slate-core goes through here; component tests fake it with mockIPC.
import { invoke } from "@tauri-apps/api/core";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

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

/** An action a leader binding runs (slate-core `LeaderAction`). */
export type LeaderAction =
  | "toggle-tree"
  | "quick-switcher"
  | "search"
  | "recent-pages"
  | "resume-search"
  | "history"
  | "close-page"
  | "board"
  | "today"
  | "toggle-preview"
  | "copy-for-claude"
  | "mode-write"
  | "mode-plan"
  | "mode-review"
  | "mode-insights"
  | "mode-today"
  | "zen";

/** What a window shows (slate-core `session::AppMode`); kept per window in the session. */
export type AppMode = "write" | "plan" | "review" | "insights" | "today";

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
  };
  keys: {
    /** `"space"` or one character, pressed in Vim normal mode. */
    leader: string;
    /** The keys typed after the leader, by action; `""` is unbound. Every action is present. */
    leader_bindings: Record<LeaderAction, string>;
  };
}

export interface SettingsView {
  settings: Settings;
  /** Installed font families, sorted. */
  fonts: string[];
  /** The font in use (the chosen one if installed, else the default). */
  font: string;
  /** The font used when none is chosen (Monaspace Neon NF, Monaspace Neon or ui-monospace). */
  default_font: string;
}

/** The Space shown in this window. */
export interface SpaceView {
  name: string;
  /** The Space's folder. */
  path: string;
  /** Whether the folder is there; if not, the app offers to create it. */
  exists: boolean;
  /** Space-relative Page paths, sorted. */
  pages: string[];
  /** Every folder, empty ones included, sorted. */
  folders: string[];
  /** The Page to reopen: the one this window had open last session. */
  page: string | null;
  /** This window's app mode, from the session. */
  mode: AppMode;
}

/** What `slate mcp` (Claude) may do in a Space. */
export type McpAccess = "read-write" | "read-only";

/** A configured Space, for the switcher and Settings. */
export interface SpaceInfo {
  name: string;
  path: string;
  default: boolean;
  mcp: McpAccess;
  exists: boolean;
}

export interface ToggledTask {
  /** The box is now ticked. */
  done: boolean;
  /** The Page's whole text as written. */
  text: string;
}

/** What became of a save: written, or refused because the Page changed on disk since the text it was based on. */
export type Saved = { kind: "saved" } | { kind: "changed"; /** The Page's text on disk now. */ disk: string };

/** A Space's git state (slate-core `git::GitState`). */
export interface GitState {
  branch: string;
  /** Pages changed, new, deleted or renamed since the last commit. */
  uncommitted: number;
  /** Those Pages, Space-relative, sorted by path. */
  pages: GitPage[];
}

/** An uncommitted Page (slate-core `git::GitPage`). */
export interface GitPage {
  path: string;
  status: "modified" | "new" | "deleted" | "renamed";
}

/** What is still open on a Page (slate-core `cards::OpenCounts`). */
export interface OpenCounts {
  /** Cards with an unticked box. */
  cards: number;
  /** A grill round's unticked questions. */
  questions: number;
}

/** A batch of Pages changed outside slate in one Space. */
export interface PageChanges {
  space: string;
  changes: PageChange[];
}

/** A Page changed outside slate (slate-core `watcher::Change`). */
export interface PageChange {
  /** Space-relative path. */
  path: string;
  kind: "added" | "changed" | "removed";
  origin: "own" | "outside";
}

/** The Tauri event the app sends each debounced batch of outside changes on. */
export const PAGE_CHANGES_EVENT = "page-changes";

export const api = {
  /** This window's Space. */
  space: () => invoke<SpaceView>("space"),
  spaces: () => invoke<SpaceInfo[]>("spaces"),
  /** Opens a Space in its own window (the one showing it, or a new one). */
  openSpace: (name: string) => invoke<void>("open_space", { name }),
  /** Shows a Space in this window; null if another window showed it and came forward. */
  switchSpace: (name: string) => invoke<SpaceView | null>("switch_space", { name }),
  /** Creates this window's Space folder and `git init`s it. */
  createSpace: () => invoke<SpaceView>("create_space"),
  addSpace: (name: string, path: string) => invoke<SpaceInfo[]>("add_space", { name, path }),
  setMcpAccess: (name: string, access: McpAccess) => invoke<SpaceInfo[]>("set_mcp_access", { name, access }),
  /** The system folder picker; null if cancelled. */
  pickFolder: () => invoke<string | null>("pick_folder"),
  /** Records the Page open in this window, for the next session. */
  setOpenPage: (path: string | null) => invoke<void>("set_open_page", { path }),
  /** Records this window's app mode, for the next session. */
  setMode: (mode: AppMode) => invoke<void>("set_mode", { mode }),
  // The Page commands name the Space they mean: the app refuses them if
  // the window shows another Space by the time they arrive.
  readPage: (space: string, path: string) => invoke<string>("read_page", { space, path }),
  /** Saves `text` unless the Page on disk no longer reads `base`, the text the edits were made from. */
  savePage: (space: string, path: string, base: string, text: string) =>
    invoke<Saved>("save_page", { space, path, base, text }),
  /** Ticks or unticks the task on 1-based `line`, which must still read `text`. */
  toggleTask: (space: string, path: string, line: number, text: string) =>
    invoke<ToggledTask>("toggle_task", { space, path, line, text }),
  /** Makes a new, empty Page; refused if one is there. */
  createPage: (space: string, path: string) => invoke<void>("create_page", { space, path }),
  /** Renames or moves a Page; refused onto a Page that is there. */
  movePage: (space: string, from: string, to: string) => invoke<void>("move_page", { space, from, to }),
  deletePage: (space: string, path: string) => invoke<void>("delete_page", { space, path }),
  createFolder: (space: string, path: string) => invoke<void>("create_folder", { space, path }),
  /** Keeps `text`, a conflict's side about to be dropped, in the Space's cache folder; returns the file. */
  keepConflict: (space: string, path: string, text: string) =>
    invoke<string>("keep_conflict", { space, path, text }),
  /** This window's Space's git branch and uncommitted Pages; null when it isn't a git repo. */
  gitState: () => invoke<GitState | null>("git_state"),
  /** The open Cards and grill questions in `text`, the Page at `path`. */
  pageCounts: (path: string, text: string) => invoke<OpenCounts>("page_counts", { path, text }),
  /** The system clipboard's text. */
  clipboardText: () => invoke<string>("clipboard_text"),
  setClipboardText: (text: string) => invoke<void>("set_clipboard_text", { text }),
  settings: () => invoke<SettingsView>("settings"),
  saveSettings: (settings: Settings) => invoke<SettingsView>("save_settings", { settings }),
  /** Calls `handler` with each batch of Pages changed outside slate in this window's Space (sent to this window only). */
  onPageChanges: (handler: (changes: PageChanges) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<PageChanges>(PAGE_CHANGES_EVENT, (e) => handler(e.payload)),
};

/** The CSS generic family for the system monospace font (matches slate-core). */
export const SYSTEM_MONOSPACE = "ui-monospace";
