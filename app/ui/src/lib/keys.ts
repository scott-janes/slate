// Keys for the app rather than the editor, with Vim on (as in the user's
// Neovim setup): the leader and the keys typed after it, which run a
// handler from `LeaderHandlers`, and <C-h/j/k/l> moving focus to the pane
// left, below, above or right.
import type { Settings } from "./api";
import { isCmd, os } from "./platform";
import { LEADER_POPUP_MS, type LeaderHandlers, type LeaderLabels, isLeaderKey, leaderStep } from "./leader";

/** The panes <C-h/j/k/l> move between: the sidebar, WRITE's editor and preview, or another mode's view. */
export type Pane = "tree" | "editor" | "preview" | "view";

/** The pane in the direction of `key` (h left, j below, k above, l right) from `here`, if there is one. */
export function paneTowards(rows: Pane[][], here: Pane | null, key: "h" | "j" | "k" | "l"): Pane | null {
  const row = rows.findIndex((r) => here !== null && r.includes(here));
  if (row === -1) return rows.flat()[0] ?? null;
  const col = rows[row].indexOf(here as Pane);
  switch (key) {
    case "h":
      return rows[row][col - 1] ?? null;
    case "l":
      return rows[row][col + 1] ?? null;
    case "j":
      return rows[row + 1]?.[Math.min(col, rows[row + 1].length - 1)] ?? null;
    case "k":
      return rows[row - 1]?.[Math.min(col, rows[row - 1].length - 1)] ?? null;
  }
}

/** The leader's state: the keys typed after it so far (null when it isn't pressed), and whether the popup shows. */
export interface LeaderState {
  prefix: string | null;
  shown: boolean;
}

export interface AppKeysOptions {
  settings: () => Settings | null;
  /** The leader actions' labels (slate-core's); an action without one isn't bound. */
  labels: () => LeaderLabels;
  handlers: LeaderHandlers;
  /** The panes on screen: rows, top to bottom, of panes left to right. */
  panes: () => Pane[][];
  focus: (pane: Pane) => void;
  /** Called whenever the leader's state changes. */
  onleader: (state: LeaderState) => void;
}

export interface AppKeys {
  /** Handles `e` if it is a key for the app; true if it was taken. */
  key(e: KeyboardEvent): boolean;
  /** Drops a leader sequence under way. */
  cancel(): void;
}

export function createAppKeys(options: AppKeysOptions): AppKeys {
  let state: LeaderState = { prefix: null, shown: false };
  let timer: ReturnType<typeof setTimeout> | undefined;
  const set = (next: LeaderState) => options.onleader((state = next));

  function cancel() {
    clearTimeout(timer);
    set({ prefix: null, shown: false });
  }

  function moveFocus(key: "h" | "j" | "k" | "l") {
    const here = (document.activeElement as HTMLElement | null)?.closest("[data-pane]")?.getAttribute("data-pane");
    const next = paneTowards(options.panes(), (here as Pane | undefined) ?? null, key);
    if (next) options.focus(next);
  }

  function key(e: KeyboardEvent): boolean {
    const settings = options.settings();
    if (!settings?.editor.vim) return false;
    const keys = settings.keys;
    const prefix = state.prefix;
    if (prefix !== null) {
      if (["Shift", "Control", "Alt", "Meta"].includes(e.key)) return true;
      if (e.key === "Escape" || e.metaKey || e.ctrlKey || e.altKey) {
        cancel();
        return true;
      }
      if (e.key === "Backspace") {
        if (prefix === "") cancel();
        else set({ ...state, prefix: prefix.slice(0, -1) });
        return true;
      }
      const step = leaderStep(keys, prefix + e.key, options.handlers, options.labels());
      if (step.kind === "pending") {
        set({ ...state, prefix: step.prefix });
        return true;
      }
      cancel();
      if (step.kind === "run") options.handlers[step.action]?.();
      return true;
    }
    if (isLeaderKey(e, keys.leader)) {
      set({ prefix: "", shown: false });
      timer = setTimeout(() => set({ ...state, shown: true }), LEADER_POPUP_MS);
      return true;
    }
    if (e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && (e.key === "h" || e.key === "j" || e.key === "k" || e.key === "l")) {
      moveFocus(e.key);
      return true;
    }
    return false;
  }

  return { key, cancel };
}

