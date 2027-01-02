// The action registry: every action slate has a key for, with its id, label,
// keys and the places it can be clicked (docs/actions.md is the audit it
// came from). The keys are never written here: they are read from the
// tables the keys run from (the leader actions and labels from slate-core
// and the `[keys]` settings; each view's `KeyBinding` table, REVIEW's and
// the grill's), so a key and its entry can't drift apart.
//
// Running an action is one path whichever way it starts:
// - a leader or global action runs its handler (`LeaderHandlers` in
//   `lib/app/leaderHandlers.ts`: what the leader keys, the palette, the title and status
//   bars, the WRITE header and the menus call);
// - a view's, sidebar's or overlay's action presses its key (`press.ts`)
//   from the clicked thing (or the row a menu was opened on), so the view's
//   own key table runs it, exactly as the keyboard would.
//
// `actions.test.ts` fails when an action with a key has no click place, and
// when a click place in the UI (`data-action`) names no action here.
import type { GlobalAction, Settings } from "./api";
import { CARD_KEYS, BOARD_KEYS, MENU_ITEMS, RUN_ITEM, SESSIONS_ITEM, ANYWAY_ITEM } from "./plan/board";
import { PIPELINE_KEYS, SPEC_KEYS, STACK_KEYS } from "./plan/viewKeys";
import { PLAN_ROW_KEYS } from "./plan/planTickets";
import { PLAN_KEYS, TODAY_SIDEBAR_KEYS, WRITE_KEYS } from "./sidebar/keys";
import { TODAY_KEYS } from "./today/keys";
import { HARPOON_KEYS } from "./harpoonKeys";
import { AGENT_PANEL_KEYS } from "./agent/panelKeys";
import { SESSION_KEYS } from "./agent/sessionKeys";
import { RUN_PROJECT_KEYS } from "./agent/runProjectKeys";
import { RUN_OPTIONS_KEYS } from "./agent/runOptionsKeys";
import { CHANGED_KEYS, HISTORY_KEYS, VIEW_KEYS, type ReviewKey } from "./review/keys";
import { APPROVE_KEYS, CODE_KEYS, HUNKS_KEYS, TOUR_KEYS } from "./review/code/keys";
import { DRILL_KEYS, OVERVIEW_KEYS, SIDEBAR_KEYS as INSIGHTS_SIDEBAR_KEYS } from "./insights/keys";
import { GRILL_KEYS } from "./grill/keys";
import { CONFLICT_KEYS, EDITOR_KEYS } from "./editorKeys";
import { type KeyBinding, shownKeys } from "./keymap";
import type { LeaderHandlers, LeaderLabels } from "./leader";
import { GLOBAL_ACTIONS, showShortcut } from "./shortcuts";
import { hintKeys, press } from "./press";

/** Where an action can be clicked. */
export const PLACES = {
  palette: "A command in the palette (SPC :, ⌘⇧P)",
  "which-key": "An entry in the which-key panel",
  "title-bar": "The title bar: mode tabs, Find, Space, Help, Settings",
  "status-bar": "The status bar's mode block (mode menu) and branch (history menu)",
  "write-header": "WRITE's header buttons",
  "sidebar-tabs": "The sidebar's source tabs and rail",
  "sidebar-header": "A button in the sidebar's header",
  footer: "A key hint in a footer or hint line",
  row: "The row, card, tile or item itself",
  button: "A visible button on the screen or dialog",
  "card-menu": "The right-click menu on a Board card",
  "tree-menu": "The right-click menu on a sidebar row",
  "editor-menu": "The right-click menu in the editor",
  "hunk-menu": "The right-click menu on a REVIEW hunk",
  "grill-menu": "The right-click menu on a grill question",
  "today-menu": "The right-click menu on a TODAY row",
  pane: "Clicking into the pane focuses it",
} as const;

export type Place = keyof typeof PLACES;

/** One action: what it is called, its keys as hints write them, where it is clicked. */
export interface Action {
  id: string;
  /** The keys table it comes from (`leader`, `board`, …). */
  scope: string;
  label: string;
  keys: string[];
  places: readonly Place[];
}

