// App modes: what a window shows. WRITE is the editor; BOARD, REVIEW,
// INSIGHTS and TODAY are views that later tickets build. Each mode is
// switched to with its leader action (`mode-*`: SPC 1-4 for the four with
// a tab, `MODE_TABS`; INSIGHTS has none, and opens with SPC t i, the
// palette or Settings' Insights section), is
// named in lualine's first block in its theme colour (`--modes-<id>`), and
// is remembered per window in the session.
//
// To build a mode's view: give its entry a `view` (a component taking
// `ModeViewProps` and exporting `ModeViewExports`); until then the window
// shows an empty state naming `ticket`. Its sidebar is registered
// separately (`sidebar/registry.ts`). BOARD shows the Board (`plan/Board.svelte`),
// REVIEW the diff of what changed outside slate (`review/Review.svelte`),
// INSIGHTS the dashboards (`insights/Insights.svelte`), TODAY the start
// screen (`today/Today.svelte`). REVIEW and INSIGHTS give a `load` instead
// of a `view`: they load the first time they open (`views.ts`).
import type { Component } from "svelte";
import type { AgentKind, AppMode, DoneWindow, GlobalAction, LeaderAction } from "./api";
import Board from "./plan/Board.svelte";
import type { Harpoon } from "./harpoon.svelte";
import type { ToastAction } from "./toasts.svelte";
import type { TodoStore } from "./todoStore.svelte";
import type { AgentStore } from "./agent/agents.svelte";
import Today from "./today/Today.svelte";
import type { ReviewStore } from "./review/reviewStore.svelte";
import type { CodeStore } from "./review/code/codeStore.svelte";
import type { InsightsStore } from "./insights/insightsStore.svelte";
import { loadInsights, loadReview } from "./views";

/** What a mode's view gets from the window. */
export interface ModeContext {
  /** This window's Space, null until loaded. */
  readonly space: string | null;
  /** The Space's folder (absolute), null until loaded. */
  readonly root: string | null;
  /** The Space's Pages (Space-relative, sorted). */
  readonly pages: string[];
  /** The Page open in WRITE (it stays open across modes). */
  readonly page: string | null;
  /**
   * Opens a Page (at 1-based `line`, if given) and switches to WRITE;
   * <C-o> there comes back to this mode.
   */
  openPage(path: string, line?: number): Promise<void>;
  /** Makes a new, empty Page through slate-core; true if it was made. */
  createPage(path: string): Promise<boolean>;
  /**
   * Runs a core edit that may write the Pages at `paths`: the open one, if
   * among them, is saved first and shows the write in place after (see
   * `PageSession.coreEdit`). Undefined if refused (a conflict waits).
   */
  coreEdit<T>(paths: string[], run: () => Promise<T>): Promise<T | undefined>;
  setMode(mode: AppMode): void;
  /** Every Space's todo lists and the todo commands, shared by the views and sidebars. */
  readonly todos: TodoStore;
  /** This Space's Harpoon pins. */
  readonly harpoon: Harpoon;
  /** Shows an error, or clears it with null. */
  report(error: string | null): void;
  /** Shows a notice toast, with a button (`action`) if given. */
  notify(text: string, action?: ToastAction): void;
  /** Opens a Page in WRITE typing under `heading` (a new plan's `## Problem`); <C-o> comes back. */
  openToWrite(path: string, heading: string): Promise<void>;
  /** The agent runner (runs, presence); left out in views that don't need it. */
  readonly agents?: AgentStore;
  /** `f`: asks which project to file the plan at `path` to (a plan.md, or an Inbox Page). */
  fileToProject(path: string): void;
  /** Copy link and Copy for Claude on a Page of this Space (a card's menu). */
  copyLink?(path: string): Promise<void>;
  copyForClaude?(path: string): Promise<void>;
  /** Runs a registry action (`lib/actions.ts`): a leader action, a global one. */
  run?(id: string): void;
  /** A global shortcut as the settings have it now (`⌘⇧Space`), null when unset or not read yet. */
  shortcut?(action: GlobalAction): string | null;
  /** Bumped after each filing, so views read their Pages again. */
  readonly filed: number;
  /** REVIEW's state (shared with its sidebar). */
  readonly review: ReviewStore;
  /** REVIEW's code reviews (shared with its sidebar). */
  readonly code: CodeStore;
  /** Opens REVIEW on the Page at `path` (a ticket in review on the Board). */
  reviewPage(path: string): void;
  /** Opens REVIEW on the code review of the Page at `path` (a built ticket or plan). */
  reviewCode(path: string): void;
  /** Opens REVIEW on the first pending change in the plan at `path` (a held plan card's Review first). */
  reviewPlan(path: string): void;
  /** INSIGHTS' state (shared with its sidebar). */
  readonly insights: InsightsStore;
  /** A Board column to select (the status bar's counts were clicked); the Board clears it once taken. */
  readonly boardColumn?: "awaiting-you" | "doing" | null;
  clearBoardColumn?(): void;
  /** The Board's view state, kept by the window while the app runs (left out, the Board keeps its own). */
  readonly boardView?: BoardViewState;
}

