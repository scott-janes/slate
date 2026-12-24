// App modes: what a window shows. WRITE is the editor; PLAN, REVIEW,
// INSIGHTS and TODAY are views that later tickets build. Each mode is
// switched to with its leader action (`mode-*`, SPC 1-5 by default), is
// named in lualine's first block in its theme colour (`--modes-<id>`), and
// is remembered per window in the session.
//
// To build a mode's view: give its entry a `view` (a component taking
// `ModeViewProps`); until then the window shows an empty state naming
// `ticket`. Its sidebar is registered separately (`sidebar/registry.ts`).
import type { Component } from "svelte";
import type { AppMode, LeaderAction } from "./api";

/** What a mode's view gets from the window. */
export interface ModeContext {
  /** This window's Space, null until loaded. */
  readonly space: string | null;
  /** The Space's Pages (Space-relative, sorted). */
  readonly pages: string[];
  /** The Page open in WRITE (it stays open across modes). */
  readonly page: string | null;
  /** Opens a Page and switches to WRITE. */
  openPage(path: string): Promise<void>;
  setMode(mode: AppMode): void;
  /** Shows an error, or clears it with null. */
  report(error: string | null): void;
}

export interface ModeViewProps {
  ctx: ModeContext;
}

export interface Mode {
  id: AppMode;
  /** As lualine and which-key show it. */
  label: string;
  action: LeaderAction;
  /**
   * The view: `"editor"` for WRITE, a component once built, or null for
   * the empty state naming `ticket`.
   */
  view: "editor" | Component<ModeViewProps> | null;
  /** The ticket that builds this mode. */
  ticket: string;
  /** One line on what the mode is for (its empty state). */
  about: string;
}

/** Every mode, in key order (SPC 1 to SPC 5). */
export const MODES: Mode[] = [
  { id: "write", label: "WRITE", action: "mode-write", view: "editor", ticket: "TICK-009", about: "Write Pages." },
  {
    id: "plan",
    label: "PLAN",
    action: "mode-plan",
    view: null,
    ticket: "TICK-009 part 2",
    about: "Plans, grill rounds and tickets beside the Board.",
  },
  {
    id: "review",
    label: "REVIEW",
    action: "mode-review",
    view: null,
    ticket: "TICK-015",
    about: "Review what Claude changed.",
  },
  {
    id: "insights",
    label: "INSIGHTS",
    action: "mode-insights",
    view: null,
    ticket: "TICK-020",
    about: "Dashboards over the Space.",
  },
  {
    id: "today",
    label: "TODAY",
    action: "mode-today",
    view: null,
    ticket: "TICK-009 part 2",
    about: "Today's todos, what awaits you, Harpoon and recent Pages.",
  },
];

export function modeOf(id: AppMode): Mode {
  return MODES.find((m) => m.id === id) ?? MODES[0];
}

/** The mode a leader action switches to, if it is a mode action. */
export function modeForAction(action: LeaderAction): Mode | undefined {
  return MODES.find((m) => m.action === action);
}

/** The mode's theme colour, as a CSS value. */
export const modeColor = (id: AppMode) => `var(--modes-${id})`;
