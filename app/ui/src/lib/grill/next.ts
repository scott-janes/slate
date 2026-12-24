// "Copy next": what continues a grill in Claude Code once a round is
// answered. The sw grill skill re-reads the round when told `next`; when the
// round's plan is known (its `plan.md` beside the `grill/` folder, or beside
// the round itself), `/sw:grill "<plan.md's absolute path>"` resumes it from
// a fresh session too.
import { grillCommand } from "../todos";

/** The plan.md of the round at `round` (Space-relative) among `pages`, or null. */
export function planOfRound(round: string, pages: readonly string[]): string | null {
  const dir = round.split("/").slice(0, -1);
  const candidates = [[...dir.slice(0, -1), "plan.md"], [...dir, "plan.md"]]
    .filter((parts) => parts.length > 1 || dir.length === 0)
    .map((parts) => parts.join("/"));
  return candidates.find((p) => pages.includes(p)) ?? null;
}

/** What "Copy next" copies for the round at `round` in the Space at `root`. */
export function nextCommand(root: string | null, round: string, pages: readonly string[]): string {
  const plan = planOfRound(round, pages);
  return plan && root ? grillCommand(root, plan) : "next";
}
