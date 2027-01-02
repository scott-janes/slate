// What of a file a code review shows: the lines around each change, the
// rest in gaps; its height is known from the hunks alone.
import { describe, expect, it } from "vitest";
import type { CodeFile } from "../../api";
import { countLines, diffLines } from "../../diff";
import { inlineRows, sideBySide } from "../rows";
import { aroundHunk, hunkAt, hunkNear, lineAt, pairOf, rowOfLine, segmentsOf, startsOf, stepRow, widestOf } from "./segments";

const lines = (n: number) => Array.from({ length: n }, (_, i) => `line ${i + 1}`);
const text = (l: string[]) => l.map((x) => `${x}\n`).join("");

function file(base: string[], head: string[]): CodeFile {
  const hunks = diffLines(text(base), text(head));
  return { path: "a.ts", old_path: null, status: "modified", ...countLines(hunks), base: text(base), head: text(head), hunks, no_text: null };
}

/** 40 lines; line 10 rewritten as two, line 30 removed. */
const before = lines(40);
const after = [...before.slice(0, 9), "ten", "ten and a half", ...before.slice(10, 29), ...before.slice(30)];
const changed = file(before, after);
const shown = (f: CodeFile, { gaps = [] as [number, number][], whole = false, marks = [] as number[] } = {}) =>
  segmentsOf(f, { gaps, whole }, marks).map((s) => [s.kind, s.from, s.to]);