/** Where each leader action (slate-core's `LeaderAction`) is clicked. */
export const LEADER_PLACES: Record<string, Place[]> = {
  "toggle-tree": ["palette", "which-key", "sidebar-header", "sidebar-tabs"],
  "quick-switcher": ["palette", "which-key", "title-bar"],
  search: ["palette", "which-key", "title-bar"],
  "recent-pages": ["palette", "which-key", "title-bar"],
  "resume-search": ["palette", "which-key", "title-bar"],
  history: ["palette", "which-key", "status-bar"],
  sync: ["palette", "which-key", "status-bar"],
  "close-page": ["palette", "which-key", "write-header", "editor-menu"],
  board: ["palette", "which-key", "title-bar"],
  today: ["palette", "which-key", "title-bar"],
  "toggle-preview": ["palette", "which-key", "write-header"],
  "copy-for-claude": ["palette", "which-key", "write-header", "card-menu"],
  "copy-link": ["palette", "which-key", "write-header", "editor-menu", "tree-menu", "card-menu"],
  "copy-file-ref": ["palette", "which-key", "write-header", "editor-menu"],
  "copy-code": ["palette", "which-key", "write-header", "editor-menu"],
  "mode-write": ["palette", "which-key", "title-bar", "status-bar"],
  "mode-plan": ["palette", "which-key", "title-bar", "status-bar"],
  "mode-review": ["palette", "which-key", "title-bar", "status-bar"],
  "mode-insights": ["palette", "which-key", "button"],
  "mode-today": ["palette", "which-key", "title-bar", "status-bar"],
  zen: ["palette", "which-key", "write-header"],
  "command-palette": ["which-key", "title-bar", "status-bar"],
  "harpoon-add": ["palette", "which-key", "write-header", "editor-menu", "tree-menu"],
  "harpoon-menu": ["palette", "which-key", "button"],
  "harpoon-1": ["palette", "which-key", "row"],
  "harpoon-2": ["palette", "which-key", "row"],
  "harpoon-3": ["palette", "which-key", "row"],
  "harpoon-4": ["palette", "which-key", "row"],
  "new-from-template": ["palette", "which-key", "sidebar-header"],
  "new-template": ["palette", "which-key", "sidebar-header"],
  settings: ["palette", "which-key", "title-bar"],
  help: ["palette", "which-key", "title-bar", "footer"],
  "agent-run": ["palette", "which-key", "write-header", "card-menu"],
  "agent-pick": ["palette", "which-key", "write-header"],
  "agent-run-options": ["palette", "which-key", "write-header"],
  "agent-panel": ["palette", "which-key", "write-header", "status-bar"],
  "diff-inline": ["palette", "which-key", "button"],
  "review-style": ["palette", "which-key", "button"],
  "weekly-review": ["palette", "which-key", "button", "row"],
  format: ["palette", "which-key", "write-header"],
};

/** Global shortcuts that are a leader action too (their keys are added to it). */
const GLOBAL_AS_LEADER: Partial<Record<GlobalAction, string>> = {
  "quick-switcher": "quick-switcher",
  "command-palette": "command-palette",
  "toggle-preview": "toggle-preview",
  "run-agent": "agent-run",
};

/** Where the global shortcuts that aren't leader actions are clicked. */
export const GLOBAL_PLACES: Partial<Record<GlobalAction, Place[]>> = {
  "quick-capture": ["palette", "button"],
};

/**
 * The window's fixed keys (`routeKey`, `createAppKeys`, `Sidebar.svelte`):
 * slate's own, not remappable, so written here as they are there.
 */
export const WINDOW_KEYS: { id: string; keys: string[]; label: string; places: Place[] }[] = [
  { id: "toggle-settings", keys: ["⌘,"], label: "Settings", places: ["title-bar"] },
  { id: "help-f1", keys: ["F1"], label: "Help", places: ["title-bar"] },
  { id: "switch-space", keys: ["⌘⇧O"], label: "Switch Space", places: ["title-bar", "palette"] },
  { id: "jump-back", keys: ["<c-o>"], label: "Back to the mode the Page was opened from", places: ["write-header"] },
  { id: "focus-pane", keys: ["<c-h>", "<c-j>", "<c-k>", "<c-l>"], label: "Focus the pane left / below / above / right", places: ["pane"] },
  { id: "help-key", keys: ["?"], label: "Help (every key)", places: ["footer", "title-bar"] },
  { id: "sidebar.source", keys: ["<", ">"], label: "Previous / next sidebar source", places: ["sidebar-tabs", "footer"] },
  { id: "which-key.close", keys: ["<esc>"], label: "Close the leader panel", places: ["footer"] },
  { id: "which-key.back", keys: ["<bs>"], label: "Back a key", places: ["footer"] },
  { id: "open-row", keys: ["<cr>"], label: "Open", places: ["row", "tree-menu"] },
];

