// The fake backend's commands for code reviews.
import { type ChangesAsked, type ChangesSent, type CheckReport, type CodeComment, type CodeCommitPlace, type CodeCommits, type CodeDiff, type CodeEntry, type CodeFile, type CodeHeld, type CodeLocation, type CodeReview, type CodeSeen, type CodeServers, type Definition, type LanguageServer, type ReviewEdit, type ReviewPage, type TourStep, type TourView } from "../lib/api";
import { countLines, diffLines, linesOf } from "../lib/diff";
import type { FakeCodeFile, FakeTourStep } from "./defaults";
import { boardCommands } from "./board";
import { fakeLinkedCards, front } from "./rules";
import { type FakeState, UNHANDLED, reviewPageOf } from "./state";

/** Two of slate-core's table. */
const SERVERS = [
  { name: "rust-analyzer", extensions: ["rs"], command: "rust-analyzer" },
  { name: "svelteserver", extensions: ["svelte"], command: "svelteserver --stdio" },
];

/** Answers `cmd` if it is one of this area's commands, else `UNHANDLED`. */
export function codeCommands(F: FakeState, cmd: string, args: Record<string, unknown>): unknown {
  switch (cmd) {
    case "code_reviews":
      return entries(F, F.shown(args.space));
    case "code_review": {
      const entry = entries(F, F.shown(args.space)).find((e) => e.path === args.path);
      if (!entry) throw `\`${args.path}\` isn't waiting for a code review`;
      return { ...opened(F, entry, args.whole as boolean), check: reportOn(F.pagesOf(F.shown(args.space)), entry) } satisfies CodeReview;
    }
    case "code_review_commits":
    case "code_review_commit": {
      const entry = entries(F, F.shown(args.space)).find((e) => e.path === args.path);
      if (!entry) throw `\`${args.path}\` isn't waiting for a code review`;
      const diffs = commitDiffs(F, entry, args.whole as boolean);
      if (cmd === "code_review_commits") return listed(F, entry, diffs, args.held as CodeHeld | null);
      const diff = diffs.find((d) => d.head === args.sha);
      if (!diff) throw `commit ${args.sha} isn't one of this code review's`;
      return diff;
    }
    case "code_review_page":
      F.shown(args.space);
      return page(F, args.path as string);
    case "code_tour":
      F.shown(args.space);
      return { writing: false, failed: null, run: 0, ...F.options.codeTourRuns?.[args.path as string] } satisfies TourView;
    case "write_code_tour": {
      F.shown(args.space);
      const runs = (F.options.codeTourRuns ??= {});
      const run = (runs[args.path as string]?.run ?? 0) + 1;
      runs[args.path as string] = { writing: true, run };
      return null;
    }
    case "edit_code_review":
      F.shown(args.space);
      return editPage(F, args.path as string, args.edit as ReviewEdit);
    case "approve_code_review": {
      const entry = entries(F, F.shown(args.space)).find((e) => e.path === args.path);
      if (!entry) throw `\`${args.path}\` isn't waiting for a code review`;
      const seen = args.seen as CodeSeen;
      if (seen.range.head !== entry.range.head) throw "not approved: the build has made new commits since you opened this review. Here they are";
      if (page(F, entry.path).comments.some((c) => c.blocking && !seen.comments.includes(c.id)))
        throw "not approved: an open comment came in that you hadn't seen. Look at it, then approve again";
      return boardCommands(F, "set_page", { space: args.space, path: args.path, edit: { column: "done" } });
    }
    case "request_code_changes": {
      const entry = entries(F, F.shown(args.space)).find((e) => e.path === args.path);
      if (!entry) throw `\`${args.path}\` isn't waiting for a code review`;
      const { range, note } = args.asked as ChangesAsked;
      if (range.head !== entry.range.head) throw "not sent: the build has made new commits since you opened this review. Here they are";
      if (note.trim()) editPage(F, entry.path, { kind: "comment", location: null, quote: null, at: range.head, text: note });
      F.codeRounds[entry.path] = { ...F.codeRounds[entry.path], since: range.head };
      boardCommands(F, "set_page", { space: args.space, path: args.path, edit: { column: "doing" } });
      const prompt = `/sw:build "/notes/${entry.path}" review "/notes/${reviewPageOf(entry.path)}"`;
      return { agent: "Claude", prompt, held: F.options.changesHeld ?? null } satisfies ChangesSent;
    }
    case "open_code_servers":
      F.shown(args.space);
      return { paths: [], missing: [], no_checkout: null, no_checkout_why: null, ...F.options.codeServers } satisfies CodeServers;
    case "close_code_servers":
      return null;
    case "code_hover":
      return F.options.codeHovers?.[`${args.path}:${args.line}:${args.column}`] ?? [];
    case "code_definition":
      return F.options.codeDefinitions?.[`${args.path}:${args.line}:${args.column}`] ?? ({ kind: "unknown" } satisfies Definition);
    case "language_servers":
      return SERVERS.map(({ name, extensions, command }) => {
        const program = (F.settings.code_review?.servers?.[name]?.command || command).split(" ")[0];
        return { name, extensions, command, found: F.options.serverPaths?.[program] ?? null };
      }) satisfies LanguageServer[];
    default:
      return UNHANDLED;
  }
}

