// The Board's columns (per view), what `>` does to a card, a card's chips
// and what a Page card shows. A Page card (the Agent view's one card per
// Page) is moved through its frontmatter (`set_page`), a todo through its
// line (`set_card`): both take the same `CardEdit` here, `pageEdit` turns it
// into a Page card's.
import {
  isCardStatus,
  type Board,
  type BoardView,
  type Card,
  type CardEdit,
  type CardStatus,
  type DoneWindow,
  type PageEdit,
} from "../api";
import { type Chip, chip } from "../chips";
import type { KeyBinding } from "../keymap";

/** A status column (its Cards have that status), Done or Recently modified. */
export type ColumnId = CardStatus | "done" | "recent";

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
  { id: "in-progress", label: "In progress", field: "in_progress", token: "in-progress" },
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
    .filter((c) => view !== "personal" || (c.id !== "awaiting-you" && c.id !== "blocked"))
    .map((c) => (view === "personal" && c.id === "in-progress" ? { ...c, label: "Doing" } : c));
}

export const DONE_WINDOWS: { id: DoneWindow; label: string }[] = [
  { id: "this-week", label: "This week" },
  { id: "last-week", label: "Last week" },
  { id: "all", label: "All" },
];

/**
 * What moving `card` from column `from` to column `to` changes, or null
 * for nothing (the same column, or Recently modified, which isn't a state).
 */
export function moveChange(card: Card, from: ColumnId, to: ColumnId): CardEdit | null {
  if (to === from || to === "recent") return null;
  if (to === "done") return card.done ? null : { done: true };
  const change: CardEdit = { status: to };
  if (card.done) change.done = false;
  return change;
}

/**
 * `>`, the next state: Awaiting you or To do → In progress → done
 * (ticked); Blocked → In progress; any other status → Awaiting you. Null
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

/** A card edit as a Page card's: the status is its column. */
export function pageEdit(edit: CardEdit): PageEdit {
  const out: PageEdit = {};
  if (edit.status) out.column = edit.status;
  else if (edit.done !== undefined) out.done = edit.done;
  if (edit.priority) out.priority = edit.priority;
  return out;
}

/** A Page card's progress: its open of all task lines, or a grill round's questions; null with none. */
export function progressOf(card: Card): string | null {
  const p = card.page?.progress;
  if (!p || !p.total) return null;
  return `${p.open}/${p.total} ${card.round ? "questions open" : "open"}`;
}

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
  | "menu"
  | "next"
  | "move"
  | "priority"
  | "tick"
  | "plan"
  | "grill"
  | "file"
  | "unfiled"
  | "close";

/** The Board's own keys, shown in its header. */
export const BOARD_KEYS: KeyBinding<BoardAction>[] = [
  { keys: ["h", "l"], action: "column", label: "column" },
  { keys: ["j", "k"], action: "card", label: "card" },
  { keys: ["v"], action: "view", label: "view" },
  { keys: ["a"], action: "add", label: "add" },
  { keys: ["/"], action: "filter", label: "filter" },
  { keys: ["d"], action: "done", label: "done" },
  { keys: ["r"], action: "recent", label: "recent" },
  { keys: ["u"], action: "unfiled", label: "unfiled" },
  { keys: ["Escape"], action: "close", label: "close", hidden: true },
];

/** The keys on the selected card, shown in the Board's hint line. */
export const CARD_KEYS: KeyBinding<BoardAction>[] = [
  { keys: ["Enter"], action: "open", label: "open" },
  { keys: ["."], action: "menu", label: "menu" },
  { keys: [">"], action: "next", label: "next" },
  { keys: ["m"], action: "move", label: "move" },
  { keys: ["p"], action: "priority", label: "priority" },
  { keys: ["x"], action: "tick", label: "tick" },
  { keys: ["P"], action: "plan", label: "make plan" },
  { keys: ["G"], action: "grill", label: "grill with Claude" },
  { keys: ["f"], action: "file", label: "file to project" },
];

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
  { id: "in-progress", key: "i", label: "In progress", status: "in-progress" },
  { id: "blocked", key: "b", label: "Blocked", status: "blocked" },
  { id: "todo", key: "t", label: "To do", status: "todo" },
  { id: "tick", key: "x", label: "Tick" },
];
