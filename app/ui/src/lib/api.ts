// The app's Tauri commands (app/src/app.rs), typed. Everything the UI asks
// of slate-core goes through here; component tests fake it with mockIPC.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type ThemeId =
  | "tokyo-night-moon"
  | "tokyo-night-storm"
  | "tokyo-night-night"
  | "tokyo-night-day"
  | "catppuccin-mocha"
  | "catppuccin-latte";

export type LineWidth = "full" | number;
export type LineNumbers = "absolute" | "relative" | "off";
export type PreviewLayout = "side-by-side" | "hidden" | "preview-only";

/** The `[appearance]`, `[editor]` and `[preview]` sections of config.toml. */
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

export interface SpaceView {
  name: string;
  /** Space-relative Page paths, sorted. */
  pages: string[];
}

export interface ToggledTask {
  /** The box is now ticked. */
  done: boolean;
  /** The Page's whole text as written. */
  text: string;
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
  space: () => invoke<SpaceView>("space"),
  readPage: (path: string) => invoke<string>("read_page", { path }),
  savePage: (path: string, text: string) => invoke<void>("save_page", { path, text }),
  /** Ticks or unticks the task on 1-based `line`, which must still read `text`. */
  toggleTask: (path: string, line: number, text: string) =>
    invoke<ToggledTask>("toggle_task", { path, line, text }),
  settings: () => invoke<SettingsView>("settings"),
  saveSettings: (settings: Settings) => invoke<SettingsView>("save_settings", { settings }),
  /** Calls `handler` with each batch of Pages changed outside slate. */
  onPageChanges: (handler: (changes: PageChange[]) => void): Promise<UnlistenFn> =>
    listen<PageChange[]>(PAGE_CHANGES_EVENT, (e) => handler(e.payload)),
};

/** The CSS generic family for the system monospace font (matches slate-core). */
export const SYSTEM_MONOSPACE = "ui-monospace";
