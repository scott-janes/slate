// Where a window's keys go (`routeKey` in `lib/keys.ts` decides the order):
// the toggles, global shortcuts, the leader and <C-h/j/k/l> between the
// panes on screen, then the focused sidebar or the mode's view (WRITE: the
// grill form while it has focus). `?` in a sidebar or view opens Help.
import { type KeyRoute, type Pane, routeEditorKey, routeKey } from "../keys";
import { globalActionOf } from "../shortcuts";
import type { AppWindow } from "./window.svelte";

/** The panes on screen: one row, left to right. */
export function panes(w: AppWindow): Pane[][] {
  const page = w.session.page;
  const row: Pane[] = [];
  if (w.sidebarOpen) row.push("tree");
  if (w.mode !== "write") row.push("view");
  else {
    if (page && (w.layout !== "preview-only" || w.zen)) row.push("editor");
    if (page && w.showPreview) row.push("preview");
  }
  return [row];
}

export function focusPane(w: AppWindow, pane: Pane) {
  if (pane === "editor") w.editorPane?.focus();
  else if (pane === "preview")
    w.previewHost?.querySelector<HTMLElement>("[data-testid=preview], [data-testid=grill-form]")?.focus();
  else if (pane === "view") w.viewHost?.focus();
  else w.sidebar?.focus();
}

/** The keys that work over everything: Settings, the Space switcher and the global shortcuts. */
const everywhere = (w: AppWindow): Pick<KeyRoute, "toggleSettings" | "toggleSwitcher" | "shortcut"> => ({
  toggleSettings: () => w.toggleSettings(),
  toggleSwitcher: () => {
    if (!w.switcherOpen) w.loadSpaces();
    w.switcherOpen = !w.switcherOpen;
  },
  shortcut: (e) => {
    const action = w.settings ? globalActionOf(e, w.settings.settings.keys.shortcuts) : null;
    if (!action) return false;
    w.globalHandlers[action]();
    return true;
  },
});

/** The window's keydown on its way to the focused element (`routeEditorKey`). */
export const keydownFirst = (w: AppWindow, e: KeyboardEvent) => routeEditorKey(e, everywhere(w));

/** The window's keydown. */
export function keydown(w: AppWindow, e: KeyboardEvent) {
  const grillForm = w.grillForm;
  const modeView = w.modeView;
  routeKey(e, {
    ...everywhere(w),
    help: () => void w.openSettings("help"),
    overlayOpen: () =>
      w.switcherOpen || !!w.picker || !!w.prompt || w.harpoonOpen || !!w.filing || w.capturing || !!w.agents.sessionsFor || !!w.appMenu,
    app: (e) => w.keys.key(e),
    jumpBack: (e) => w.jumpBack(e),
    sidebar: (e) => (w.sidebar?.key(e) ?? false) || helpKey(w, e),
    view:
      w.mode === "write"
        ? grillForm && w.info.grillRound
          ? { host: w.previewHost, key: (e) => !!w.grillForm?.has(e.target) && w.grillForm.key(e) }
          : null
        : !modeView
          ? null
          : { host: w.viewHost, key: (e) => (w.modeView?.key(e) ?? false) || helpKey(w, e) },
  });
}

/** `?` in a sidebar or view (not while typing): Help's Reference: keys, where every key is listed (the hint footers show six). */
function helpKey(w: AppWindow, e: KeyboardEvent): boolean {
  if (e.key !== "?" || e.metaKey || e.ctrlKey || e.altKey) return false;
  const t = e.target as HTMLElement | null;
  if (t?.closest("input, textarea, select, [contenteditable=true]")) return false;
  void w.openSettings("help", true, "reference-keys");
  return true;
}
