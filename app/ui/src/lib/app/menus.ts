// The window's menus: the title bar's Find, the status bar's mode block
// and branch, WRITE's Copy and ⋯, the editor's right-click. Each item is a
// leader action (slate-core's label, its keys, its handler).
import { type MenuItem, scopedItem } from "../actions";
import { MODE_TABS } from "../modes";
import { run } from "./leaderHandlers";
import type { AppWindow } from "./window.svelte";

/** A leader action's keys as hints write them (`SPC f f`), "" when unbound. */
export function leaderKeysOf(w: AppWindow, id: string): string {
  const k = w.settings?.settings.keys;
  const bound = k?.leader_bindings[id];
  if (!bound) return "";
  return `${k?.leader === "space" ? "SPC" : k?.leader} ${[...bound].join(" ")}`;
}

/** A menu item for leader action `id`: slate-core's label, its keys, its handler. */
export function leaderItem(w: AppWindow, id: string, more: Partial<MenuItem> = {}): MenuItem {
  return {
    action: id,
    label: w.labels.actions[id] ?? id,
    keys: leaderKeysOf(w, id),
    disabled: !(id in w.leaderHandlers),
    run: () => run(w, id),
    ...more,
  };
}

/** Shows a menu under `el` (a button), or at the pointer. */
export function showMenu(w: AppWindow, label: string, items: MenuItem[], at: HTMLElement | { x: number; y: number }) {
  w.keys.cancel();
  const back = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  const where = at instanceof HTMLElement ? at.getBoundingClientRect() : null;
  w.appMenu = where ? { label, items, x: where.left, y: where.bottom + 4, back } : { label, items, ...(at as { x: number; y: number }), back };
}

export function closeMenu(w: AppWindow) {
  const back = w.appMenu?.back;
  w.appMenu = null;
  if (back?.isConnected) back.focus();
}

/** The title bar's Find menu: the pickers. */
export const findItems = (w: AppWindow) =>
  ["quick-switcher", "search", "recent-pages", "resume-search", "command-palette"].map((id) => leaderItem(w, id));
/** The status bar's mode block: the four modes, then the window's panels. */
export const modeItems = (w: AppWindow): MenuItem[] => [
  ...MODE_TABS.map((m) => leaderItem(w, m.action, { disabled: false })),
  leaderItem(w, "command-palette", { separator: true }),
  leaderItem(w, "toggle-tree"),
  leaderItem(w, "agent-panel"),
  leaderItem(w, "help"),
];
/** The status bar's branch: the history, and Sync when there is a remote. */
export const branchItems = (w: AppWindow): MenuItem[] => [
  leaderItem(w, "history"),
  leaderItem(w, "sync", { disabled: !w.info.history?.remote }),
  leaderItem(w, "mode-review"),
  leaderItem(w, "diff-inline"),
];
/** WRITE's Copy menu. */
export const copyItems = (w: AppWindow) => ["copy-link", "copy-file-ref", "copy-code", "copy-for-claude"].map((id) => leaderItem(w, id));
/** WRITE's ⋯ menu: the rest of the open Page's actions. */
export const moreItems = (w: AppWindow): MenuItem[] => [
  leaderItem(w, "harpoon-add"),
  leaderItem(w, "harpoon-menu"),
  leaderItem(w, "agent-pick", { separator: true }),
  leaderItem(w, "agent-run-options"),
  leaderItem(w, "agent-panel"),
  leaderItem(w, "new-from-template", { separator: true }),
  leaderItem(w, "close-page", { separator: true }),
];

/** The editor's right-click: its link (gd), the copies, pin, close. */
export function editorMenu(w: AppWindow, e: MouseEvent) {
  const editorPane = w.editorPane;
  if (!editorPane) return;
  e.preventDefault();
  editorPane.pointAt(e.clientX, e.clientY, e.target);
  const items: MenuItem[] = [];
  if (editorPane.linkUnderCursor())
    items.push({ ...scopedItem("editor.follow-link", () => null), run: () => void w.editorPane?.followLinkAtCursor() });
  items.push(
    leaderItem(w, "copy-file-ref", { separator: items.length > 0 }),
    leaderItem(w, "copy-code"),
    leaderItem(w, "copy-link"),
    leaderItem(w, "copy-for-claude"),
    leaderItem(w, "harpoon-add", { separator: true }),
    leaderItem(w, "close-page"),
  );
  showMenu(w, "Editor menu", items, { x: e.clientX, y: e.clientY });
}
