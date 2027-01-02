// The rounds of the code review that is open: after Request changes and the
// agent's new commits it shows what is new since the last review, with the
// whole change one press away (`gw`). Going from one to the other keeps the
// file and line in hand (or the nearest change), the folds and what is being
// typed. Approve and Request changes are about the whole change in both.
import type { CodeFile } from "../../api";
import type { CodeStore } from "./codeStore.svelte";
import { type CodeLine, headLines, lineAt, rowOfLine, segmentsOf, startsOf } from "./segments";

/** A place that the same change in another range has too: a file, and a line of it as it is now. */
export interface Held {
  path: string;
  line: number | null;
}

export function heldAt(file: CodeFile | undefined, row: number | null): Held | null {
  if (!file) return null;
  const line = row === null ? null : lineAt(file, row);
  // A removed line: the one after it.
  const after = line?.old ? file.hunks.filter((h) => h.old_start < line.n).at(-1)!.new_start + 1 : null;
  const n = after === null ? (line?.n ?? null) : Math.min(after, headLines(file).length);
  return { path: file.path, line: n };
}

/** The row of a held line, or of the change nearest to it when that line isn't shown. */
export function rowNear(file: CodeFile, line: number): number | null {
  const row = rowOfLine(file, line, false) ?? 0;
  const shown = segmentsOf(file, { whole: false, gaps: [] }).some((s) => s.kind === "rows" && s.from <= row && row < s.to);
  if (shown) return row;
  const starts = startsOf(file);
  return starts.length ? starts.reduce((near, s) => (Math.abs(s - row) < Math.abs(near - row) ? s : near)) : null;
}

/** The row of a line of another change to the file: one that reads the same, the nearest to its number; else what is near that. */
export function rowLike(file: CodeFile, { n, old, text }: CodeLine): number | null {
  const same = old
    ? file.hunks.flatMap((h) => h.old.flatMap((l, i) => (l === text ? [h.old_start + i + 1] : [])))
    : headLines(file).flatMap((l, i) => (l === text ? [i + 1] : []));
  if (!same.length) return rowNear(file, n);
  return rowOfLine(file, same.reduce((near, m) => (Math.abs(m - n) < Math.abs(near - n) ? m : near)), old);
}

export class Round {
  constructor(private code: CodeStore) {}

  /** There is a last review, and commits since: both ranges can be shown. */
  get passed(): boolean {
    return !!this.code.review?.round.since;
  }

  /** What is shown is only what is new since the last review. */
  get onlyNew(): boolean {
    return !!this.code.review?.round.only_new;
  }

  /** The commit last reviewed, when the repo hasn't got it (any more). */
  get lost(): string | null {
    return this.code.review?.round.lost ?? null;
  }

  /** `gw`: the other range. `file`: the one on screen, when that isn't the one in hand. */
  toggle(file = this.code.file): void {
    if (!this.passed) return;
    const row = file === this.code.file ? this.code.row : null;
    void this.code.showRange(this.onlyNew, heldAt(this.code.files[file], row));
  }
}
