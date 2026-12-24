// Line and word diffs in the UI: the editor's gitsigns marks (the open
// Page against its last commit, as you type) and REVIEW's word highlights.
// The hunks REVIEW walks, accepts and reverts come from slate-core
// (`core/src/diff.rs`), which this mirrors: Myers over lines, deletions
// before insertions within a run, no context.

import type { Hunk } from "./api";

export type { Hunk };

type Op = { kind: "same" | "del" | "ins"; i: number; j: number };

/** Myers' shortest edit script from `a` to `b`. */
function script<T>(a: readonly T[], b: readonly T[]): Op[] {
  const n = a.length;
  const m = b.length;
  const max = n + m;
  const offset = max + 1;
  let v: Int32Array<ArrayBufferLike> = new Int32Array(2 * max + 3);
  const trace: Int32Array[] = [];
  outer: for (let d = 0; d <= max; d++) {
    trace.push(v.slice());
    for (let k = -d; k <= d; k += 2) {
      const at = k + offset;
      let x = k === -d || (k !== d && v[at - 1] < v[at + 1]) ? v[at + 1] : v[at - 1] + 1;
      let y = x - k;
      while (x < n && y < m && a[x] === b[y]) {
        x++;
        y++;
      }
      v[at] = x;
      if (x >= n && y >= m) {
        trace.push(v.slice());
        break outer;
      }
    }
  }
  const ops: Op[] = [];
  let x = n;
  let y = m;
  for (let d = trace.length - 2; d >= 1; d--) {
    v = trace[d];
    const k = x - y;
    const at = k + offset;
    const prevK = k === -d || (k !== d && v[at - 1] < v[at + 1]) ? k + 1 : k - 1;
    const prevX = v[prevK + offset];
    const prevY = prevX - prevK;
    while (x > prevX && y > prevY) ops.push({ kind: "same", i: --x, j: --y });
    if (x === prevX) ops.push({ kind: "ins", i: x, j: --y });
    else ops.push({ kind: "del", i: --x, j: y });
  }
  while (x > 0 && y > 0) ops.push({ kind: "same", i: --x, j: --y });
  return ops.reverse();
}

/** The lines of a text (no line endings; a final newline adds no line). */
export const linesOf = (text: string): string[] => {
  if (!text) return [];
  const lines = text.split("\n");
  if (lines[lines.length - 1] === "") lines.pop();
  return lines;
};

/** The hunks turning `old` into `new`, in order. */
export function diffLines(old: string, next: string): Hunk[] {
  const a = linesOf(old);
  const b = linesOf(next);
  const hunks: Hunk[] = [];
  let open: Hunk | null = null;
  for (const op of script(a, b)) {
    if (op.kind === "same") {
      if (open) hunks.push(open);
      open = null;
      continue;
    }
    open ??= { old_start: op.i, old: [], new_start: op.j, new: [] };
    if (op.kind === "del") open.old.push(a[op.i]);
    else open.new.push(b[op.j]);
  }
  if (open) hunks.push(open);
  return hunks;
}

/** Lines added and removed. */
export const countLines = (hunks: Hunk[]) =>
  hunks.reduce((c, h) => ({ added: c.added + h.new.length, removed: c.removed + h.old.length }), { added: 0, removed: 0 });

function splice(text: string, start: number, len: number, put: string[]): string {
  const lines = linesOf(text);
  lines.splice(start, len, ...put);
  return lines.length ? `${lines.join("\n")}\n` : "";
}

/** `next` with `hunk` put back as it was. */
export const revertHunk = (next: string, hunk: Hunk) => splice(next, hunk.new_start, hunk.new.length, hunk.old);

/** `old` with `hunk` taken as it is now. */
export const applyHunk = (old: string, hunk: Hunk) => splice(old, hunk.old_start, hunk.old.length, hunk.new);

/** A gitsigns mark on a line of the new text (1-based). */
export interface Sign {
  line: number;
  kind: "added" | "changed" | "removed";
}

/**
 * The gutter marks for `next` against `base`: added and changed lines get
 * a bar each; removed lines one mark on the line above where they were
 * (the first line when they were at the top).
 */
export function signs(base: string, next: string): Sign[] {
  const out: Sign[] = [];
  for (const h of diffLines(base, next)) {
    if (!h.new.length) {
      out.push({ line: Math.max(1, h.new_start), kind: "removed" });
      continue;
    }
    const kind = h.old.length ? "changed" : "added";
    for (let i = 0; i < h.new.length; i++) out.push({ line: h.new_start + i + 1, kind });
  }
  return out;
}

/** A piece of a line in a word diff; `changed` pieces are highlighted. */
export interface Piece {
  text: string;
  changed: boolean;
}

const tokens = (line: string) => line.match(/\s+|[\p{L}\p{N}_-]+|[^\s\p{L}\p{N}_-]/gu) ?? [];

/** Word highlights between an old line and the new line it became. */
export function wordDiff(old: string, next: string): { old: Piece[]; next: Piece[] } {
  const a = tokens(old);
  const b = tokens(next);
  const ops = script(a, b);
  const left: Piece[] = [];
  const right: Piece[] = [];
  const push = (pieces: Piece[], text: string, changed: boolean) => {
    const last = pieces[pieces.length - 1];
    if (last && last.changed === changed) last.text += text;
    else pieces.push({ text, changed });
  };
  for (const op of ops) {
    if (op.kind === "same") {
      push(left, a[op.i], false);
      push(right, b[op.j], false);
    } else if (op.kind === "del") push(left, a[op.i], true);
    else push(right, b[op.j], true);
  }
  return { old: left, next: right };
}
