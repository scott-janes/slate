// The code review that is open read by commit: the commits of the range
// shown, oldest first, each with its own files once it is opened (`gc` goes
// from the files to this and back, and the choice is kept in the settings).
// The files of the open commits are the store's files then, one after
// another, so the keys, folds and comments work as they do by file; going on
// past the last of them opens the next commit (`unread`). A comment shows in
// the one commit slate-core found its line in (`homes`), one made since in
// the commit it was made on, and above the commits when none has it.
import { api, type CodeAnchor, type CodeComment, type CodeCommit, type CodeCommits, type CodeDiff, type CodeFile, type CodeHeld, type CodeLocation } from "../../api";
import { latest } from "../../latest";
import { message } from "../../pageSession.svelte";
import type { CodeDeps, CodeStore } from "./codeStore.svelte";
import { rowLike } from "./round.svelte";
import { changedRow, lineAt } from "./segments";
import { type Anchor, type Place, type Thread, anchorOf, hashOf, nowOf, placeAt, threadsBy } from "./threads";

/** A commit as it is listed; its files are the store's from `from` on. */
export interface Part {
  commit: CodeCommit;
  open: boolean;
  /** What it changed; null: not open, or still being read. */
  diff: CodeDiff | null;
  from: number;
}

export class Commits {
  /** By commit, not by file. */
  on = $state(false);
  /** The list couldn't be read (the error was a toast). */
  failed = $state(false);
  private list = $state.raw<CodeCommits | null>(null);
  private opened = $state.raw<ReadonlySet<string>>(new Set());
  /** What was read of each commit, by SHA: that never changes. */
  private diffs = $state.raw<Record<string, CodeDiff>>({});
  /** The commit of each file read. */
  private shas = new WeakMap<CodeFile, string>();
  private reading = new Map<string, Promise<boolean>>();
  private lists = latest();
  private reviews = latest();
  private sameReview = this.reviews.start();

  /** null until they are read. */
  readonly parts = $derived.by((): Part[] | null => {
    let from = 0;
    return (
      this.list?.commits.map((commit) => {
        const open = this.opened.has(commit.sha);
        const part = { commit, open, diff: open ? (this.diffs[commit.sha] ?? null) : null, from };
        from += part.diff?.files.length ?? 0;
        return part;
      }) ?? null
    );
  });
  readonly files = $derived((this.parts ?? []).flatMap((p) => p.diff?.files ?? []));
  /** Where comments are, by what they say (`hashOf`). */
  private homes = $derived(new Map(Object.entries(this.list?.homes ?? {}).map(([id, place]) => [hashOf({ id }), place])));

  constructor(
    private code: CodeStore,
    private deps: CodeDeps,
  ) {}

  /** How many newer commits aren't listed. */
  get more(): number {
    return this.list?.more ?? 0;
  }

  /** One that is open is still being read. */
  get reads(): boolean {
    return !!this.parts?.some((p) => p.open && !p.diff);
  }

  /** The commit a file is of; null: it is one of the whole change's. */
  shaOf(file: CodeFile): string | null {
    return this.shas.get(file) ?? null;
  }

  /** The commit the store's file at `at` is in. */
  partOf(at: number): Part | null {
    return this.parts?.find((p) => p.diff && p.from <= at && at < p.from + p.diff.files.length) ?? null;
  }

  /** Another code review opens, as the user last read one. */
  reset(): void {
    this.sameReview = this.reviews.start();
    this.lists.start();
    this.on = this.deps.byCommit();
    this.failed = false;
    this.list = null;
    this.opened = new Set();
    this.diffs = {};
    this.reading.clear();
  }

  /** `gc`: the commits, or back to the files, at the line in hand when the other has it. `at`: the file on screen, when that isn't the one in hand. */
  toggle(at = this.code.file): void {
    if (!this.code.review) return;
    if (this.code.styles.tour) return this.deps.notice("The Tour is about the whole change. By commit is in Diff and Hunks");
    this.swap(at);
    this.deps.setByCommit(this.on);
  }

  /** To the files, for this review alone: the setting stays. */
  byFile(): void {
    if (this.on) this.swap(this.code.file);
  }

  private swap(at: number): void {
    if (!this.code.review) return;
    const file = this.code.files[at];
    const row = file && changedRow(file, at === this.code.file ? this.code.row : null);
    this.on = !this.on;
    if (this.on) {
      this.code.take(0);
      return void this.read(file && row !== null ? held(anchorOf(this.code.review.diff, file, row)) : null);
    }
    this.lists.start();
    const to = this.code.files.findIndex((f) => f.path === file?.path || f.old_path === file?.path);
    const line = file && row !== null ? lineAt(file, row) : null;
    this.code.arrive(to < 0 ? null : to, to >= 0 && line ? rowLike(this.code.files[to], line) : null);
  }

