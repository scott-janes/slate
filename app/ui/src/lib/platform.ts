// The system slate runs on, for what differs in the window: the key behind
// `cmd` in a shortcut (⌘ on macOS, Ctrl on Linux and Windows), how keys are
// written, and the words for the system's own things. Everything is written
// the Mac's way in the source (`⌘⇧O`); `keysHere` says it as this keyboard
// has it.

export type Os = "mac" | "linux" | "windows";

/** The system `navigator.platform` names; macOS when it says nothing (jsdom). */
export function osOf(platform: string): Os {
  if (/^Win/i.test(platform)) return "windows";
  return /Linux|BSD|X11/i.test(platform) ? "linux" : "mac";
}

let here: Os = osOf(navigator.platform);

export const os = (): Os => here;

/** Pretends to run on `next` (tests); the one before, to put back. */
export function setOs(next: Os): Os {
  const before = here;
  here = next;
  return before;
}

/** The modifier `cmd` stands for: a shortcut's, not one a text field or Vim takes as Ctrl. */
export type CmdKey = "metaKey" | "ctrlKey";
export const cmdKey = (): CmdKey => (here === "mac" ? "metaKey" : "ctrlKey");

/** Whether `e` holds the `cmd` key: ⌘ on macOS, Ctrl elsewhere. */
export const isCmd = (e: KeyboardEvent | MouseEvent): boolean => e[cmdKey()];

const MODIFIERS: Record<string, string> = { "⌘": "Ctrl", "⌃": "Ctrl", "⌥": "Alt", "⇧": "Shift" };
const KEYS: Record<string, string> = { "↵": "Enter", "↩": "Enter", "⏎": "Enter", "⇥": "Tab", "⌫": "Backspace", "⌦": "Delete", "⎋": "Esc" };

/** `text` with its Mac keys (`⌘⇧O`, `⌃C`) as this system writes them (`Ctrl+Shift+O`, `Ctrl+C`); unchanged on macOS. */
export function keysHere(text: string): string {
  if (here === "mac") return text;
  return text.replace(/([⌘⌃⌥⇧]+)([^\s⌘⌃⌥⇧`)]?)/g, (_, mods: string, key: string) =>
    [...new Set([...mods].map((m) => MODIFIERS[m])), ...(key ? [KEYS[key] ?? key] : [])].join("+"),
  );
}

/** What the system calls its things. */
const WORDS = {
  mac: { computer: "Mac", system: "macOS", terminal: "Terminal", bins: "/opt/homebrew/bin, /usr/local/bin, ~/.local/bin" },
  linux: { computer: "computer", system: "desktop", terminal: "your desktop's terminal", bins: "/usr/local/bin, ~/.local/bin, ~/.npm-global/bin" },
  windows: { computer: "PC", system: "Windows", terminal: "Windows Terminal", bins: "npm's, WinGet's and Scoop's folders, ~/.local/bin" },
} as const;
export const words = () => WORDS[here];
