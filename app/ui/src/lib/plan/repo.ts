// A ticket's repo status in words for its Board card and the stack view
// (slate-core `repo_status`), and which plan a card belongs to (what `i`
// and `s` on the Board open).
import type { Card, PrStatus, RepoStatus } from "../api";
import { ago } from "../time";

/** One piece of a repo status line; `tone` colours it. */
export interface RepoBit {
  key: "branch" | "sync" | "dirty" | "pr" | "ci" | "commits" | "commit" | "none";
  text: string;
  tone?: "good" | "bad" | "warn";
}

export const prLabel = (pr: PrStatus) => `PR #${pr.number} ${pr.state}`;

const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;

/**
 * The bits of a repo status, in order: the branch; stacked, ahead/behind,
 * uncommitted files, the PR and its CI; trunk, the ticket's commit count;
 * then the last commit with its age (at `now`, seconds).
 */
export function repoBits(s: RepoStatus, now = Date.now() / 1000): RepoBit[] {
  const out: RepoBit[] = [{ key: "branch", text: s.branch ?? s.base }];
  if (s.flow === "stacked" && !s.exists) return [...out, { key: "none", text: "no branch yet" }];
  if (s.flow === "stacked") {
    const sync = [s.ahead ? `↑${s.ahead}` : "", s.behind ? `↓${s.behind}` : ""].filter(Boolean).join(" ");
    if (sync) out.push({ key: "sync", text: sync });
  } else {
    out.push({ key: "commits", text: s.commits.length ? plural(s.commits.length, "commit") : "no commits yet" });
  }
  if (s.dirty) out.push({ key: "dirty", text: `${s.dirty} uncommitted`, tone: "warn" });
  if (s.pr) {
    out.push({ key: "pr", text: prLabel(s.pr) });
    if (s.pr.checks !== "none")
      out.push({
        key: "ci",
        text: `CI ${s.pr.checks}`,
        tone: s.pr.checks === "passing" ? "good" : s.pr.checks === "failing" ? "bad" : undefined,
      });
  }
  if (s.last_commit)
    out.push({ key: "commit", text: `${s.last_commit.short} ${s.last_commit.subject} · ${ago(s.last_commit.time, now)}` });
  return out;
}

/** The `plan.md` of the plan a card belongs to: a plan its own, a ticket, round or spec its plan's. */
export function planOf(card: Card): string | null {
  if (!card.page) return null;
  if (card.kind === "plan") return card.path;
  return card.page.plan ?? null;
}

/** Whether a card is a ticket's Page card (it shows its repo status). */
export const isTicket = (card: Card) => !!card.page && card.kind === "ticket";