/** A view's keys, from its table, and where each of its actions is clicked. */
interface Scope {
  id: string;
  rows: { keys: string; action: string; label: string }[];
  places: Record<string, Place[]>;
}

const fromBindings = <A extends string>(table: readonly KeyBinding<A>[]) =>
  table.map((b) => ({ keys: shownKeys(b), action: b.action as string, label: b.label }));
const fromReview = (table: ReviewKey<string>[]) => table.map((k) => ({ keys: k.keys, action: k.action, label: k.label }));

/** Every view's, sidebar's and overlay's keys. Each action's places must cover its key. */
export const SCOPES: Scope[] = [
  {
    id: "editor",
    rows: EDITOR_KEYS,
    places: { "follow-link": ["editor-menu", "row"], "toggle-frontmatter": ["write-header"] },
  },
  {
    id: "board",
    rows: fromBindings(BOARD_KEYS),
    places: {
      column: ["footer", "row"],
      card: ["footer", "row"],
      view: ["footer", "button"],
      add: ["button"],
      filter: ["button"],
      done: ["button", "row"],
      recent: ["button"],
      unfiled: ["button"],
      density: ["button"],
      close: ["button"],
    },
  },
  {
    id: "card",
    rows: fromBindings(CARD_KEYS),
    places: {
      open: ["footer", "row", "card-menu"],
      run: ["footer", "button"],
      menu: ["footer", "row"],
      next: ["footer", "card-menu"],
      move: ["footer", "card-menu", "row"],
      priority: ["footer", "card-menu"],
      tick: ["footer", "card-menu"],
      plan: ["footer", "card-menu", "button"],
      grill: ["footer", "card-menu"],
      file: ["footer", "card-menu", "row"],
      pipeline: ["footer", "card-menu"],
      stack: ["footer", "card-menu"],
    },
  },
  {
    // A selected row of an expanded plan card's tickets (TICK-038).
    id: "plan-row",
    rows: fromBindings(PLAN_ROW_KEYS),
    places: { build: ["footer", "button"], worktree: ["footer", "button"], open: ["footer", "button", "row"], done: ["footer", "row"] },
  },
  {
    id: "card-menu",
    rows: [...MENU_ITEMS, RUN_ITEM, ANYWAY_ITEM, SESSIONS_ITEM].map((i) => ({ keys: i.key === "Enter" ? "<cr>" : i.key, action: i.id, label: i.label })),
    places: {
      ...Object.fromEntries(MENU_ITEMS.map((i) => [i.id, ["card-menu"] as Place[]])),
      run: ["card-menu", "row"],
      // Build anyway: the card's menu, the WRITE Run button's ▾ and a TODAY Doing row (TICK-004).
      anyway: ["card-menu", "write-header", "row"],
      sessions: ["card-menu"],
    },
  },
  {
    id: "pipeline",
    rows: fromBindings(PIPELINE_KEYS),
    places: { stage: ["footer", "row"], item: ["footer", "row"], open: ["footer", "row"], stack: ["footer", "button"], close: ["footer", "button"] },
  },
  {
    id: "stack",
    rows: fromBindings(STACK_KEYS),
    places: {
      item: ["footer", "row"],
      open: ["footer", "row"],
      pr: ["footer"],
      refresh: ["footer"],
      pipeline: ["footer", "button"],
      close: ["footer", "button"],
    },
  },
  {
    id: "spec",
    rows: fromBindings(SPEC_KEYS),
    places: { approve: ["button"], edit: ["button"], back: ["button"] },
  },
  {
    id: "grill",
    rows: GRILL_KEYS.map((k) => ({ keys: k.keys, action: k.action, label: k.label })),
    places: {
      next: ["footer", "button", "grill-menu", "row"],
      prev: ["footer", "grill-menu", "row"],
      option: ["footer", "button"],
      answer: ["footer", "row"],
      reopen: ["footer", "button", "grill-menu"],
      expand: ["row"],
      "copy-next": ["footer", "button"],
      save: ["button"],
      accept: ["button", "grill-menu"],
      rephrase: ["button", "grill-menu"],
      "send-answers": ["button"],
      leave: ["button"],
    },
  },
  {
    id: "write-sidebar",
    rows: fromBindings(WRITE_KEYS),
    places: {
      move: ["row"],
      add: ["footer", "tree-menu", "sidebar-header"],
      rename: ["footer", "tree-menu"],
      delete: ["footer", "tree-menu"],
      dir: ["tree-menu", "sidebar-header"],
      relocate: ["tree-menu"],
      file: ["tree-menu"],
      filter: ["sidebar-header"],
      clear: ["button"],
    },
  },
  {
    id: "plan-sidebar",
    rows: fromBindings(PLAN_KEYS),
    places: {
      move: ["row"],
      ticket: ["footer", "tree-menu"],
      round: ["footer", "tree-menu"],
      state: ["footer", "tree-menu"],
      open: ["row", "tree-menu"],
      fold: ["row"],
      filter: ["sidebar-header"],
      clear: ["button"],
      rename: ["tree-menu"],
      delete: ["tree-menu"],
      file: ["tree-menu"],
      run: ["tree-menu"],
    },
  },
  {
    id: "today-sidebar",
    rows: fromBindings(TODAY_SIDEBAR_KEYS),
    places: {
      move: ["row"],
      add: ["footer", "sidebar-header"],
      toggle: ["footer", "tree-menu"],
      tomorrow: ["footer", "tree-menu"],
      open: ["row", "tree-menu"],
      delete: ["tree-menu"],
    },
  },
  {
    id: "today",
    rows: fromBindings(TODAY_KEYS),
    places: {
      "new-page": ["footer", "button"],
      add: ["footer", "button"],
      move: ["footer", "row"],
      open: ["footer", "row", "today-menu"],
      toggle: ["footer", "row", "today-menu"],
      tomorrow: ["footer", "today-menu"],
      plan: ["footer", "today-menu", "button"],
      grill: ["footer", "today-menu"],
      run: ["button"],
    },
  },
  {
    id: "harpoon",
    rows: fromBindings(HARPOON_KEYS),
    places: {
      move: ["footer", "row"],
      down: ["footer", "row"],
      up: ["footer", "row"],
      remove: ["footer", "row"],
      open: ["footer", "row"],
      jump: ["footer", "row"],
      close: ["footer", "button"],
    },
  },
  {
    id: "agent-panel",
    rows: fromBindings(AGENT_PANEL_KEYS),
    places: {
      runs: ["footer", "row"],
      stop: ["footer", "button"],
      "new-session": ["footer", "button"],
      terminal: ["footer", "button"],
      sessions: ["footer", "button"],
      close: ["footer", "button"],
    },
  },
  {
    id: "sessions",
    rows: fromBindings(SESSION_KEYS),
    places: {
      move: ["row"],
      expand: ["row"],
      fold: ["row"],
      resume: ["button"],
      terminal: ["button"],
      current: ["button"],
      forget: ["button"],
      view: ["button"],
      close: ["button"],
    },
  },
  {
    id: "run-project",
    rows: fromBindings(RUN_PROJECT_KEYS),
    places: { move: ["row"], choose: ["button", "row"], new: ["row"], cancel: ["button"] },
  },
  {
    id: "run-options",
    rows: fromBindings(RUN_OPTIONS_KEYS),
    places: { run: ["button"], cancel: ["button"] },
  },
  {
    id: "review",
    rows: fromReview(VIEW_KEYS),
    places: {
      "next-hunk": ["footer", "button", "hunk-menu"],
      "prev-hunk": ["footer", "button", "hunk-menu"],
      "accept-hunk": ["footer", "button", "hunk-menu"],
      "revert-hunk": ["footer", "button", "hunk-menu"],
      "accept-file": ["footer", "button", "hunk-menu"],
      "next-file": ["button", "row"],
      "prev-file": ["button", "row"],
      restore: ["button"],
      back: ["button"],
      "mark-done": ["button"],
      "conflict-reload": ["button"],
      "conflict-keep": ["button"],
    },
  },
  {
    id: "code-review",
    rows: fromReview([...CODE_KEYS, ...HUNKS_KEYS, ...TOUR_KEYS]),
    places: {
      "next-hunk": ["button"],
      "prev-hunk": ["button"],
      "next-file": ["button", "row"],
      "prev-file": ["button", "row"],
      "next-line": ["row"],
      "prev-line": ["row"],
      comment: ["button"],
      "comment-file": ["button"],
      viewed: ["button", "row"],
      keep: ["button"],
      dismiss: ["button"],
      range: ["button"],
      "by-commit": ["button"],
      definition: ["button"],
      approve: ["button"],
      "request-changes": ["button"],
      "style-diff": ["button"],
      "style-hunks": ["button"],
      "style-tour": ["button"],
      back: ["button"],
      fine: ["button"],
      nit: ["button"],
      skip: ["button"],
      undo: ["button"],
      "more-context": ["button"],
      "in-diff": ["button"],
      "next-step": ["button"],
      "prev-step": ["button"],
    },
  },
  {
    id: "code-approve",
    rows: fromBindings(APPROVE_KEYS),
    places: { approve: ["button"], cancel: ["button"] },
  },
  {
    id: "conflict",
    rows: CONFLICT_KEYS,
    places: { compare: ["button"], reload: ["button"], keep: ["button"] },
  },
  {
    id: "review-changed",
    rows: fromReview(CHANGED_KEYS),
    places: {
      open: ["footer", "row"],
      "accept-file": ["footer", "tree-menu"],
      "revert-file": ["footer", "tree-menu"],
      "accept-all": ["footer", "button"],
      "next-file": ["footer", "row"],
    },
  },
  {
    id: "review-history",
    rows: fromReview(HISTORY_KEYS),
    places: { open: ["row"], restore: ["button"], push: ["button"], sync: ["button"] },
  },
  {
    id: "insights",
    rows: fromBindings(OVERVIEW_KEYS),
    places: { tile: ["footer", "row"], drill: ["footer", "row"], range: ["footer", "button"], refresh: ["footer", "button"], weekly: ["footer", "button"] },
  },
  {
    id: "insights-drill",
    rows: fromBindings(DRILL_KEYS),
    places: {
      item: ["footer", "row"],
      open: ["footer", "row"],
      plan: ["footer", "button"],
      tile: ["footer", "row"],
      range: ["footer", "button"],
      refresh: ["footer", "button"],
      back: ["footer", "button"],
    },
  },
  {
    id: "insights-sidebar",
    rows: fromBindings(INSIGHTS_SIDEBAR_KEYS),
    places: { open: ["footer", "row"], range: ["footer", "button"], refresh: ["footer"], weekly: ["row"] },
  },
];

