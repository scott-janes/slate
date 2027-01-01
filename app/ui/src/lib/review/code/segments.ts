// What of a file the Code view shows: its changed hunks with a few
// unchanged lines around each, the rest in gaps opened one at a time.
// Counted from the hunks alone, as ranges of the file's inline rows
// (`../rows.ts`), so a file's height is known before its rows are made
// and only the parts near the screen make theirs.
import type { CodeFile } from "../../api";
import { linesOf } from "../../diff";

/** Unchanged lines shown before and after a hunk. */
const CONTEXT = 3;
/** A gap hides at least this many lines; fewer are shown. */
const SMALLEST_GAP = 4;
/** The most rows drawn in one piece. */
const PIECE = 200;

/** Heights (px), as `CodeRows.svelte` draws them. */
export const ROW = 20;
export const GAP = 26;

/** A part of the file's inline rows, `from` up to `to`: shown, or a gap. */
export interface Segment {
  kind: "rows" | "gap";
  from: number;
  to: number;
}

/** The segments of `file`: gaps starting at a row in `open` are shown, all of them with `whole`. */
export function segmentsOf(file: CodeFile, open: ReadonlySet<number>, whole: boolean): Segment[] {
  const out: Segment[] = [];
  const add = (kind: Segment["kind"], from: number, to: number) => {
    if (to <= from) return;
    const last = out[out.length - 1];
    if (kind === "rows" && last?.kind === "rows") last.to = to;
    else out.push({ kind, from, to });
  };
  const unchanged = (from: number, length: number, first: boolean, last: boolean) => {
    const start = from + (first ? 0 : CONTEXT);
    const end = from + length - (last ? 0 : CONTEXT);
    if (whole || open.has(start) || end - start < SMALLEST_GAP) return add("rows", from, from + length);
    add("rows", from, start);
    add("gap", start, end);
    add("rows", end, from + length);
  };

  let row = 0;
  let line = 0;
  file.hunks.forEach((h, i) => {
    unchanged(row, h.new_start - line, i === 0, false);
    row += h.new_start - line;
    add("rows", row, row + h.old.length + h.new.length);
    row += h.old.length + h.new.length;
    line = h.new_start + h.new.length;
  });
  unchanged(row, linesOf(file.head).length - line, !file.hunks.length, true);

  return out.flatMap((s) => {
    if (s.kind === "gap") return s;
    const pieces: Segment[] = [];
    for (let from = s.from; from < s.to; from += PIECE) pieces.push({ kind: "rows", from, to: Math.min(from + PIECE, s.to) });
    return pieces;
  });
}

export const heightOf = (s: Segment) => (s.kind === "gap" ? GAP : (s.to - s.from) * ROW);

/** The row a hunk starts at. */
export function rowOf(file: CodeFile, hunk: number): number {
  const removed = file.hunks.slice(0, hunk).reduce((n, h) => n + h.old.length, 0);
  return file.hunks[hunk].new_start + removed;
}