/** What the Board keeps across leaving BOARD and coming back (never written to disk). */
export interface BoardViewState {
  /** The plans (their `plan.md`) whose done lists are open. */
  doneShown: string[];
  /** The Board's Done window (`D`), which BOARD's sidebar follows too. */
  done: DoneWindow;
}

export interface ModeViewProps {
  ctx: ModeContext;
}

/** What a mode's view exports to the window. */
export interface ModeViewExports {
  /** Handles a key pressed while the view has focus (after the leader and <C-h/j/k/l>); true if taken. */
  key(e: KeyboardEvent): boolean;
  /** SPC a a, ⌘↵ and SPC a s in this mode: runs what the view has selected (with `agent`, else the default); false when it has nothing (the open Page runs). */
  runSelected?(agent?: AgentKind | null): boolean;
  /** The step running the selection would take ("Build TICK-012"), for the palette's Run; null when nothing runs. */
  selectedRun?(): string | null;
}

export interface Mode {
  id: AppMode;
  /** As lualine and which-key show it. */
  label: string;
  action: LeaderAction;
  /**
   * The view: `"editor"` for WRITE, a component once built, or null: then
   * `load` brings it in, or without one the window shows the empty state
   * naming `ticket`.
   */
  view: "editor" | Component<ModeViewProps, ModeViewExports> | null;
  /** Instead of `view`: loads it the first time the mode opens (`views.ts`). */
  load?: () => Promise<Component<ModeViewProps, ModeViewExports>>;
  /** The ticket that builds this mode. */
  ticket: string;
  /** The ticket that builds its sidebar, when that isn't `ticket`. */
  sidebarTicket?: string;
  /** One line on what the mode is for (its empty state). */
  about: string;
  /** A mode tab in the title bar and the status bar's mode menu (all but INSIGHTS). */
  tab: boolean;
}

/** Every mode: the tabs in key order (SPC 1 to SPC 4), INSIGHTS among them with no tab. */
export const MODES: Mode[] = [
  { id: "write", label: "WRITE", action: "mode-write", view: "editor", ticket: "TICK-009", about: "Write Pages.", tab: true },
  {
    id: "plan",
    label: "BOARD",
    action: "mode-plan",
    view: Board,
    ticket: "TICK-009",
    about: "Plans, grill rounds and tickets beside the Board.",
    tab: true,
  },
  {
    id: "review",
    label: "REVIEW",
    action: "mode-review",
    view: null,
    load: loadReview,
    ticket: "TICK-015",
    about: "Review what changed outside slate, hunk by hunk, and each Page's history.",
    tab: true,
  },
  {
    id: "insights",
    label: "INSIGHTS",
    action: "mode-insights",
    view: null,
    load: loadInsights,
    ticket: "TICK-020",
    about: "Dashboards over your Spaces: work done, cycle time, grill rounds, blocked by reason, stale work, projects.",
    tab: false,
  },
  {
    id: "today",
    label: "TODAY",
    action: "mode-today",
    view: Today,
    ticket: "TICK-009",
    about: "Today's todos, what awaits you, Harpoon and recent Pages.",
    tab: true,
  },
];

/** The modes with a tab, in key order: SPC 1 to SPC 4. */
export const MODE_TABS: Mode[] = MODES.filter((m) => m.tab);

export function modeOf(id: AppMode): Mode {
  return MODES.find((m) => m.id === id) ?? MODES[0];
}

/** The mode a leader action switches to, if it is a mode action. */
export function modeForAction(action: LeaderAction): Mode | undefined {
  return MODES.find((m) => m.action === action);
}

/** The mode's theme colour, as a CSS value. */
export const modeColor = (id: AppMode) => `var(--modes-${id})`;