/** What slate-core's `code_review` opens; where comments are now is as the test says (`FakeComment.now`). */
function opened(F: FakeState, entry: CodeEntry, whole: boolean): Omit<CodeReview, "check"> {
  const { base, head } = entry.range;
  const { since = null, lost = null, files: fresh = [] } = F.codeRounds[entry.path] ?? {};
  const passed = since !== null && since !== head;
  const only_new = passed && !whole;
  const files = ((only_new ? fresh : F.options.codeReviews?.[entry.path]) ?? []).map(codeFile);
  const said = page(F, entry.path);
  return {
    entry,
    diff: { base: only_new ? since : (base ?? ""), head, files },
    page: said,
    tour: F.options.codeTours?.[entry.path] ? { steps: F.options.codeTours[entry.path].map((s) => stepOf(s, files)) } : null,
    round: { since: passed ? since : null, only_new, lost },
    anchors: (F.codePages[entry.path]?.comments ?? []).flatMap(({ id, now }) => (now ? [{ id, ...structuredClone(now) }] : [])),
    viewed: said.viewed.filter((v) => (v.at !== null && head.startsWith(v.at)) || !passed || !fresh.some((f) => f.path === v.path)),
  };
}

/** A step over the files shown: slate-core finds the hunks by its lines. */
function stepOf({ hunks = [], ...step }: FakeTourStep, files: CodeFile[]): TourStep {
  const covered = hunks.flatMap((name) => {
    const [path, at] = name.split("#");
    const file = files.find((f) => f.path === path);
    if (!file) return [];
    const all = file.hunks.length ? file.hunks.map((_, i) => i) : [null];
    return all.filter((hunk) => at === undefined || hunk === Number(at)).map((hunk) => ({ path, hunk }));
  });
  return { text: "", unsure: null, refs: [], ...step, hunks: covered };
}

/** Roughly slate-core's `check_report`: the ticket's last `type: review` Page. */
function reportOn(here: Record<string, string>, entry: CodeEntry): CheckReport | null {
  const folder = `${entry.path.replace(/(\/tickets)?\/[^/]+$/, "")}/reviews/`;
  const of = (path: string) => front(here[path], "type") === "review" && front(here[path], "ticket") === front(here[entry.path], "id");
  const path = Object.keys(here).filter((p) => p.startsWith(folder) && of(p)).sort().at(-1);
  if (!path) return null;
  const [hard, soft] = [front(here[path], "hard"), front(here[path], "soft")];
  return { path, findings: hard && soft ? { hard: +hard, soft: +soft } : null };
}

/** What each commit of the range shown changed. */
function commitDiffs(F: FakeState, entry: CodeEntry, whole: boolean): CodeDiff[] {
  const all = F.options.codeCommits?.[entry.path] ?? [];
  const since = F.codeRounds[entry.path]?.since;
  const diffs = all.map(({ sha, files = [] }, i) => ({ base: all[i - 1]?.sha ?? entry.range.base ?? "", head: sha, files: files.map(codeFile) }));
  return diffs.slice(whole ? 0 : diffs.findIndex((d) => d.head === since) + 1);
}

/** What slate-core's `code_review_commits` lists. It follows lines through git; here one is in the last commit that changes a line reading the same. */
function listed(F: FakeState, entry: CodeEntry, diffs: CodeDiff[], held: CodeHeld | null): CodeCommits {
  const home = (location: CodeLocation, text: string | null | undefined): CodeCommitPlace | null => {
    for (const { head: commit, files } of [...diffs].reverse()) {
      for (const hunk of files.find((f) => f.path === location.path)?.hunks ?? []) {
        const at = (location.old ? hunk.old : hunk.new).indexOf(text ?? "");
        if (at >= 0) return { commit, location: { ...location, line: (location.old ? hunk.old_start : hunk.new_start) + at + 1 } };
      }
    }
    return null;
  };
  const homes: CodeCommits["homes"] = {};
  for (const { id, location, quote } of page(F, entry.path).comments) {
    if (location) homes[id] = home(location, quote);
  }
  const whole = opened(F, entry, true).diff.files.find((f) => f.path === held?.location.path);
  const text = held && whole && linesOf(held.location.old ? whole.base : whole.head)[held.location.line! - 1];
  const commits = (F.options.codeCommits?.[entry.path] ?? []).flatMap(({ sha, subject, merge = false }, i) => {
    const diff = diffs.find((d) => d.head === sha);
    return diff ? [{ sha, parent: diff.base, merge, subject, time: 1798113600 + i * 60 }] : [];
  });
  return { commits, more: 0, homes, held: held && home(held.location, text) };
}

const FINDING = /^check: (hard|soft): /;

/** What the fake keeps, read as slate-core reads a Page: nits by their `NBD:`, findings by their `check:`. */
function page(F: FakeState, path: string): ReviewPage {
  const kept = structuredClone(F.codePages[path] ?? { path: null, comments: [], viewed: [] });
  const comments = kept.comments.map(({ now: _, ...c }) => {
    const nit = /^nbd:/i.test(c.text);
    const check = (FINDING.exec(c.text)?.[1] ?? null) as CodeComment["check"];
    const text = nit ? c.text.slice(4).trim() : c.text.replace(FINDING, "");
    const for_agent = !check && !c.resolved && (c.replies.at(-1)?.by ?? "you") === "you";
    return { ...c, text, check, nit, blocking: !c.resolved && !nit && !check, for_agent };
  });
  const tour = F.options.codeTours?.[path];
  return { ...kept, comments, ...(tour && { tour_mark: JSON.stringify(tour) }) };
}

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
  } else if (edit.kind === "viewed") {
    now.viewed = [...now.viewed.filter((v) => v.path !== edit.path), ...(edit.viewed ? [{ path: edit.path, at: edit.at.slice(0, 12) }] : [])];
  } else if (edit.kind === "resolve") found().resolved = edit.resolved;
  else if (edit.kind === "dismiss") {
    const comment = found();
    comment.resolved = true;
    comment.replies.push({ by: "you", text: "dismissed" });
  } else {
    const comment = found();
    if (edit.kind === "reply") comment.replies.push({ by: "you", text: edit.text.trim() });
    comment.text = comment.text.replace(FINDING, "");
  }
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
