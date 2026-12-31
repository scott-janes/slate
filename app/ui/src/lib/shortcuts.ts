// Global shortcuts (the `[keys.shortcuts]` settings): what each does, the
// key event a shortcut string such as `cmd+shift+p` stands for, and how it
// shows (⌘⇧P; Ctrl+Shift+P off macOS, where `cmd` is the Ctrl key). The rules for a valid one are slate-core's (`Keys::validate`).
import type { GlobalAction } from "./api";
import { isCmd, keysHere, os } from "./platform";

export const GLOBAL_ACTIONS: Record<GlobalAction, string> = {
  "quick-switcher": "Quick switcher",
  "command-palette": "Command palette",
  "quick-capture": "Quick capture",
  "toggle-preview": "Toggle preview",
  "run-agent": "Run with the default agent",
};

const NAMED: Record<string, string> = {
  " ": "space",
  Enter: "enter",
  Tab: "tab",
  Backspace: "backspace",
  Delete: "delete",
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
  Home: "home",
  End: "end",
  Escape: "escape",
};

/** The key of `e` as a shortcut names it, from the physical key so ⌥ and ⇧ don't change it; null for a lone modifier. */
function keyName(e: KeyboardEvent): string | null {
  if (["Meta", "Control", "Alt", "Shift"].includes(e.key)) return null;
  if (NAMED[e.key]) return NAMED[e.key];
  if (/^F([1-9]|1[0-2])$/.test(e.key)) return e.key.toLowerCase();
  const code = e.code ?? "";
  if (/^Key[A-Z]$/.test(code)) return code.slice(3).toLowerCase();
  if (/^Digit\d$/.test(code)) return code.slice(5);
  return e.key.length === 1 ? e.key.toLowerCase() : null;
}

/**
 * The shortcut `e` is, e.g. `cmd+shift+p`; null without ⌘, Ctrl or Alt, or for
 * a lone modifier. Off macOS Ctrl is `cmd`, and the Super or Windows key is
 * the desktop's.
 */
export function shortcutOf(e: KeyboardEvent): string | null {
  if (!e.metaKey && !e.ctrlKey && !e.altKey) return null;
  const mac = os() === "mac";
  if (!mac && e.metaKey) return null;
  const key = keyName(e);
  if (!key) return null;
  const mods = [isCmd(e) && "cmd", mac && e.ctrlKey && "ctrl", e.altKey && "alt", e.shiftKey && "shift"].filter(Boolean);
  return [...mods, key].join("+");
}

const SYMBOLS: Record<string, string> = {
  cmd: "⌘",
  ctrl: "⌃",
  alt: "⌥",
  shift: "⇧",
  space: "Space",
  enter: "↩",
  tab: "⇥",
  backspace: "⌫",
  delete: "⌦",
  up: "↑",
  down: "↓",
  left: "←",
  right: "→",
  escape: "⎋",
};

/** How a shortcut shows: `cmd+shift+p` → ⌘⇧P (Ctrl+Shift+P off macOS); "" (unbound) → "none". */
export function showShortcut(shortcut: string): string {
  if (!shortcut) return "none";
  const parts = shortcut.endsWith("++") ? [...shortcut.slice(0, -2).split("+"), "+"] : shortcut.split("+");
  const key = parts.pop()!;
  const mods = parts.map((p) => SYMBOLS[p] ?? p).join("");
  return keysHere(mods + (SYMBOLS[key] ?? key.toUpperCase()));
}

/** The global action bound to `e`, if any. */
export function globalActionOf(e: KeyboardEvent, shortcuts: Record<GlobalAction, string>): GlobalAction | null {
  const pressed = shortcutOf(e);
  if (!pressed) return null;
  // A config written on a Mac may say `ctrl`: off macOS that is the same key.
  const same = (k: string) => (os() === "mac" ? k : k.replace(/^(cmd\+)?ctrl\+/, "cmd+"));
  const found = (Object.entries(shortcuts) as [GlobalAction, string][]).find(([, k]) => same(k) === pressed);
  return found?.[0] ?? null;
}
