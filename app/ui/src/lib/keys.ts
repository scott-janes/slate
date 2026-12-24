// Keys for the app rather than the editor, with Vim on (as in the user's
// Neovim setup): the leader and the keys typed after it, which run a
// handler from `LeaderHandlers`, and <C-h/j/k/l> moving focus to the pane
// left, below, above or right.
import type { Settings } from "./api";
import { LEADER_POPUP_MS, type LeaderHandlers, isLeaderKey, leaderStep } from "./leader";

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
      const step = leaderStep(keys, prefix + e.key, options.handlers);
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
