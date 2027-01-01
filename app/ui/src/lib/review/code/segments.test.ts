// What of a file a code review shows: the lines around each change, the
// rest in gaps; its height is known from the hunks alone.
import { describe, expect, it } from "vitest";
import type { CodeFile } from "../../api";
import { countLines, diffLines } from "../../diff";
import { inlineRows } from "../rows";
import { rowOf, segmentsOf } from "./segments";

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
const none = new Set<number>();
const shown = (f: CodeFile, open: Set<number> = none, whole = false) => segmentsOf(f, open, whole).map((s) => [s.kind, s.from, s.to]);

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
    expect([rowOf(changed, 0), rowOf(changed, 1)]).toEqual([9, 31]);
    expect(rows[31]).toMatchObject({ hunk: 1, kind: "del", text: "line 30" });
  });

  it("an opened gap joins the lines around it; the whole file has none", () => {
    expect(shown(changed, new Set([15]))).toEqual([
      ["gap", 0, 6],
      ["rows", 6, 35],
      ["gap", 35, 42],
    ]);
    expect(shown(changed, none, true)).toEqual([["rows", 0, 42]]);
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
});
