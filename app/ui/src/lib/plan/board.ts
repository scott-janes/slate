// The Board's columns (per view), what `>` does to a card, a card's chips
// and what a Page card shows. A Page card (the Agent view's one card per
// Page) is moved through its frontmatter (`set_page`), a todo through its
// line (`set_card`): both take the same `CardEdit` here, `pageEdit` turns it
// into a Page card's.
import {
  isCardStatus,
  type Board,
  type BoardFilter,
  type BoardView,
  type Card,
  type CardEdit,
  type CardStatus,
  type DoneWindow,
  type PageEdit,
} from "../api";
import { type Chip, chip } from "../chips";
import type { KeyBinding } from "../keymap";
import { ANYWAY_LABEL, anywayLabel, offersAnyway } from "./guard";

/** A status column (its Cards have that status; a task's `in-progress` is Doing), Done or Recently modified. */
export type ColumnId = "awaiting-you" | "todo" | "doing" | "blocked" | "done" | "recent";

export interface Column {
  id: ColumnId;
  label: string;
  /** Where its Cards are in a `Board`. */
  field: keyof Omit<Board, "facets" | "modified">;
  /** The chip token its dot is coloured with (`--chips-<token>`). */
  token: string;
}

/** Left to right. Done is narrow (titles only); `r` hides Recently modified. */
export const COLUMNS: Column[] = [
  { id: "awaiting-you", label: "Awaiting you", field: "awaiting", token: "awaiting-you" },
  { id: "todo", label: "To do", field: "todo", token: "fg" },
  { id: "doing", label: "Doing", field: "in_progress", token: "in-progress" },
  { id: "blocked", label: "Blocked", field: "blocked", token: "blocked" },
  { id: "done", label: "Done", field: "done", token: "done" },
  { id: "recent", label: "Recently modified", field: "recent", token: "fg" },
];

/** The views, in the order `v` cycles them. */
export const VIEWS: { id: BoardView; label: string }[] = [
  { id: "agent", label: "Agent" },
  { id: "personal", label: "Personal" },
  { id: "all", label: "All" },
];

/**
 * The columns a view shows: Agent and All have every column; Personal is
 * To do, Doing (in progress) and Done.
 */
export function columnsFor(view: BoardView, recent: boolean): Column[] {
  return COLUMNS.filter((c) => c.id !== "recent" || recent)
    .filter((c) => view !== "personal" || (c.id !== "awaiting-you" && c.id !== "blocked"));
}

/** The Done windows, in the order `D` cycles them: This week (the default) first. */
export const DONE_WINDOWS: { id: DoneWindow; label: string }[] = [
  { id: "this-week", label: "This week" },
  { id: "last-week", label: "Last week" },
  { id: "all", label: "All" },
];

/** What the Board opens on: Agent, every project, Done this week. A filter away from it is a chip. */
export const DEFAULT_FILTER: BoardFilter = { project: null, agent: null, kind: null, done: "this-week", view: "agent" };

/** A filter that is set, as the header's chip: × on it takes the filter off. */
export interface FilterChip {
  id: "project" | "done" | "view" | "kind" | "agent" | "recent" | "unfiled";
  label: string;
  /** The Board action the chip is a click place of too (its key toggles the same filter). */
  action?: string;
}

/** The chips for what is set: the project, Done window, view, kind, agent, Recently modified, No project. */
export function filterChips(filter: BoardFilter, recent: boolean, unfiled: boolean): FilterChip[] {
  const out: FilterChip[] = [];
  if (filter.project) out.push({ id: "project", label: filter.project });
  if (filter.done !== DEFAULT_FILTER.done)
    out.push({ id: "done", label: filter.done === "all" ? "All done" : (DONE_WINDOWS.find((w) => w.id === filter.done)?.label ?? filter.done), action: "board.done" });
  if (filter.view !== "agent") out.push({ id: "view", label: filter.view === "personal" ? "Personal" : "All views", action: "board.view" });
  if (filter.kind) out.push({ id: "kind", label: `kind: ${filter.kind}` });
  if (filter.agent) out.push({ id: "agent", label: `agent: ${filter.agent}` });
  if (recent) out.push({ id: "recent", label: "Recently modified", action: "board.recent" });
  if (unfiled) out.push({ id: "unfiled", label: "No project", action: "board.unfiled" });
  return out;
}

