// The fake backend's commands for code reviews.
import { type CodeEntry, type CodeFile, type CodeReview } from "../lib/api";
import { countLines, diffLines } from "../lib/diff";
import type { FakeCodeFile } from "./defaults";
import { fakeLinkedCards, front } from "./rules";
import { type FakeState, UNHANDLED } from "./state";

/** Answers `cmd` if it is one of this area's commands, else `UNHANDLED`. */
export function codeCommands(F: FakeState, cmd: string, args: Record<string, unknown>): unknown {
  switch (cmd) {
    case "code_reviews":
      return entries(F, F.shown(args.space));
    case "code_review": {
      const entry = entries(F, F.shown(args.space)).find((e) => e.path === args.path);
      if (!entry) throw `\`${args.path}\` isn't waiting for a code review`;
      const files = (F.options.codeReviews?.[entry.path] ?? []).map(codeFile);
      return { entry, diff: { base: entry.range.base ?? "", head: entry.range.head, files } } satisfies CodeReview;
    }
    default:
      return UNHANDLED;
  }
}

/** The cards whose action is a code review. */
function entries(F: FakeState, space: string): CodeEntry[] {
  const here = F.pagesOf(space);
  return fakeLinkedCards(space, here)
    .filter((c) => c.page?.action?.kind === "code-review")
    .map((c) => ({
      path: c.path,
      title: c.title,
      kind: c.kind as CodeEntry["kind"],
      plan: c.kind === "plan" ? c.path : c.page!.plan,
      plan_title: c.kind === "plan" ? c.title : c.page!.plan_title,
      project: c.project,
      range: { base: front(here[c.path], "review_base"), head: front(here[c.path], "review_head")! },
    }));
}

function codeFile({ path, old_path = null, base, head, no_text = null }: FakeCodeFile): CodeFile {
  const hunks = diffLines(base ?? "", head ?? "");
  const status = old_path ? "renamed" : no_text ? "modified" : base === undefined ? "added" : head === undefined ? "deleted" : "modified";
  return { path, old_path, status, ...countLines(hunks), base: base ?? "", head: head ?? "", hunks, no_text };
}
