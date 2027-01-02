// Personal todos in the UI: the plan a todo was made into, and where todos
// and Board Cards go.
import type { ModeContext } from "./modes";
import type { Card } from "./api";

/** A Space's todo list (slate-core `cards::TODO_PAGE`). */
export const TODO_PAGE = "todo.md";

/** Where the Board's `a` adds Cards: `cards.md` in the Inbox (`inbox/`, or `Inbox/`). */
export const INBOX_CARDS = ["inbox/cards.md", "Inbox/cards.md"];

/** The heading a new plan (the Plan template) is written under first. */
export const PLAN_PROBLEM = "## Problem";

/** Says a plan was made (P, ▶ Plan it): a toast whose Open plan opens it in WRITE, typing under `## Problem`. */
export function planMade(ctx: Pick<ModeContext, "notify" | "openToWrite">, plan: string) {
  ctx.notify(`Made the plan ${plan}`, { label: "Open plan", run: () => void ctx.openToWrite(plan, PLAN_PROBLEM) });
}

/** The plan a todo was made into: its title is the plan's link (`[[inbox/x]]` → `inbox/x.md`); else null. */
export function planOf(card: Card): string | null {
  const plan = /^\[\[([^\]|]+)(?:\|[^\]]*)?\]\]$/.exec(card.title)?.[1];
  return plan ? `${plan}.md` : null;
}
