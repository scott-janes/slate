// The code reviews of this window's Space, shared by REVIEW (the Code view
// and the sidebar's Code rows): the Pages waiting for one, the one open and
// what changed in it, the file and hunk in hand, and which files are
// folded. slate-core decides what waits and reads git (`code_review.rs`).
import { api, type CodeEntry, type CodeFile, type CodeReview, type ReviewRange } from "../../api";
import { latest } from "../../latest";
import { message } from "../../pageSession.svelte";
import type { Position } from "../reviewStore.svelte";

/** A file with more changed lines than this starts folded. */
const LARGE = 600;

export interface CodeDeps {
  space(): string | null;
  report(error: string): void;
  notice(text: string): void;
}

const sameRange = (a: ReviewRange, b: ReviewRange) => a.base === b.base && a.head === b.head;

/** A file too long to show before it is asked for. */
export const isLarge = (file: CodeFile) => file.added + file.removed > LARGE;

export class CodeStore {
  /** The Pages waiting for a code review, in path order. */
  entries = $state<CodeEntry[]>([]);
  loaded = $state(false);
  /** The Page whose code review is open. */
  selected = $state<string | null>(null);
  /** What it is, once read. */
  review = $state.raw<CodeReview | null>(null);
  /** It couldn't be opened (the error was a toast). */
  failed = $state(false);
  /** The file in hand, and its hunk (0-based). */
  file = $state(0);
  hunk = $state(0);
  /** The last move: to a hunk or to a file's top. A new one each time, so the view scrolls there again. */
  move = $state.raw<{ to: "hunk" | "file" } | null>(null);
  /** Files folded or unfolded by hand, by path. */
  private folds = $state<Record<string, boolean>>({});

  private lists = latest();
  private opens = latest();

  constructor(private deps: CodeDeps) {}

  get files(): CodeFile[] {
    return this.review?.diff.files ?? [];
  }

  /** For the status bar: the file in the change, the hunk in the file. */
  get position(): Position {
    const hunks = this.files[this.file]?.hunks.length;
    return {
      file: this.files.length ? [this.file + 1, this.files.length] : null,
      hunk: hunks ? [this.hunk + 1, hunks] : null,
    };
  }

  /** Reads what waits again; the open one follows (closed when it no longer waits, read again when its commits changed). */
  async load(): Promise<void> {
    const space = this.deps.space();
    const newest = this.lists.start();
    if (!space) return;
    try {
      const entries = await api.codeReviews(space);
      if (!newest()) return;
      this.entries = entries;
      this.loaded = true;
    } catch (e) {
      if (newest()) this.deps.report(message(e));
      return;
    }
    if (!this.selected) return;
    const now = this.entries.find((e) => e.path === this.selected);
    if (!now) {
      const title = this.review?.entry.title ?? this.selected;
      this.close();
      this.deps.notice(`${title} isn't waiting for a code review any more`);
    } else if (this.review && !sameRange(now.range, this.review.entry.range)) await this.open(now.path);
  }

  /** Opens the code review of the Page at `path`. */
  async open(path: string): Promise<void> {
    const space = this.deps.space();
    if (!space) return;
    const newest = this.opens.start();
    if (this.selected !== path) this.review = null;
    this.selected = path;
    this.failed = false;
    try {
      const review = await api.codeReview(space, path);
      if (!newest()) return;
      this.review = review;
      this.folds = {};
      this.file = 0;
      this.hunk = 0;
      this.move = null;
    } catch (e) {
      if (!newest()) return;
      this.review = null;
      this.failed = true;
      this.deps.report(message(e));
    }
  }

  /** Back to REVIEW's Pages. */
  close(): void {
    this.opens.start();
    this.selected = null;
    this.review = null;
    this.failed = false;
  }

  isFolded(file: CodeFile): boolean {
    return this.folds[file.path] ?? (isLarge(file) || file.status === "deleted");
  }

  fold(file: CodeFile, folded: boolean): void {
    this.folds[file.path] = folded;
  }

  /** `]c` / `[c`: the next or previous hunk, on into the next or previous file, stopping at the ends. */
  moveHunk(by: 1 | -1): void {
    const last = (this.files[this.file]?.hunks.length ?? 0) - 1;
    if (this.hunk + by >= 0 && this.hunk + by <= last) return this.goTo(this.file, this.hunk + by);
    for (let at = this.file + by; this.files[at]; at += by) {
      const hunks = this.files[at].hunks.length;
      if (hunks) return this.goTo(at, by === 1 ? 0 : hunks - 1);
    }
  }

  /** `]f` / `[f`: the next or previous file, stopping at the ends. */
  moveFile(by: 1 | -1): void {
    if (this.files[this.file + by]) this.goTo(this.file + by);
  }

  /** Takes a file in hand, at hunk `hunk`, unfolding it for one. */
  goTo(file: number, hunk?: number): void {
    this.file = file;
    this.hunk = hunk ?? 0;
    if (hunk !== undefined) this.fold(this.files[file], false);
    this.move = { to: hunk === undefined ? "file" : "hunk" };
  }
}
