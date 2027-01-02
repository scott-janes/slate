// What each leader action and global shortcut does in a window. A new
// leader action is a `LeaderAction` variant in slate-core's settings.rs
// plus its handler here; `run` is what clicks call (`lib/actions.ts`).
import type { GlobalAction } from "../api";
import { runAction } from "../actions";
import type { LeaderHandlers } from "../leader";
import { MODES } from "../modes";
import { formatOpenPage, nextStyle, pickAgent, runAgent, runOptions, showHistory, toggleAgentPanel, toggleInline, weeklyReview } from "./commands";
import { jumpToPin, openCapture, openHarpoon } from "./overlays";
import type { AppWindow } from "./window.svelte";

/** What each built leader action does (the actions are slate-core's `LeaderAction`s). */
export function createLeaderHandlers(w: AppWindow): LeaderHandlers {
  return {
    board: () => void w.setMode("plan"),
    today: () => void w.setMode("today"),
    "toggle-tree": () => w.toggleSidebar(),
    "quick-switcher": () => w.pickers.quickSwitcher(),
    "recent-pages": () => w.pickers.recentPages(),
    search: () => w.pickers.search(),
    "resume-search": () => w.pickers.resumeSearch(),
    "command-palette": () => w.pickers.commandPalette(),
    "new-from-template": () => w.pickers.newFromTemplate(),
    "new-template": () => w.pickers.newTemplate(),
    "harpoon-add": () => void w.harpoon.add(w.session.page?.path ?? null),
    "harpoon-menu": () => openHarpoon(w),
    "harpoon-1": () => jumpToPin(w, 1),
    "harpoon-2": () => jumpToPin(w, 2),
    "harpoon-3": () => jumpToPin(w, 3),
    "harpoon-4": () => jumpToPin(w, 4),
    "close-page": () => void w.closePage(),
    "toggle-preview": () => w.togglePreview(),
    "copy-link": () => void w.copy.copyLink(),
    "copy-file-ref": () => void w.copy.copyFileRef(),
    "copy-code": () => void w.copy.copyCode(),
    "copy-for-claude": () => void w.copy.copyForClaude(),
    zen: () => w.toggleZen(),
    settings: () => void w.openSettings("appearance"),
    help: () => void w.openSettings("help"),
    "agent-run": () => void runAgent(w, null),
    "agent-pick": () => pickAgent(w),
    "agent-run-options": () => void runOptions(w),
    "agent-panel": () => toggleAgentPanel(w),
    "diff-inline": () => toggleInline(w),
    "review-style": () => nextStyle(w),
    "weekly-review": () => void weeklyReview(w),
    format: () => void formatOpenPage(w),
    history: () => void showHistory(w),
    sync: () => void w.review.sync(),
    ...Object.fromEntries(MODES.map((m) => [m.action, () => void w.setMode(m.id)])),
  };
}

/** What the global shortcuts do (`[keys.shortcuts]`). */
export function createGlobalHandlers(w: AppWindow): Record<GlobalAction, () => void> {
  return {
    "quick-switcher": () => w.pickers.quickSwitcher(),
    "command-palette": () => w.pickers.commandPalette(),
    "quick-capture": () => openCapture(w),
    "toggle-preview": () => w.togglePreview(),
    "run-agent": () => void runAgent(w, null),
  };
}

/**
 * Runs action `id` (the registry's, `lib/actions.ts`): a leader action's
 * handler, a global one's, or a view's key pressed from `from`. What the
 * title and status bars, the WRITE header and the menus call.
 */
export function run(w: AppWindow, id: string, from?: EventTarget | null): boolean {
  return runAction(id, { leader: w.leaderHandlers, global: w.globalHandlers, from });
}