/**
 * What moving `card` from column `from` to column `to` changes, or null
 * for nothing (the same column, or Recently modified, which isn't a state).
 */
export function moveChange(card: Card, from: ColumnId, to: ColumnId): CardEdit | null {
  if (to === from || to === "recent") return null;
  if (to === "done") return card.done ? null : { done: true };
  const change: CardEdit = { status: to === "doing" ? "in-progress" : to };
  if (card.done) change.done = false;
  return change;
}

/**
 * `>`, the next column: Awaiting you or To do → Doing → done
 * (ticked); Blocked → Doing; any other status → Awaiting you. Null
 * when done.
 */
export function nextChange(card: Card): CardEdit | null {
  if (card.done) return null;
  switch (card.status) {
    case "awaiting-you":
    case "todo":
    case "blocked":
      return { status: "in-progress" };
    case "in-progress":
      return { done: true };
    default:
      return { status: "awaiting-you" };
  }
}

/** A card edit as a Page card's: the status is its column (the Board's `in-progress` is a Page's `doing`). */
export function pageEdit(edit: CardEdit): PageEdit {
  const out: PageEdit = {};
  if (edit.status) out.column = edit.status === "in-progress" ? "doing" : edit.status;
  else if (edit.done !== undefined) out.done = edit.done;
  if (edit.priority) out.priority = edit.priority;
  return out;
}

/**
 * What a Page card counts, saying what it counts, as its bar reads: a
 * grill round's open questions ("3 questions open"), a plan's done tickets
 * ("17/25 done"), else its ticked task lines ("2/5 criteria"); null with
 * none.
 */
export function progressOf(card: Card): string | null {
  const page = card.page;
  if (!page) return null;
  const t = page.tickets;
  if (t && t.total) return `${t.total - t.open}/${t.total} done`;
  const p = page.progress;
  if (!p.total) return null;
  if (card.round) return `${p.open} ${p.open === 1 ? "question" : "questions"} open`;
  return `${p.total - p.open}/${p.total} criteria`;
}

/** How much of what a Page card counts is done, in percent (a plan: its tickets out of Done). */
export function doneShare(card: Card): number {
  const t = card.page?.tickets;
  const p = t && t.total ? t : card.page?.progress;
  return p && p.total ? ((p.total - p.open) / p.total) * 100 : 0;
}

/** Whether a card is a plan with tickets to expand. */
export const hasTickets = (card: Card | null) => !!card?.page?.tickets?.total;

/** Done collapsed to its count: "3 done this week". */
export function doneCount(n: number, window: DoneWindow): string {
  const when = window === "this-week" ? " this week" : window === "last-week" ? " last week" : "";
  return `${n} done${when}`;
}

/** What Unfiled means, for the card and the filter's tooltip. */
export const UNFILED_TIP = "No project yet: an Inbox Page no project holds. f on its card moves it to a project.";

/**
 * A card's chips: its priority (shaped P1 filled, P2 outlined, P3 plain),
 * its status only when it is a real one, and its kind as a quieter chip.
 */
export function chipsOf(card: Card): (Chip & { key: string })[] {
  const out: (Chip & { key: string })[] = [];
  const add = (key: string, value: string) => {
    const c = chip(key, value);
    if (c) out.push({ ...c, key });
  };
  if (card.priority) add("priority", String(card.priority));
  // A Page card's status is its column: the column shows it.
  if (!card.page && isCardStatus(card.status)) add("status", card.status);
  if (card.kind) add("kind", card.kind);
  return out;
}

/** Whether a card's Page is Unfiled: in the Inbox, no project holding it yet (a todo never is). */
export const isUnfiled = (card: Card) => !!card.page && /^[iI]nbox\//.test(card.path);

/** A Page path's file name without `.md`. */
export const pageName = (path: string) => path.slice(path.lastIndexOf("/") + 1).replace(/\.md$/, "");

/** What the Board's keys do. */
export type BoardAction =
  | "column"
  | "card"
  | "view"
  | "add"
  | "filter"
  | "done"
  | "recent"
  | "open"
  | "run"
  | "menu"
  | "next"
  | "move"
  | "priority"
  | "tick"
  | "plan"
  | "grill"
  | "file"
  | "unfiled"
  | "pipeline"
  | "stack"
  | "density"
  | "close";