/** Every action: the leader's (labels and keys from slate-core and the settings), the global and window keys, then every scope's. */
export function allActions(labels: LeaderLabels, keys: Settings["keys"] | null): Action[] {
  const leaderKey = keys?.leader === "space" ? "SPC" : (keys?.leader ?? "SPC");
  const shortcutsFor = (id: string) =>
    (Object.entries(GLOBAL_AS_LEADER) as [GlobalAction, string][])
      .filter(([, leader]) => leader === id)
      .flatMap(([g]) => (keys?.shortcuts[g] ? [showShortcut(keys.shortcuts[g])] : []));
  const leader: Action[] = Object.entries(labels.actions).map(([id, label]) => {
    const bound = keys?.leader_bindings[id];
    return {
      id,
      scope: "leader",
      label,
      keys: [...(bound ? [`${leaderKey} ${[...bound].join(" ")}`] : []), ...shortcutsFor(id)],
      places: LEADER_PLACES[id] ?? [],
    };
  });
  const global: Action[] = (Object.keys(GLOBAL_ACTIONS) as GlobalAction[])
    .filter((g) => !(g in GLOBAL_AS_LEADER))
    .map((g) => ({
      id: g,
      scope: "global",
      label: GLOBAL_ACTIONS[g],
      keys: keys?.shortcuts[g] ? [showShortcut(keys.shortcuts[g])] : [],
      places: GLOBAL_PLACES[g] ?? [],
    }));
  const window: Action[] = WINDOW_KEYS.map((w) => ({ id: w.id, scope: "window", label: w.label, keys: w.keys, places: w.places }));
  const scoped: Action[] = SCOPES.flatMap((s) => {
    const byAction = new Map<string, Action>();
    for (const row of s.rows) {
      const id = `${s.id}.${row.action}`;
      const had = byAction.get(id);
      if (had) had.keys.push(row.keys);
      else byAction.set(id, { id, scope: s.id, label: row.label, keys: [row.keys], places: s.places[row.action] ?? [] });
    }
    return [...byAction.values()];
  });
  return [...leader, ...global, ...window, ...scoped];
}