/** Who may take a key the window gets, in the order `routeKey` asks them. */
export interface KeyRoute {
  /** ⌘, and ⌘⇧O: the settings and Space switcher toggles. */
  toggleSettings(): void;
  toggleSwitcher(): void;
  /** F1: Help (Settings' Help section). */
  help(): void;
  /** The remappable global shortcuts (`[keys.shortcuts]`): true if `e` was one and ran. */
  shortcut(e: KeyboardEvent): boolean;
  /** An overlay (switcher, page list) has the keys. */
  overlayOpen(): boolean;
  /** The leader and <C-h/j/k/l> (`createAppKeys`), then <C-o> back to the mode it came from. */
  app(e: KeyboardEvent): boolean;
  jumpBack(e: KeyboardEvent): boolean;
  /** The expanded sidebar's keys (it has focus). */
  sidebar(e: KeyboardEvent): boolean;
  /** The mode view's keys, when it (or nothing) has focus outside WRITE; null in WRITE. */
  view: { host: HTMLElement | undefined; key(e: KeyboardEvent): boolean } | null;
}

/**
 * The window's own keys, over everything: ⌘, ⌘⇧O and the remappable
 * shortcuts. True (and its default prevented) if `e` was one.
 */
function routeShortcut(e: KeyboardEvent, route: Pick<KeyRoute, "toggleSettings" | "toggleSwitcher" | "shortcut">): boolean {
  if (isCmd(e) && e.key === ",") route.toggleSettings();
  else if (isCmd(e) && e.shiftKey && e.key.toLowerCase() === "o") route.toggleSwitcher();
  else if (e.defaultPrevented || !route.shortcut(e)) return false;
  e.preventDefault();
  return true;
}

/**
 * A key on its way down to the editor. Off macOS a shortcut's Ctrl is also
 * Vim's (Ctrl+P is a motion), and the editor would take it before
 * `routeKey` saw it: the shortcuts go first there. The picker and the grill
 * keep their own Ctrl keys.
 */
export function routeEditorKey(e: KeyboardEvent, route: Pick<KeyRoute, "toggleSettings" | "toggleSwitcher" | "shortcut">): void {
  if (os() === "mac" || !(e.target as HTMLElement | null)?.closest?.(".cm-editor")) return;
  if (routeShortcut(e, route)) e.stopPropagation();
}

/**
 * Routes a key the window gets: the global toggles (⌘, ⌘⇧O, F1) and shortcuts (which
 * work over overlays and in the editor); then (unless an
 * overlay has the keys, or the key is the editor's or a text field's) the
 * app's keys, the sidebar's if it has focus, else the mode view's. Calls
 * `preventDefault` on a key taken.
 */
export function routeKey(e: KeyboardEvent, route: KeyRoute): void {
  const target = e.target as HTMLElement | null;
  const inView = !!route.view && (!target || target === document.body || !!route.view.host?.contains(target));
  // Off macOS a view's own Ctrl key (the grill's <c-cr>) comes before a shortcut on it.
  const typing = !!target?.closest?.(".cm-editor, input, textarea, select, [contenteditable=true]");
  if (os() !== "mac" && e.ctrlKey && !e.defaultPrevented && !typing && inView && !route.overlayOpen() && route.view!.key(e)) {
    e.preventDefault();
    return;
  }
  if (e.key === "F1" && !e.metaKey && !e.ctrlKey && !e.altKey) {
    e.preventDefault();
    route.help();
    return;
  }
  if (routeShortcut(e, route)) return;
  if (e.defaultPrevented || route.overlayOpen()) return;
  // The editor passes its own keys (in Vim normal mode); text fields keep theirs.
  if (typing) return;
  let taken = route.app(e) || route.jumpBack(e);
  if (!taken && target?.closest?.("[aria-label=Sidebar]")) taken = route.sidebar(e);
  else if (!taken && inView) taken = route.view!.key(e);
  if (taken) e.preventDefault();
}
