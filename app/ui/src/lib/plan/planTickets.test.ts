import { describe, expect, it } from "vitest";
import type { Card, RolledTicket, Rollup, TicketGroup } from "../api";
import { doneShare, progressOf } from "./board";
import { PLAN_CAP, planRows, ticketTitle } from "./planTickets";

const ticket = (n: number, group: TicketGroup, more: Partial<RolledTicket> = {}): RolledTicket => {
  const id = `TICK-${String(n).padStart(3, "0")}`;
  const column = group === "next" ? "todo" : group === "awaiting-you" ? "awaiting-you" : group;
  return { path: `p/tickets/${id}.md`, id, title: `${id}: Ticket ${n}`, stage: null, column, group, priority: null, blocked_by: [], wave: null, wave_issue: null, ...more };
};

const rollup = (tickets: RolledTicket[]): Rollup => ({
  open: tickets.filter((t) => t.group !== "done").length,
  total: tickets.length,
  tickets,
});

const planCard = (r: Rollup): Card => ({
  id: "p/plan.md",
  space: "notes",
  path: "p/plan.md",
  line: 1,
  title: "Plan",
  done: false,
  status: "in-progress",
  project: null,
  kind: "plan",
  agent: "claude",
  priority: null,
  done_date: null,
  due: null,
  group: null,
  personal: false,
  round: null,
  page: { column: "doing", type: "plan", status: "doing", stage: null, progress: { open: 0, total: 0 }, action: null, plan: null, plan_title: null, tickets: r, rolled_up: false },
});

/** 31 done, one in progress, two next, three blocked: slate v1 as the review saw it. */
const v1 = () =>
  rollup([
    ticket(32, "doing"),
    ticket(36, "next"),
    ticket(37, "next"),
    ticket(33, "blocked", { blocked_by: ["TICK-036"] }),
    ticket(34, "blocked", { blocked_by: ["TICK-033"] }),
    ticket(35, "blocked", { blocked_by: ["TICK-034"] }),
    ...Array.from({ length: 31 }, (_, i) => ticket(i + 1, "done")),
  ]);

describe("a plan card's count", () => {
  it("reads its bar: done of all, and the meter is the same share", () => {
    const card = planCard(v1());
    expect(progressOf(card)).toBe("31/37 done");
    expect(Math.round(doneShare(card))).toBe(84);
  });
});

describe("a plan card's ticket rows", () => {
  it("are open work first in groups, Done folded to its count, the first Next marked next", () => {
    const rows = planRows(v1(), false);
    expect(rows.map((r) => (r.kind === "ticket" ? `${r.ticket.id} ${r.ticket.group}${r.next ? " next" : ""}` : `${r.kind} ${r.count}`))).toEqual([
      "TICK-032 doing",
      "TICK-036 next next",
      "TICK-037 next",
      "TICK-033 blocked",
      "TICK-034 blocked",
      "TICK-035 blocked",
      "done 31",
    ]);
    expect(rows[0]).toMatchObject({ first: true });
    expect(rows[1]).toMatchObject({ first: true });
    expect(rows[2]).toMatchObject({ first: false });
  });

  it("show the done ones after their count when it is open", () => {
    const rows = planRows(v1(), true);
    expect(rows).toHaveLength(7 + 31);
    expect(rows[6]).toMatchObject({ kind: "done", count: 31, open: true });
    expect(rows[7]).toMatchObject({ kind: "ticket", ticket: { id: "TICK-001" }, first: false });
  });

  it("cap the open ones at 8, then +N more (the Pipeline lists them all)", () => {
    const many = rollup(Array.from({ length: 11 }, (_, i) => ticket(i + 1, "next")));
    const rows = planRows(many, false);
    expect(PLAN_CAP).toBe(8);
    expect(rows.filter((r) => r.kind === "ticket")).toHaveLength(8);
    expect(rows.at(-1)).toEqual({ kind: "more", count: 3 });
  });

  it("hide empty groups and have no Done row with none done", () => {
    const rows = planRows(rollup([ticket(1, "blocked")]), false);
    expect(rows).toHaveLength(1);
    expect(rows[0]).toMatchObject({ kind: "ticket", first: true, next: false });
  });
});

describe("a ticket's title on its plan card", () => {
  it("drops the id it starts with, however it is joined", () => {
    expect(ticketTitle(ticket(33, "next"))).toBe("Ticket 33");
    expect(ticketTitle({ ...ticket(33, "next"), title: "TICK-033 — Layout pass" })).toBe("Layout pass");
    expect(ticketTitle({ ...ticket(33, "next"), title: "Layout pass" })).toBe("Layout pass");
  });
});
