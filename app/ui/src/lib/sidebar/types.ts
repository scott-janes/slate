// What a mode's sidebar gets from the window, and what it gives back.
import type { Component } from "svelte";
import type { MenuItem } from "../actions";
import type { Backlink, GitState, SpaceView } from "../api";
import type { Harpoon } from "../harpoon.svelte";
import type { TodoStore } from "../todoStore.svelte";
import type { AgentStore } from "../agent/agents.svelte";
import type { ReviewStore } from "../review/reviewStore.svelte";
import type { CodeStore } from "../review/code/codeStore.svelte";
import type { SettingsSection } from "../Settings.svelte";
import type { InsightsStore } from "../insights/insightsStore.svelte";
import type { BoardViewState } from "../modes";

/** The window's state and actions a sidebar works with. */
export interface SidebarContext {
  readonly space: SpaceView | null;
  /** The agent runner's presence: which Pages agent sessions are writing. */
  readonly agents?: AgentStore;
  /** Null when the Space isn't a git repository. */
  readonly git: GitState | null;
  /** Pages opened in this window, most recent first. */
  readonly buffers: string[];
  /** The Page open in WRITE. */
  readonly current: string | null;
  /** Opens a Page in WRITE (at 1-based `line`, if given). */
  open(path: string, line?: number): Promise<void>;
  /** The Pages linking to the open Page. */
  readonly backlinks: Backlink[];
  /** Reads the open Page's backlinks again (after "link it"). */
  refreshBacklinks(): void;
  /** This Space's Harpoon pins. */
  readonly harpoon: Harpoon;
  /**
   * Page files through slate-core; each refreshes the Space and follows
   * the open Page, and reports a refusal. True if it was done.
   */
  files: {
    createPage(path: string): Promise<boolean>;
    createFolder(path: string): Promise<boolean>;
    movePage(from: string, to: string): Promise<boolean>;
    deletePage(path: string): Promise<boolean>;
    /** Files the plan at `plan` to `project`; its plan.md's new path, or null if refused. */
    filePlan(plan: string, project: string): Promise<string | null>;
  };
  /** `f`: asks which project to file the plan at `path` to (a plan.md, or an Inbox Page). */
  fileToProject(path: string): void;
  /** Copy link on a Page of this Space (a row's menu). */
  copyLink?(path: string): Promise<void>;
  /** Runs a registry action (`lib/actions.ts`): a leader action, a global one. */
  run?(id: string): void;
  /** A leader action as a menu item (its label and keys), running it. */
  leaderItem?(id: string, more?: Partial<MenuItem>): MenuItem;
  /** Bumped after each filing, so the sidebar reads again. */
  readonly filed: number;
  /**
   * Runs a core edit that may write the Pages at `paths`: the open one, if
   * among them, is saved first and shows the write in place after (see
   * `PageSession.coreEdit`). Undefined if refused (a conflict waits).
   */
  coreEdit<T>(paths: string[], run: () => Promise<T>): Promise<T | undefined>;
  /** Every Space's todo lists and the todo commands, shared with the views. */
  readonly todos: TodoStore;
  /** Shows an error, or clears it with null. */
  report(error: string | null): void;
  /** REVIEW's state: the changed Pages, the diff, the history (shared with the view). */
  readonly review: ReviewStore;
  /** REVIEW's code reviews (shared with the view). */
  readonly code: CodeStore;
  /** Opens the code review of the Page at `path`. */
  reviewCode(path: string): void;
  /** Opens Settings at a section (Similar's "Turn it on in Settings"). */
  openSettings?(section: SettingsSection): void;
  /** INSIGHTS' state: range, Spaces, dashboard (shared with the view). */
  readonly insights: InsightsStore;
  /** The Board's view state, whose Done window decides which plans BOARD's sidebar lists as still on it. */
  readonly boardView?: BoardViewState;
}

export interface SidebarProps {
  ctx: SidebarContext;
  /** The active source's id (one of the spec's `sources`). */
  source: string;
}

/** What a sidebar component exports to the shell around it. */
export interface SidebarExports {
  /** Handles a key pressed while the sidebar has focus; true if taken. */
  key(e: KeyboardEvent): boolean;
  /** Focuses its selected (or first) row. */
  focus(): void;
}

export interface SidebarSource {
  id: string;
  label: string;
  /** A `RailIcon` name. */
  icon: "files" | "buffers" | "git" | "pins" | "links" | "similar" | "plans" | "grill" | "tickets" | "agents" | "lists" | "done" | "changed" | "history" | "dashboards";
}

/** A mode's sidebar: its sources (switched with < >), component and footer hints. */
export interface SidebarSpec {
  sources: SidebarSource[];
  component: Component<SidebarProps, SidebarExports>;
  /** Footer lines of [key, what it does]. */
  hints: [string, string][][];
  /** Its filter key's action (the header's filter button presses it), e.g. `write-sidebar.filter`. */
  filter?: string;
  /** The header's + menu: actions (a sidebar's are pressed on the focused row; leader ones run). */
  add?: string[];
  /** The right-click menu on a row, per source (else `*`): the sidebar's actions, pressed on that row. */
  rowMenu?: Record<string, string[]>;
}
