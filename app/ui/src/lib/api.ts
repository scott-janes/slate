// The app's Tauri commands (app/src/app.rs), typed. Everything the UI asks
// of slate-core goes through here; component tests fake it with mockIPC.
import { invoke } from "@tauri-apps/api/core";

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

export const api = {
  space: () => invoke<SpaceView>("space"),
  readPage: (path: string) => invoke<string>("read_page", { path }),
  savePage: (path: string, text: string) => invoke<void>("save_page", { path, text }),
  /** Ticks or unticks the task on 1-based `line`, which must still read `text`. */
  toggleTask: (path: string, line: number, text: string) =>
    invoke<ToggledTask>("toggle_task", { path, line, text }),
  settings: () => invoke<SettingsView>("settings"),
  saveSettings: (settings: Settings) => invoke<SettingsView>("save_settings", { settings }),
};

/** The CSS generic family for the system monospace font (matches slate-core). */
export const SYSTEM_MONOSPACE = "ui-monospace";