/** Whether `id` names an action: a leader action, a global one, a window key or a scope's. */
export function isAction(id: string, labels: LeaderLabels): boolean {
  if (id in labels.actions || id in GLOBAL_ACTIONS || WINDOW_KEYS.some((w) => w.id === id)) return true;
  const dot = id.indexOf(".");
  const scope = SCOPES.find((s) => s.id === id.slice(0, dot));
  return !!scope && scope.rows.some((r) => r.action === id.slice(dot + 1));
}

/** What running an action needs: the leader's handlers (`lib/app/leaderHandlers.ts`) and the global ones. */
export interface ActionContext {
  leader: LeaderHandlers;
  global?: Partial<Record<GlobalAction, () => void>>;
  /** Where a scoped action's key is pressed from (the clicked thing, or the row a menu was opened on). */
  from?: EventTarget | null;
}

/**
 * Runs action `id`: a leader action's handler, a global one's, or (a
 * view's) its first key pressed from `ctx.from`. False if nothing ran it.
 */
export function runAction(id: string, ctx: ActionContext): boolean {
  const leader = ctx.leader[id];
  if (leader) {
    leader();
    return true;
  }
  const global = ctx.global?.[id as GlobalAction];
  if (global) {
    global();
    return true;
  }
  const dot = id.indexOf(".");
  const scope = SCOPES.find((s) => s.id === id.slice(0, dot));
  const row = scope?.rows.find((r) => r.action === id.slice(dot + 1));
  if (!row) return false;
  press(ctx.from ?? document.activeElement ?? document.body, hintKeys(row.keys)[0]);
  return true;
}

