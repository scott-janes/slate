// An expanded plan card's ticket list (`PlanTickets.svelte`): its rows,
// open work first in the groups slate-core sorted them into (Doing,
// Awaiting you, Next, Blocked), at most `PLAN_CAP` of them then "+N more"
// (the Pipeline, `i`, lists them all), then "N done ▸", which shows the
// done ones under it when open. The first Next is marked `next`. The keys
// on a selected row are `PLAN_ROW_KEYS`; `sub` on the Board is an index
// into these rows.
import type { KeyBinding } from "../keymap";
import type { Guard, RolledTicket, Rollup, TicketGroup } from "../api";

/** The open rows an expanded plan card shows before "+N more". */
export const PLAN_CAP = 8;

export type PlanRow =
  | {
      kind: "ticket";
      ticket: RolledTicket;
      /** The first unblocked To do: what to build next. */
      next: boolean;
      /** The first of its group: its group's heading goes above it. */
      first: boolean;
    }
  /** The open tickets past the cap. */
  | { kind: "more"; count: number }
  /** The done tickets' count, folded or open. */
  | { kind: "done"; count: number; open: boolean };

/** A group's heading. */
export const GROUP_LABELS: Record<TicketGroup, string> = {
  doing: "Doing",
  "awaiting-you": "Awaiting you",
  next: "Next",
  blocked: "Blocked",
  done: "Done",
};

/** The rows of a plan card's list, `doneOpen` when its done tickets show. */
export function planRows(rollup: Rollup, doneOpen: boolean): PlanRow[] {
  const open = rollup.tickets.filter((t) => t.group !== "done");
  const done = rollup.tickets.filter((t) => t.group === "done");
  const nextAt = open.findIndex((t) => t.group === "next");
  const rows: PlanRow[] = open
    .slice(0, PLAN_CAP)
    .map((t, i) => ({ kind: "ticket", ticket: t, next: i === nextAt, first: i === 0 || open[i - 1].group !== t.group }));
  if (open.length > PLAN_CAP) rows.push({ kind: "more", count: open.length - PLAN_CAP });
  if (done.length) {
    rows.push({ kind: "done", count: done.length, open: doneOpen });
    if (doneOpen) rows.push(...done.map((t): PlanRow => ({ kind: "ticket", ticket: t, next: false, first: false })));
  }
  return rows;
}

/** A ticket's title without the id it starts with ("TICK-033: Layout pass" → "Layout pass"). */
export const ticketTitle = (t: RolledTicket) =>
  t.title.replace(new RegExp(`^${t.id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}[:\\s—–-]*`), "") || t.title;

/**
 * Whether a row's ticket can be built from the list: in progress or next,
 * never blocked, awaiting you or done, and never while the in-progress guard
 * holds it (another ticket of the plan building, or itself in progress).
 */
export const buildable = (row: PlanRow | null): row is Extract<PlanRow, { kind: "ticket" }> =>
  row?.kind === "ticket" && (row.ticket.group === "doing" || row.ticket.group === "next") && !row.ticket.guard;

/** Whether a row offers Build in a worktree: a ready (Next) ticket while another of its plan is building in the checkout. */
export const worktreeable = (row: PlanRow | null): boolean =>
  row?.kind === "ticket" && row.ticket.group === "next" && row.ticket.guard?.kind === "busy";

/** A selected row's key hints: R builds, W builds in a worktree, <cr> opens or goes to its blocker. */
export function rowHints(row: PlanRow): [string, string][] {
  if (row.kind === "more") return [["<cr>", "pipeline"], ["h", "fold"]];
  if (row.kind === "done") return [[row.open ? "h" : "l", row.open ? "fold done" : "show done"], ["<cr>", row.open ? "fold done" : "show done"]];
  const t = row.ticket;
  if (t.group === "blocked" && t.blocked_by.length) return [["<cr>", `go to ${t.blocked_by[0]}`], ["h", "fold"]];
  const run: [string, string][] = buildable(row) ? [["R", `build ${t.id}`]] : worktreeable(row) ? [["W", `build ${t.id} in a worktree`]] : [];
  return [...run, ["<cr>", "open"], ["h", t.group === "done" ? "fold done" : "fold"]];
}

/** A row's in-progress guard (a ticket row's), if any. */
export const rowGuard = (row: PlanRow | null): Guard | null => (row?.kind === "ticket" ? (row.ticket.guard ?? null) : null);

/** What the keys on a selected row do. */
export type PlanRowAction = "build" | "worktree" | "open" | "done";

/** The keys on a selected row of an expanded plan card (before the Board's own). */
export const PLAN_ROW_KEYS: KeyBinding<PlanRowAction>[] = [
  { keys: ["R"], action: "build", label: "build" },
  { keys: ["W"], action: "worktree", label: "build in a worktree" },
  { keys: ["Enter"], action: "open", label: "open" },
  { keys: ["l", "h"], action: "done", label: "show or fold done" },
];

/** The dot colour token of a ticket's column. */
export const dotToken = (t: RolledTicket) => (t.column === "todo" ? "fg" : t.column === "doing" ? "in-progress" : t.column);
