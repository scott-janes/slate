// The fake backend's commands for code reviews.
import { type CodeEntry, type CodeFile, type CodeReview, type ReviewEdit, type ReviewPage } from "../lib/api";
import { countLines, diffLines } from "../lib/diff";
import type { FakeCodeFile } from "./defaults";
import { fakeLinkedCards, front } from "./rules";
import { type FakeState, UNHANDLED, reviewPageOf } from "./state";

/** Answers `cmd` if it is one of this area's commands, else `UNHANDLED`. */
export function codeCommands(F: FakeState, cmd: string, args: Record<string, unknown>): unknown {
  switch (cmd) {
    case "code_reviews":
      return entries(F, F.shown(args.space));
    case "code_review": {
      const entry = entries(F, F.shown(args.space)).find((e) => e.path === args.path);
      if (!entry) throw `\`${args.path}\` isn't waiting for a code review`;
      const files = (F.options.codeReviews?.[entry.path] ?? []).map(codeFile);
      return { entry, diff: { base: entry.range.base ?? "", head: entry.range.head, files }, page: page(F, entry.path) } satisfies CodeReview;
    }
    case "code_review_page":
      F.shown(args.space);
      return page(F, args.path as string);
    case "edit_code_review":
      F.shown(args.space);
      return editPage(F, args.path as string, args.edit as ReviewEdit);
    default:
      return UNHANDLED;
  }
}

const page = (F: FakeState, path: string): ReviewPage => structuredClone(F.codePages[path] ?? { path: null, comments: [], viewed: [] });

/** As slate-core's `edit_code_review`, on what the fake keeps instead of a Page's text. */
function editPage(F: FakeState, path: string, edit: ReviewEdit): ReviewPage {
  const now = (F.codePages[path] ??= { path: reviewPageOf(path), comments: [], viewed: [] });
  const found = () => {
    const comment = "id" in edit && now.comments.find((c) => c.id.split(":")[1] === edit.id.split(":")[1]);
    if (!comment) throw "that comment isn't on the Page any more, or says something else now";
    return comment;
  };
  if (edit.kind === "comment") {
    const { location, quote, at, text } = edit;
    const n = now.comments.length + 1;
    now.comments.push({ id: `${n}:c${n}`, location, text: text.trim(), quote, at, resolved: false, replies: [] });
  } else if (edit.kind === "reply") found().replies.push({ by: "you", text: edit.text.trim() });
  else if (edit.kind === "resolve") found().resolved = edit.resolved;
  else now.viewed = [...now.viewed.filter((p) => p !== edit.path), ...(edit.viewed ? [edit.path] : [])];
  return page(F, path);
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