/** One item of a context menu (`ContextMenu.svelte`): the action it runs, as it shows. */
export interface MenuItem {
  /** The action's id (the registry's); a menu-only item uses its menu's scope, e.g. `card-menu.tick`; a view action it also runs follows, space-separated (`card-menu.tick card.tick`). */
  action: string;
  label: string;
  /** Its key where the menu was opened (the Board's, the view's), as hints write it; one printable key also works while the menu is open. */
  keys?: string;
  /** A key that runs it only while the menu is open, shown apart from `keys` (it is no key of the view's); it wins over another item's `keys`. */
  accel?: string;
  disabled?: boolean;
  /** A line above it. */
  separator?: boolean;
  run: () => void;
}

/**
 * A menu item for a view's action: its label and key from the registry,
 * run by pressing that key from `from()` (the row or card the menu was
 * opened on), as the key would. `label` overrides the registry's.
 */
export function scopedItem(id: string, from: () => EventTarget | null, more: Partial<MenuItem> = {}): MenuItem {
  const dot = id.indexOf(".");
  const scope = SCOPES.find((s) => s.id === id.slice(0, dot));
  const row = scope?.rows.find((r) => r.action === id.slice(dot + 1));
  if (!row) throw new Error(`no action ${id}`);
  const key = hintKeys(row.keys)[0];
  // Footer labels are lower case ("rename"); a menu reads "Rename".
  const label = row.label.charAt(0).toUpperCase() + row.label.slice(1);
  return { action: id, label, keys: key, run: () => press(from() ?? document.body, key), ...more };
}
