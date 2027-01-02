// What of a file the Code view shows: its changed hunks with a few
// unchanged lines around each, the rest in gaps opened one at a time; a
// line with comments shows wherever it is. Counted from the hunks alone, as
// ranges of the file's inline rows (`../rows.ts`), so a file's height is
// known before its rows are made and only the parts near the screen make
// theirs. Side by side a hunk's removed and added lines share rows ("pairs"):
// the same parts, counted in those. Also which row a line is, and the other
// way round.
import type { CodeFile } from "../../api";
import { linesOf } from "../../diff";

/** Unchanged lines shown before and after a hunk (and a commented line). */
const CONTEXT = 3;
/** A gap hides at least this many lines; fewer are shown. */
const SMALLEST_GAP = 4;
/** The most rows drawn in one piece. */
const PIECE = 200;

/** Heights (px), as `CodeRows.svelte` draws them. */
export const ROW = 20;
export const GAP = 26;

/** A part of the file's rows, `from` up to `to`: shown, or a gap (always counted in inline rows). */
export interface Segment {
  kind: "rows" | "gap";
  from: number;
  to: number;
}

/** What of a file is shown beside its hunks: all of it, or the gaps opened (`from` up to `to`). */
export interface Opened {
  whole: boolean;
  gaps: readonly (readonly [number, number])[];
}

const heads = new WeakMap<CodeFile, string[]>();
/** The lines of a file as it is now. */
export function headLines(file: CodeFile): string[] {
  let lines = heads.get(file);
  if (!lines) heads.set(file, (lines = linesOf(file.head)));
  return lines;
}

/** The rows `from` up to `to` in parts to draw one by one: none too long, each of `ends` (in order) ending one. */
export function partsOf(from: number, to: number, ends: readonly number[] = []): Segment[] {
  const parts: Segment[] = [];
  while (from < to) {
    const end = ends.find((m) => m >= from) ?? to;
    const next = Math.min(from + PIECE, end + 1, to);
    parts.push({ kind: "rows", from, to: next });
    from = next;
  }
  return parts;
}

/** The row side by side that the inline row `row` is in. */
export function pairOf(file: CodeFile, row: number): number {
  let removed = 0;
  let shared = 0;
  for (const h of file.hunks) {
    const into = row - (h.new_start + removed);
    if (into < 0) break;
    if (into < h.old.length) return row - shared;
    if (into < h.old.length + h.new.length) return row - shared - h.old.length;
    removed += h.old.length;
    shared += Math.min(h.old.length, h.new.length);
  }
  return row - shared;
}

/**
 * The segments of `file`, inline or side by side (`split`). A rows segment ends after each row in `marks` (inline rows with
 * something under them), which are always shown.
 */
