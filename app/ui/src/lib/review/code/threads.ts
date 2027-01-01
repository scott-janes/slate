// Where each comment of a code review shows: under its line, in its file's
// header when the change shows no such line (any more), or above the files
// when it is on the whole change or on a file that isn't in it. So a
// comment always shows somewhere. Where the line of an earlier round is now
// is slate-core's (`CodeAnchor`), worked out when the review was opened; a
// comment made since is placed by its commit and what it quotes. Read by
// commit, where each shows is `commits.svelte.ts`'s.
import type { CodeAnchor, CodeComment, CodeDiff, CodeFile, CodeLocation } from "../../api";
import { lineAt, rowOfLine } from "./segments";

/** Where something shows: the file's place in the change, and the row it is under; null: its header, or above the files. */
export interface Place {
  file: number | null;
  row: number | null;
}

export interface Thread extends Place {
  comment: CodeComment;
  /** What it is on now; as it was made when that isn't shown. */
  location: CodeLocation | null;
  state: CodeAnchor["state"];
  /** The commit it shows in, read by commit: with no `file` while that isn't open. */
  commit: string | null;
  /** Its own while other comments come and go (`comment.id` changes with its line). */
  key: string;
}

/** What one is made on: the line as it read, and the commit it is counted in. */
export type Anchor = Pick<CodeComment, "location" | "quote" | "at">;

/** As slate-core quotes a line (`code_review/page.rs`), its indentation aside. */
// eslint-disable-next-line no-control-regex
const quoted = (text: string) => [...text.replace(/(?!\t)[\x00-\x1f\x7f-\x9f]/g, "")].slice(0, 300).join("").trim();

export function placeAt(diff: CodeDiff, location: CodeLocation | null): Place {
  const file = location ? diff.files.findIndex((f) => f.path === location.path || f.old_path === location.path) : -1;
  if (!location || file < 0) return { file: null, row: null };
  const { line, old } = location;
  return { file, row: line === null || diff.files[file].no_text ? null : rowOfLine(diff.files[file], line, old) };
}

export function placeOf(diff: CodeDiff, { location, quote, at }: Anchor): Place {
  const { file, row } = placeAt(diff, location);
  if (!location || file === null || row === null) return { file, row };
  // Counted in a commit this change doesn't show, it is the same line only if it reads the same.
  const here = at !== null && (location.old ? diff.base : diff.head).startsWith(at);
  const same = quote === null ? at === null : quoted(lineAt(diff.files[file], row)!.text) === quote.trim();
  return { file, row: here || same ? row : null };
}

/** What a comment says, in its id: the same once other lines of the Page moved it. */
export const hashOf = ({ id }: { id: string }) => id.slice(id.indexOf(":") + 1);

export const threadsOf = (diff: CodeDiff, comments: CodeComment[], anchors: CodeAnchor[]): Thread[] =>
  threadsBy(comments, anchors, (comment, anchor) => nowOf(diff, comment, anchor));

/** A thread for each comment, where `place` says, given what slate-core says of its line. */
export function threadsBy(comments: CodeComment[], anchors: CodeAnchor[], place: (comment: CodeComment, anchor?: CodeAnchor) => Omit<Thread, "comment" | "key">): Thread[] {
  const now = new Map(anchors.map((a) => [hashOf(a), a]));
  const seen: Record<string, number> = {};
  return comments.map((comment) => {
    const hash = hashOf(comment);
    seen[hash] = (seen[hash] ?? 0) + 1;
    return { comment, key: `${hash}#${seen[hash]}`, ...place(comment, now.get(hash)) };
  });
}

export function nowOf(diff: CodeDiff, comment: CodeComment, anchor?: CodeAnchor): Omit<Thread, "comment" | "key"> {
  const { location, state } = anchor ?? { location: comment.location, state: "here" };
  const at = placeAt(diff, location);
  if (anchor) return { location, state, commit: null, file: at.file, row: state === "here" ? at.row : null };
  const { row } = placeOf(diff, comment);
  return { location, commit: null, file: at.file, row, state: row === at.row ? "here" : "outdated" };
}

/** What a comment on `row` of `file` (null: the whole file) is on. */
export function anchorOf(diff: CodeDiff, file: CodeFile | null, row: number | null): Anchor & { at: string } {
  const line = file && row !== null ? lineAt(file, row) : null;
  const location = file && { path: file.path, line: line?.n ?? null, old: line?.old ?? false };
  return { location, quote: line?.text ?? null, at: line?.old ? diff.base : diff.head };
}

/** In words: `line 12`, `removed line 7`, a file's path. */
export function whereOf({ path, line, old }: CodeLocation): string {
  return line === null ? path : `${old ? "removed line" : "line"} ${line}`;
}
