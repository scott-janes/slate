// A click that runs a key's action presses that key: a footer hint, a
// which-key entry or a menu item sends the same keydown the keyboard would,
// from where the keyboard would (the focused row, else the clicked thing),
// so the window's `routeKey` and the view's own key table run it. The click
// and the key can't drift apart: there is one path.

import { cmdKey } from "./platform";

/** Named keys as hints write them (`<cr>`, `<esc>`, …), and the `KeyboardEvent.key` they are. */
const NAMED: Record<string, string> = {
  cr: "Enter",
  enter: "Enter",
  esc: "Escape",
  space: " ",
  bs: "Backspace",
  tab: "Tab",
  up: "ArrowUp",
  down: "ArrowDown",
  left: "ArrowLeft",
  right: "ArrowRight",
};

/** Symbols macOS writes for keys and modifiers (`⌃C`, `⌘↵`); `⌘` presses Ctrl off macOS. */
const SYMBOLS: Record<string, string> = { "↵": "Enter", "⏎": "Enter", "⎋": "Escape" };
const MODIFIERS: Record<string, () => keyof KeyboardEventInit> = { "⌃": () => "ctrlKey", "⌘": cmdKey, "⌥": () => "altKey", "⇧": () => "shiftKey" };

/**
 * The keydowns `keys` stands for, in order: `]c` is `]` then `c`, `<c-y>`
 * is Ctrl+Y, `<c-enter>` Ctrl+Enter, `<cr>` Enter, `SPC g d` the leader
 * then `g` `d`, `⌃C` Ctrl+C.
 */
export function keyEvents(keys: string): KeyboardEventInit[] {
  const out: KeyboardEventInit[] = [];
  let mods: KeyboardEventInit = {};
  let rest = keys.trim();
  if (rest.startsWith("SPC")) {
    out.push({ key: " " });
    rest = rest.slice(3).replace(/\s+/g, "");
  }
  while (rest) {
    const named = /^<([a-zA-Z]+(?:-[a-zA-Z0-9]+)*)>/.exec(rest);
    if (named) {
      const parts = named[1].split("-");
      const name = parts.pop()!;
      const init: KeyboardEventInit = { key: NAMED[name.toLowerCase()] ?? name };
      for (const p of parts) {
        if (p === "c") init.ctrlKey = true;
        else if (p === "s") init.shiftKey = true;
        else if (p === "m" || p === "a") init.altKey = true;
        else if (p === "d") init.metaKey = true;
      }
      out.push(init);
      rest = rest.slice(named[0].length);
      continue;
    }
    const ch = [...rest][0];
    rest = rest.slice(ch.length);
    if (ch in MODIFIERS) {
      mods = { ...mods, [MODIFIERS[ch]()]: true };
      continue;
    }
    const key = SYMBOLS[ch] ?? ch;
    // ⌃C is Ctrl with the letter as typed (c).
    out.push({ ...mods, key: mods.ctrlKey && key.length === 1 ? key.toLowerCase() : key });
    mods = {};
  }
  return out;
}

/**
 * The keys a hint shows, one per alternative: `j/k` → `j`, `k`; `h l` →
 * `h`, `l`; `[ ]`; `<cr>/l`; a range (`1-6`) is its first key; a sequence
 * (`]c`, `gp`, `SPC g d`) is one.
 */
export function hintKeys(shown: string): string[] {
  const s = shown.trim();
  if (s.startsWith("SPC") || s === "/" || s === " ") return [s];
  const range = /^(\w)-(\w)$/.exec(s);
  if (range) return [range[1]];
  const parts = s.split(/\s+/).flatMap((p) => (p === "/" ? [p] : p.split("/").filter(Boolean)));
  return parts.length ? parts : [s];
}

/** Sends the keydowns for `keys` from `target` (bubbling, as the keyboard's would); true if the last was taken (its default prevented). */
export function press(target: EventTarget, keys: string): boolean {
  let taken = false;
  for (const init of keyEvents(keys)) {
    taken = !target.dispatchEvent(new KeyboardEvent("keydown", { ...init, bubbles: true, cancelable: true }));
  }
  return taken;
}

/**
 * Presses `keys` for a click on `from`: from the focused element when it is
 * inside the same keys scope (the nearest `[data-key-scope]`, so a sidebar
 * acts on its focused row), else from `from` itself.
 */
export function pressFrom(from: HTMLElement, keys: string): void {
  const scope = from.closest("[data-key-scope]");
  const active = document.activeElement;
  const target = scope && active instanceof HTMLElement && scope.contains(active) ? active : from;
  press(target, keys);
}

/** A click that presses `keys` from the button clicked. */
export const pressing = (keys: string) => (e: MouseEvent) => pressFrom(e.currentTarget as HTMLElement, keys);
