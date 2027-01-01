// Where each comment of a code review shows: under its line, in its file's
// header when the change shows no such line (any more), or above the files
// when it is on the whole change or on a file that isn't in it. So a
// comment always shows somewhere.
import type { CodeComment, CodeDiff, CodeFile, CodeLocation } from "../../api";
import { lineAt, rowOfLine } from "./segments";

/** Where something shows: the file's place in the change, and the row it is under; null: its header, or above the files. */
export interface Place {
  file: number | null;
  row: number | null;
}

export interface Thread extends Place {
  comment: CodeComment;
  /** Its own while other comments come and go (`comment.id` changes with its line). */
  key: string;
}

/** What one is made on: the line as it read, and the commit it is counted in. */
export type Anchor = Pick<CodeComment, "location" | "quote" | "at">;

/** As slate-core quotes a line (`code_review/page.rs`), its indentation aside. */
// eslint-disable-next-line no-control-regex
const quoted = (text: string) => [...text.replace(/(?!\t)[\x00-\x1f\x7f-\x9f]/g, "")].slice(0, 300).join("").trim();

export function placeOf(diff: CodeDiff, { location, quote, at }: Anchor): Place {
  const file = location ? diff.files.findIndex((f) => f.path === location.path || f.old_path === location.path) : -1;
  if (!location || file < 0) return { file: null, row: null };
  const { line, old } = location;
  const row = line === null || diff.files[file].no_text ? null : rowOfLine(diff.files[file], line, old);
  if (row === null) return { file, row };
  // Counted in a commit this change doesn't show, it is the same line only if it reads the same.
  const here = at !== null && (old ? diff.base : diff.head).startsWith(at);
  const same = quote === null ? at === null : quoted(lineAt(diff.files[file], row)!.text) === quote.trim();
  return { file, row: here || same ? row : null };
}

export function threadsOf(diff: CodeDiff, comments: CodeComment[]): Thread[] {
  const seen: Record<string, number> = {};
  return comments.map((comment) => {
    const hash = comment.id.slice(comment.id.indexOf(":") + 1);
    seen[hash] = (seen[hash] ?? 0) + 1;
    return { comment, key: `${hash}#${seen[hash]}`, ...placeOf(diff, comment) };
  });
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