  /** Reads the commits of the range shown, and goes to `line`; else it stays at the file in hand, or opens the first commit. */
  async read(line: CodeHeld | null = null): Promise<void> {
    const [space, path] = [this.deps.space(), this.code.selected];
    if (!space || !path) return;
    const newest = this.lists.start();
    this.failed = false;
    const before = this.code.files[this.code.file];
    try {
      const list = await api.codeReviewCommits(space, path, this.code.whole, line);
      if (!newest()) return;
      this.keeping(() => (this.list = list));
    } catch (e) {
      if (!newest()) return;
      this.failed = true;
      return this.deps.report(message(e));
    }
    const { held = null, commits } = this.list!;
    const to = held?.commit ?? (this.files.length ? null : commits.find((c) => !c.merge)?.sha);
    if (to && !(await this.open(to))) return;
    if (!newest()) return;
    const place = held && this.placeIn(held.commit, held.location);
    if (place && place.file !== null) return this.code.arrive(place.file, place.row);
    const stayed = before !== undefined && this.files[this.code.file] === before;
    this.code.arrive(stayed ? this.code.file : null, stayed ? this.code.row : null);
  }

  /** Shows a commit's files, reading them the first time; whether they are there. */
  open(sha: string): Promise<boolean> {
    if (!this.opened.has(sha)) this.keeping(() => (this.opened = new Set([...this.opened, sha])));
    if (this.diffs[sha]) return Promise.resolve(true);
    let reading = this.reading.get(sha);
    if (!reading) this.reading.set(sha, (reading = this.readCommit(sha)));
    return reading;
  }

  close(sha: string): void {
    this.keeping(() => (this.opened = new Set([...this.opened].filter((s) => s !== sha))));
  }

  /** A click on a commit. */
  press({ commit, open }: Part): void {
    if (open) this.close(commit.sha);
    else void this.open(commit.sha);
  }

  /** Shows a commit's first file. */
  async goTo(sha: string): Promise<void> {
    const same = this.sameReview;
    if (!(await this.open(sha)) || !same() || !this.on) return;
    const part = this.parts?.find((p) => p.commit.sha === sha);
    if (part?.diff?.files.length) this.code.goTo(part.from);
  }

  private async readCommit(sha: string): Promise<boolean> {
    const [space, path, same] = [this.deps.space(), this.code.selected, this.sameReview];
    if (!space || !path) return false;
    try {
      const diff = await api.codeReviewCommit(space, path, this.code.whole, sha);
      if (!same()) return false;
      for (const file of diff.files) this.shas.set(file, sha);
      this.keeping(() => (this.diffs = { ...this.diffs, [sha]: diff }));
      return true;
    } catch (e) {
      if (!same()) return false;
      this.close(sha);
      this.deps.report(message(e));
      return false;
    } finally {
      if (same()) this.reading.delete(sha);
    }
  }

  /** Changes which files there are, the one in hand staying so (gone: the one in its place). */
  private keeping(change: () => void): void {
    if (!this.on) return change();
    const file = this.code.files[this.code.file];
    change();
    const at = file ? this.files.indexOf(file) : -1;
    if (at >= 0) this.code.file = at;
    else this.code.take(Math.max(0, Math.min(this.code.file, this.files.length - 1)));
  }

  /** The first commit between the file at `at` and the one after it (`by` -1: before) whose files aren't shown. */
  unread(at: number, by: 1 | -1): string | null {
    const parts = this.parts ?? [];
    const indexOf = (file: number) => parts.findIndex((p) => p === this.partOf(file));
    const end = by === 1 ? parts.length : -1;
    const here = indexOf(at);
    const next = indexOf(at + by);
    if (here >= 0 && here === next) return null;
    const stop = next < 0 ? end : next;
    for (let i = here < 0 ? (by === 1 ? 0 : parts.length - 1) : here + by; i !== stop; i += by) {
      if (!parts[i].commit.merge && !parts[i].diff) return parts[i].commit.sha;
    }
    return null;
  }

  /** Where a line of a commit's change is among the files. */
  private placeIn(sha: string, location: CodeLocation): Place | null {
    const part = this.parts?.find((p) => p.commit.sha === sha);
    if (!part?.diff) return null;
    const { file, row } = placeAt(part.diff, location);
    return file === null ? null : { file: part.from + file, row };
  }

  /** The commit a line counted in `at` was commented on in. */
  private madeOn({ location, at }: Pick<Anchor, "location" | "at">): string | null {
    if (!location || !at) return null;
    return this.list?.commits.find((c) => (location.old ? c.parent : c.sha)?.startsWith(at))?.sha ?? null;
  }

  /** Where the box for a new comment is. */
  placeOf(anchor: Anchor): Place {
    const sha = this.madeOn(anchor);
    return (sha && this.placeIn(sha, anchor.location!)) || { file: null, row: null };
  }

  /** Each comment in its commit, or above them all; `anchors` are those of the files. */
  threads(diff: CodeDiff, comments: CodeComment[], anchors: CodeAnchor[]): Thread[] {
    return threadsBy(comments, anchors, (comment, anchor) => {
      const home = this.homes.get(hashOf(comment));
      const sha = home === undefined ? this.madeOn(comment) : (home?.commit ?? null);
      const location = home?.location ?? comment.location;
      const open = this.parts?.some((p) => p.commit.sha === sha && p.diff);
      if (sha && !open) return { file: null, row: null, commit: sha, location, state: "here" };
      const place = sha && location ? this.placeIn(sha, location) : null;
      if (place) return { ...place, commit: sha, location, state: "here" };
      return { ...nowOf(diff, comment, anchor), file: null, row: null, commit: null };
    });
  }
}

const held = ({ location, at }: ReturnType<typeof anchorOf>): CodeHeld | null => location && { location, at };
