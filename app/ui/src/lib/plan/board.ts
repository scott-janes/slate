// The Board's columns, what `>` does to a Card, and a Card's chips.
import { STATUSES, type Board, type Card, type CardChange, type DoneWindow } from "../api";
import { type Chip, chip } from "../chips";

export type ColumnId = "awaiting-you" | "in-progress" | "blocked" | "done" | "recent";

export interface Column {
  id: ColumnId;
  label: string;
  /** Where its Cards are in a `Board`. */
  field: keyof Omit<Board, "facets">;
  /** The chip token its dot is coloured with (`--chips-<token>`). */
  token: string;
}

/** Left to right. Done is narrow (titles only); Recently modified shows with `r`. */
export const COLUMNS: Column[] = [
  { id: "awaiting-you", label: "Awaiting you", field: "awaiting", token: "awaiting-you" },
  { id: "in-progress", label: "In progress", field: "in_progress", token: "in-progress" },
  { id: "blocked", label: "Blocked", field: "blocked", token: "blocked" },
  { id: "done", label: "Done", field: "done", token: "done" },
  { id: "recent", label: "Recently modified", field: "recent", token: "fg" },
];

export const DONE_WINDOWS: { id: DoneWindow; label: string }[] = [
  { id: "this-week", label: "This week" },
  { id: "last-week", label: "Last week" },
  { id: "all", label: "All" },
];

/**
 * What moving `card` from column `from` to column `to` changes, or null
 * for nothing (the same column, or Recently modified, which isn't a state).
 */
export function moveChange(card: Card, from: ColumnId, to: ColumnId): CardChange | null {
  if (to === from || to === "recent") return null;
  if (to === "done") return card.done ? null : { done: true };
  const change: CardChange = { status: to };
  if (card.done) change.done = false;
  return change;
}

/**
 * `>`, the next state: Awaiting you → In progress → done (ticked);
 * Blocked → In progress; any other status → Awaiting you. Null when done.
 */
export function nextChange(card: Card): CardChange | null {
  if (card.done) return null;
  switch (card.status) {
    case "awaiting-you":
    case "blocked":
      return { status: "in-progress" };
    case "in-progress":
      return { done: true };
    default:
      return { status: "awaiting-you" };
  }
}

/**
 * A Card's chips: its priority (shaped P1 filled, P2 outlined, P3 plain),
 * its status only when it is a real one, and its kind as a quieter chip.
 */
export function chipsOf(card: Card): (Chip & { key: string })[] {
  const out: (Chip & { key: string })[] = [];
  const add = (key: string, value: string) => {
    const c = chip(key, value);
    if (c) out.push({ ...c, key });
  };
  if (card.priority) add("priority", String(card.priority));
  if ((STATUSES as readonly string[]).includes(card.status)) add("status", card.status);
  if (card.kind) add("kind", card.kind);
  return out;
}

/** A Page path's file name without `.md`. */
export const pageName = (path: string) => path.slice(path.lastIndexOf("/") + 1).replace(/\.md$/, "");
