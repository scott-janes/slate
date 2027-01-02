// A diff as REVIEW draws it: the whole Page, its hunks marked, side by side
// (old left, new right, a changed line's words highlighted on both sides)
// or inline (removed lines above added ones).
import type { Hunk } from "../api";
import { type Piece, linesOf, wordDiff } from "../diff";

/** One side of a row: its 1-based line number and text, with word highlights in a changed pair. */
export interface Side {
  n: number;
  text: string;
  pieces?: Piece[];
}

/** A side-by-side row: an unchanged line on both sides, or a hunk's line (a side may be empty). */
export interface Row {
  hunk: number | null;
  left: Side | null;
  right: Side | null;
}

/** An inline row: unchanged (new number, and `old`), removed (old number) or added (new number). */
export interface InlineRow {
  hunk: number | null;
  kind: "same" | "del" | "add";
  n: number;
  old?: number;
  text: string;
  pieces?: Piece[];
}

/** Walks the Page: unchanged runs and hunks, in order. */
function walk(
  base: string,
  current: string,
  hunks: Hunk[],
  same: (i: number, j: number, a: string[], b: string[]) => void,
  change: (h: Hunk, index: number) => void,
) {
  const a = linesOf(base);
  const b = linesOf(current);
  let i = 0;
  let j = 0;
  hunks.forEach((h, index) => {
    while (i < h.old_start && j < h.new_start) same(i++, j++, a, b);
    change(h, index);
    i = h.old_start + h.old.length;
    j = h.new_start + h.new.length;
  });
  while (i < a.length && j < b.length) same(i++, j++, a, b);
}

export function sideBySide(base: string, current: string, hunks: Hunk[]): Row[] {
  const rows: Row[] = [];
  walk(
    base,
    current,
    hunks,
    (i, j, a, b) => rows.push({ hunk: null, left: { n: i + 1, text: a[i] }, right: { n: j + 1, text: b[j] } }),
    (h, index) => {
      for (let k = 0; k < Math.max(h.old.length, h.new.length); k++) {
        const old = h.old[k];
        const next = h.new[k];
        const words = old !== undefined && next !== undefined ? wordDiff(old, next) : null;
        rows.push({
          hunk: index,
          left: old === undefined ? null : { n: h.old_start + k + 1, text: old, pieces: words?.old },
          right: next === undefined ? null : { n: h.new_start + k + 1, text: next, pieces: words?.next },
        });
      }
    },
  );
  return rows;
}

export function inlineRows(base: string, current: string, hunks: Hunk[]): InlineRow[] {
  const rows: InlineRow[] = [];
  walk(
    base,
    current,
    hunks,
    (i, j, _a, b) => rows.push({ hunk: null, kind: "same", n: j + 1, old: i + 1, text: b[j] }),
    (h, index) => {
      h.old.forEach((text, k) => {
        const words = h.new[k] !== undefined ? wordDiff(text, h.new[k]).old : undefined;
        rows.push({ hunk: index, kind: "del", n: h.old_start + k + 1, text, pieces: words });
      });
      h.new.forEach((text, k) => {
        const words = h.old[k] !== undefined ? wordDiff(h.old[k], text).next : undefined;
        rows.push({ hunk: index, kind: "add", n: h.new_start + k + 1, text, pieces: words });
      });
    },
  );
  return rows;
}