/** The Board's own keys, shown in its header. */
export const BOARD_KEYS: KeyBinding<BoardAction>[] = [
  { keys: ["h", "l"], action: "column", label: "column" },
  { keys: ["j", "k"], action: "card", label: "card" },
  { keys: ["v"], action: "view", label: "view" },
  { keys: ["a"], action: "add", label: "add" },
  { keys: ["/"], action: "filter", label: "filter" },
  { keys: ["D"], action: "done", label: "done" },
  { keys: ["r"], action: "recent", label: "recent" },
  { keys: ["u"], action: "unfiled", label: "no project" },
  { keys: ["z"], action: "density", label: "compact cards" },
  { keys: ["Escape"], action: "close", label: "close", hidden: true },
];

/** The keys on the selected card, shown in the Board's hint line. */
export const CARD_KEYS: KeyBinding<BoardAction>[] = [
  { keys: ["Enter"], action: "open", label: "open" },
  { keys: ["R"], action: "run", label: "run" },
  { keys: ["."], action: "menu", label: "menu" },
  { keys: [">"], action: "next", label: "next" },
  { keys: ["m"], action: "move", label: "move" },
  { keys: ["p"], action: "priority", label: "priority" },
  { keys: ["x"], action: "tick", label: "tick" },
  { keys: ["P"], action: "plan", label: "make plan" },
  { keys: ["G"], action: "grill", label: "grill with Claude" },
  { keys: ["f"], action: "file", label: "move to project" },
  { keys: ["i"], action: "pipeline", label: "pipeline" },
  { keys: ["s"], action: "stack", label: "stack" },
];

/** The card keys that would act on a plan while one of its ticket rows is selected: they wait for the fold (h). */
export const PLAN_ONLY_KEYS: readonly BoardAction[] = ["run", "menu", "next", "move", "priority", "tick", "plan", "grill", "file"];

/** A Page card's column in words, as the Board heads it ("Doing", "Awaiting you"). */
export const columnWord = (column: string | null | undefined): string =>
  COLUMNS.find((c) => c.id === column)?.label ?? column ?? "";

/** The chip token a Page card's column is coloured with (`--chips-<token>`). */
export const columnToken = (column: string | null | undefined): string | undefined => COLUMNS.find((c) => c.id === column)?.token;

/** One item of a Card's menu (`.` or a right-click): its key and what it does. */
export interface MenuItem {
  id: string;
  key: string;
  label: string;
  priority?: 1 | 2 | 3;
  status?: CardStatus;
}

export const MENU_ITEMS: MenuItem[] = [
  { id: "open", key: "Enter", label: "Open" },
  { id: "p1", key: "1", label: "Priority 1", priority: 1 },
  { id: "p2", key: "2", label: "Priority 2", priority: 2 },
  { id: "p3", key: "3", label: "Priority 3", priority: 3 },
  { id: "awaiting-you", key: "a", label: "Awaiting you", status: "awaiting-you" },
  { id: "doing", key: "i", label: "Doing", status: "in-progress" },
  { id: "blocked", key: "b", label: "Blocked", status: "blocked" },
  { id: "todo", key: "t", label: "To do", status: "todo" },
  { id: "tick", key: "x", label: "Tick" },
];

/**
 * A card's menu: the common items, then (an agent's next step) "Run:
 * <step>" (r), and (a Page card) its Sessions (S): its plan's, else its own.
 */
export function menuItems(card: Card): MenuItem[] {
  const items = [...MENU_ITEMS];
  if (card.page?.run) items.push({ ...RUN_ITEM, label: `Run: ${card.page.run}` });
  else if (offersAnyway(card.page?.guard)) items.push({ ...ANYWAY_ITEM, label: anywayLabel(card.page?.guard) });
  if (card.page) items.push(SESSIONS_ITEM);
  return items;
}

/** The menu's Run (an agent's next step) and Sessions (its plan's, else its Page's), on the cards that have them. */
export const RUN_ITEM: MenuItem = { id: "run", key: "r", label: "Run" };
export const SESSIONS_ITEM: MenuItem = { id: "sessions", key: "S", label: "Sessions…" };
/** A ticket in progress (Doing) with no agent heard: build it again anyway (the in-progress guard). */
export const ANYWAY_ITEM: MenuItem = { id: "anyway", key: "B", label: ANYWAY_LABEL };