describe("a code review's file", () => {
  it("shows each hunk with three lines around it, and gaps between", () => {
    expect(shown(changed)).toEqual([
      ["gap", 0, 6],
      ["rows", 6, 15],
      ["gap", 15, 28],
      ["rows", 28, 35],
      ["gap", 35, 42],
    ]);
    const rows = inlineRows(changed.base, changed.head, changed.hunks);
    expect(rows).toHaveLength(42);
    expect(rows.slice(6, 15).map((r) => r.text)).toEqual(["line 7", "line 8", "line 9", "line 10", "ten", "ten and a half", "line 11", "line 12", "line 13"]);
    expect(rows[12]).toMatchObject({ kind: "same", old: 11, n: 12 });
  });

  it("a hunk starts at its first row", () => {
    const rows = inlineRows(changed.base, changed.head, changed.hunks);
    expect(startsOf(changed)).toEqual([9, 31]);
    expect(rows[31]).toMatchObject({ hunk: 1, kind: "del", text: "line 30" });
  });

  it("an opened gap joins the lines around it; the whole file has none", () => {
    expect(shown(changed, { gaps: [[15, 28]] })).toEqual([
      ["gap", 0, 6],
      ["rows", 6, 35],
      ["gap", 35, 42],
    ]);
    expect(shown(changed, { whole: true })).toEqual([["rows", 0, 42]]);
  });

  it("a few hidden lines are shown, not folded; a new file is all rows", () => {
    const near = file(lines(12), ["new", ...lines(12).slice(0, 9), "ten", ...lines(12).slice(10)]);
    expect(shown(near)).toEqual([["rows", 0, 14]]);
    expect(shown(file([], lines(5)))).toEqual([["rows", 0, 5]]);
  });

  it("a long run of rows is drawn in pieces", () => {
    expect(shown(file([], lines(450)))).toEqual([
      ["rows", 0, 200],
      ["rows", 200, 400],
      ["rows", 400, 450],
    ]);
  });

  it("a row with something under it ends a piece, and shows with the lines around it", () => {
    // Under the added row 10, and under row 21, in the gap.
    expect(shown(changed, { marks: [10, 21] })).toEqual([
      ["gap", 0, 6],
      ["rows", 6, 11],
      ["rows", 11, 22],
      ["rows", 22, 35],
      ["gap", 35, 42],
    ]);
    expect(shown(changed, { marks: [1, 41] })).toEqual([
      ["rows", 0, 2],
      ["rows", 2, 15],
      ["gap", 15, 28],
      ["rows", 28, 42],
    ]);
    // A gap once opened stays open around it.
    const long = file(lines(60), [...lines(59), "end"]);
    expect(shown(long, { marks: [20] })).toEqual([
      ["gap", 0, 17],
      ["rows", 17, 21],
      ["rows", 21, 24],
      ["gap", 24, 56],
      ["rows", 56, 61],
    ]);
    expect(shown(long, { marks: [20], gaps: [[0, 56]] })).toEqual([
      ["rows", 0, 21],
      ["rows", 21, 61],
    ]);
    expect(shown(long, { marks: [20], gaps: [[24, 56]] })).toEqual([
      ["gap", 0, 17],
      ["rows", 17, 21],
      ["rows", 21, 61],
    ]);
  });

  it("every row is a line, and every line of it a row", () => {
    const rows = inlineRows(changed.base, changed.head, changed.hunks);
    rows.forEach((r, i) => {
      const line = { n: r.n, old: r.kind === "del", text: r.text };
      expect(lineAt(changed, i)).toEqual(line);
      expect(rowOfLine(changed, line.n, line.old)).toBe(i);
    });
    expect(lineAt(changed, 42)).toBeNull();
    // Not a removed line, past the end, no line.
    expect([rowOfLine(changed, 11, true), rowOfLine(changed, 41, false), rowOfLine(changed, 0, false)]).toEqual([null, null, null]);
  });

  it("the lines are stepped over the gaps, and each belongs to the hunk it is in or after", () => {
    const parts = segmentsOf(changed, { whole: false, gaps: [] });
    expect([stepRow(parts, 13, 1), stepRow(parts, 14, 1), stepRow(parts, 34, 1), stepRow(parts, null, 1)]).toEqual([14, 28, null, 6]);
    expect([stepRow(parts, 29, -1), stepRow(parts, 28, -1), stepRow(parts, 6, -1), stepRow(parts, null, -1)]).toEqual([28, 14, null, 34]);
    expect([6, 9, 14, 30, 31, 34].map((r) => hunkAt(changed, r))).toEqual([0, 0, 0, 0, 1, 1]);
  });

  it("side by side shows the same lines, in the rows a hunk's two sides share", () => {
    const pairs = sideBySide(changed.base, changed.head, changed.hunks);
    expect(pairs).toHaveLength(41);
    inlineRows(changed.base, changed.head, changed.hunks).forEach((r, i) => {
      const pair = pairs[pairOf(changed, i)];
      expect(r.kind === "del" ? pair.left : pair.right).toMatchObject({ n: r.n, text: r.text });
    });
    expect(pairOf(changed, 42)).toBe(41);

    const split = (marks: number[]) => segmentsOf(changed, { whole: false, gaps: [] }, marks, true).map((s) => [s.kind, s.from, s.to]);
    // A gap is counted in inline rows, so that it is the same one in both.
    expect(split([])).toEqual([
      ["gap", 0, 6],
      ["rows", 6, 14],
      ["gap", 15, 28],
      ["rows", 27, 34],
      ["gap", 35, 42],
    ]);
    // Under the removed line and under the one it became: one row.
    expect(split([9, 10]).slice(1, 3)).toEqual([
      ["rows", 6, 10],
      ["rows", 10, 14],
    ]);
  });

  it("one hunk alone shows three lines around it, up to the next one; more shows that whole", () => {
    expect(aroundHunk(changed, 0, 0)).toEqual([6, 15]);
    expect(aroundHunk(changed, 1, 0)).toEqual([28, 35]);
    // Row 11 would be in the other hunk.
    expect(aroundHunk(changed, 1, 17)).toEqual([9, 42]);
    expect(aroundHunk(changed, 0, 100)).toEqual([0, 42]);

    const close = file(["a", "b", "c", "d"], ["A", "b", "c", "D"]);
    expect(aroundHunk(close, 0, 0)).toEqual([0, 4]);
    expect(aroundHunk(close, 1, 0)).toEqual([2, 6]);
  });

  it("a line is near the hunk it is in, else the closest", () => {
    expect([0, 9, 11, 21, 22, 31, 41].map((row) => hunkNear(changed, row))).toEqual([0, 0, 0, 0, 1, 1, 1]);
  });

  it("the longest line counts only where it shows; tabs and wide characters are wider", () => {
    const wide = file(lines(20), ["a much longer first line", ...lines(20).slice(1, 19), "\tend 漢字"]);
    const far = file(lines(20), [...lines(20).slice(0, 19), "x"]);
    expect(widestOf(wide, segmentsOf(wide, { whole: false, gaps: [] }))).toBe(24);
    expect(widestOf(far, segmentsOf(far, { whole: false, gaps: [] }))).toBe(7);
    const only = file([], ["\tend 漢字"]);
    expect(widestOf(only, segmentsOf(only, { whole: false, gaps: [] }))).toBe(12);
  });
});