export function segmentsOf(file: CodeFile, opened: Opened, marks: readonly number[] = [], split = false): Segment[] {
  const out: Segment[] = [];
  const add = (kind: Segment["kind"], from: number, to: number) => {
    if (to <= from) return;
    const last = out[out.length - 1];
    if (kind === "rows" && last?.kind === "rows") last.to = to;
    else out.push({ kind, from, to });
  };
  const hidden = (from: number, to: number) => {
    const shown = opened.whole || to - from < SMALLEST_GAP || opened.gaps.some(([a, b]) => a <= from && to <= b);
    add(shown ? "rows" : "gap", from, to);
  };
  const unchanged = (from: number, length: number, first: boolean, last: boolean) => {
    const start = from + (first ? 0 : CONTEXT);
    const end = from + length - (last ? 0 : CONTEXT);
    if (end <= start) return add("rows", from, from + length);
    add("rows", from, start);
    let at = start;
    for (const mark of marks) {
      if (mark < start || mark >= end) continue;
      hidden(at, Math.max(at, mark - CONTEXT));
      at = Math.min(end, mark + CONTEXT + 1);
      add("rows", Math.max(start, mark - CONTEXT), at);
    }
    hidden(at, end);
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
  unchanged(row, headLines(file).length - line, !file.hunks.length, true);

  const drawn = (row: number) => (split ? pairOf(file, row) : row);
  const ends = marks.map(drawn).sort((a, b) => a - b);
  return out.flatMap((s) => (s.kind === "gap" ? s : partsOf(drawn(s.from), drawn(s.to), ends)));
}

export const heightOf = (s: Segment) => (s.kind === "gap" ? GAP : (s.to - s.from) * ROW);

/** How many columns a line takes, about: a tab to the next fourth, a wide character (CJK, emoji) two. */
function columns(text: string): number {
  let n = 0;
  for (const c of text) n += c === "\t" ? 4 - (n % 4) : c >= "\u1100" ? 2 : 1;
  return n;
}

/** The columns of the longest line shown. */
export function widestOf(file: CodeFile, segments: Segment[]): number {
  const gaps = segments.filter((s) => s.kind === "gap");
  let row = 0;
  let widest = 0;
  const see = (lines: string[]) => {
    for (const text of lines) {
      if (!gaps.some((g) => g.from <= row && row < g.to)) widest = Math.max(widest, columns(text));
      row++;
    }
  };
  const head = headLines(file);
  let line = 0;
  for (const h of file.hunks) {
    see(head.slice(line, h.new_start));
    see(h.old);
    see(h.new);
    line = h.new_start + h.new.length;
  }
  see(head.slice(line));
  return widest;
}

/** The shown row after (or before) `row`, over the gaps; null at the end. No row: the first (or last). */
export function stepRow(segments: Segment[], row: number | null, by: 1 | -1): number | null {
  const shown = segments.filter((s) => s.kind === "rows");
  if (by === 1) {
    const s = shown.find((s) => row === null || s.to > row + 1);
    return s ? Math.max(s.from, row === null ? 0 : row + 1) : null;
  }
  const s = shown.filter((s) => row === null || s.from < row).at(-1);
  return s ? Math.min(s.to, row ?? s.to) - 1 : null;
}

/** `row` when that line was changed, else where the hunk before it starts (the first, when none is); null: nothing is changed. */
export function changedRow(file: CodeFile, row: number | null): number | null {
  const starts = startsOf(file);
  if (!starts.length) return null;
  const at = row === null ? 0 : hunkAt(file, row);
  const { old, new: now } = file.hunks[at];
  return row !== null && row >= starts[at] && row < starts[at] + old.length + now.length ? row : starts[at];
}

/** The row each hunk starts at. */
export function startsOf(file: CodeFile): number[] {
  let removed = 0;
  return file.hunks.map((h) => {
    removed += h.old.length;
    return h.new_start + removed - h.old.length;
  });
}

/** How many rows a file has, inline. */
export const rowsOf = (file: CodeFile) => file.hunks.reduce((n, h) => n + h.old.length, headLines(file).length);

/** The rows of each hunk, `from` up to `to`. */
const spansOf = (file: CodeFile) => startsOf(file).map((from, i) => [from, from + file.hunks[i].old.length + file.hunks[i].new.length] as const);

/** The hunk a row is in, else the nearest one (the first of two as near); `among`: only those. */
export function hunkNear(file: CodeFile, row: number, among = file.hunks.map((_, i) => i)): number {
  const spans = spansOf(file);
  const away = among.map((i) => Math.max(spans[i][0] - row, row - spans[i][1] + 1, 0));
  return among[away.indexOf(Math.min(...away))] ?? 0;
}

/** The rows that show when only the hunk `at` does: a few unchanged ones on each side, or with `more` that many more, where other hunks are whole. */
export function aroundHunk(file: CodeFile, at: number, more: number): [number, number] {
  const spans = spansOf(file);
  const before = more ? 0 : (spans[at - 1]?.[1] ?? 0);
  const after = more ? Infinity : (spans[at + 1]?.[0] ?? Infinity);
  let from = Math.max(spans[at][0] - CONTEXT - more, before);
  let to = Math.min(spans[at][1] + CONTEXT + more, after, rowsOf(file));
  for (const [a, b] of spans) {
    if (a < from && from < b) from = a;
    if (a < to && to < b) to = b;
  }
  return [from, to];
}

/** The hunk a row is in, else the last one before it (the first, when none is). */
export function hunkAt(file: CodeFile, row: number): number {
  return Math.max(0, startsOf(file).filter((s) => s <= row).length - 1);
}

/** A line of a change: its 1-based number, in the file as it is now or (`old`: a removed line) as it was. */
export interface CodeLine {
  n: number;
  old: boolean;
  text: string;
}

/** The line on a row; null past the end. */
export function lineAt(file: CodeFile, row: number): CodeLine | null {
  let removed = 0;
  for (const h of file.hunks) {
    const into = row - (h.new_start + removed);
    if (into < 0) break;
    if (into < h.old.length) return { n: h.old_start + into + 1, old: true, text: h.old[into] };
    removed += h.old.length;
  }
  const text = headLines(file)[row - removed];
  return text === undefined ? null : { n: row - removed + 1, old: false, text };
}

/** The row of line `n` (`old`: a removed one); null when the change shows no such line. */
export function rowOfLine(file: CodeFile, n: number, old: boolean): number | null {
  let removed = 0;
  for (const h of file.hunks) {
    if (old) {
      const into = n - 1 - h.old_start;
      if (into >= 0 && into < h.old.length) return h.new_start + removed + into;
    } else if (n - 1 < h.new_start) break;
    removed += h.old.length;
  }
  return !old && n >= 1 && n <= headLines(file).length ? n - 1 + removed : null;
}
