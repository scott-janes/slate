// A ticket's wave in words (slate-core `waves`, "A plan's waves" in
// `docs/space-format/pipeline.md`): the short chip an expanded plan card's
// row, the stack view and a ticket's header pill show, and its tooltip.
import type { WaveIssue } from "../api";

export interface WaveChip {
  /** `W2`, or `no wave`. */
  label: string;
  /** What it means, for the tooltip. */
  tip: string;
  /** True when the ticket has no wave (drawn as a warning). */
  issue: boolean;
}

/** A list of ids in words: `A`, `A and B`, `A, B and C`. */
const ids = (list: string[]) => (list.length < 2 ? list.join("") : `${list.slice(0, -1).join(", ")} and ${list[list.length - 1]}`);

/** Why a ticket has no wave, in one sentence. */
export function issueText(issue: WaveIssue): string {
  switch (issue.kind) {
    case "missing":
      return `blocked_by names ${ids(issue.ids)}, which ${issue.ids.length > 1 ? "aren't tickets" : "isn't a ticket"} of this plan`;
    case "cycle":
      return `${ids(issue.ids)} wait on each other`;
    case "waits":
      return `waits on ${ids(issue.ids)}, which ${issue.ids.length > 1 ? "have" : "has"} no wave`;
  }
}

/** A ticket's wave chip, or null when it has none to show (a done ticket). */
export function waveChip(wave: number | null, issue: WaveIssue | null): WaveChip | null {
  if (wave !== null)
    return { label: `W${wave}`, tip: `Wave ${wave}: can be built side by side with the plan's other wave ${wave} tickets`, issue: false };
  if (issue) return { label: "no wave", tip: `No wave: ${issueText(issue)}`, issue: true };
  return null;
}
