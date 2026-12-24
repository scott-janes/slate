// Personal todos in the UI: the "Grill with Claude" command a todo copies,
// and the `slate://<space>/open/<path>` link it uses (encoded as slate-core
// `links::Link::open` does).
import type { Card } from "./api";

/** A Space's todo list (slate-core `cards::TODO_PAGE`). */
export const TODO_PAGE = "todo.md";

/** Where the Board's `a` adds Cards: `cards.md` in the Inbox (`inbox/`, or `Inbox/`). */
export const INBOX_CARDS = ["inbox/cards.md", "Inbox/cards.md"];

/** One path segment percent-encoded as the core does: only A-Z a-z 0-9 - . _ ~ stay. */
function encode(segment: string): string {
  return Array.from(new TextEncoder().encode(segment), (b) => {
    const c = String.fromCharCode(b);
    return /[A-Za-z0-9\-._~]/.test(c) ? c : `%${b.toString(16).toUpperCase().padStart(2, "0")}`;
  }).join("");
}

/** `slate://<space>/open/<path>` for the Page at `path` (a trailing `.md` dropped). */
export function openLink(space: string, path: string): string {
  return `slate://${space}/open/${path.replace(/\.md$/, "").split("/").map(encode).join("/")}`;
}

/**
 * What "Grill with Claude" copies for a todo: `/sw:grill <slate link>`. A
 * todo made into a plan (its title is the link `[[plan]]`) links the plan;
 * any other links its Page, followed by its title.
 */
export function grillCommand(card: Card): string {
  const plan = /^\[\[([^\]|]+)(?:\|[^\]]*)?\]\]$/.exec(card.title)?.[1];
  if (plan) return `/sw:grill ${openLink(card.space, plan)}`;
  return `/sw:grill ${openLink(card.space, card.path)} ${card.title}`;
}
