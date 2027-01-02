// REVIEW's state, one per window, shared by the view (the diff, the hunk
// float, History underneath) and its sidebar (Changed / History): the
// Pages changed outside slate, the one selected and its diff, the hunk in
// hand, side-by-side or inline, the selected Page's history and the
// Space's log, and a commit shown in place of the review. Accepting writes
// no Page (slate-core keeps what you reviewed in the data folder and, for
// your other computers, in hidden files); reverting writes the Page through `coreEdit`, so the open Page is
// saved first and shows the write.
import { syncText } from "../syncText";
import {
  api,
  type Commit,
  type CommitDiff,
  type HistoryInfo,
  type Hunk,
  type LogEntry,
  type PageEdit,
  type ReviewDiff,
  type ReviewEntry,
} from "../api";
import { frontmatterEnd } from "../frontmatter";
import { latest } from "../latest";
import { message } from "../pageSession.svelte";

/** Conflict Compare: the open Page's text on disk against the editor's. */
export interface Compare {
  path: string;
  disk: string;
  mine: string;
  hunks: Hunk[];
}

/** The file and the hunk in hand, each of how many; null without any. */
export interface Position {
  file: [number, number] | null;
  hunk: [number, number] | null;
}

export interface ReviewDeps {
  space(): string | null;
  coreEdit<T>(paths: string[], run: () => Promise<T>): Promise<T | undefined>;
  /** Saves what is typed in the open Page. */
  flush(): Promise<unknown>;
  report(error: string | null): void;
  notice(text: string): void;
  /** Conflict Compare's choices (`lib/app/conflict.ts`): Reload from disk, Keep my edits, back to WRITE. */
  conflict: { reload(): void; keep(): void; close(): void };
  /** Reads the status bar's git state again (after a sync changed ahead/behind). */
  refreshGit(): void;
}

export class ReviewStore {
  /** The Space's repository; null until read. */
  info = $state<HistoryInfo | null>(null);
  /** Pages changed outside slate this week, newest first. */
  entries = $state<ReviewEntry[]>([]);
  /** The Page under review. */
  selected = $state<string | null>(null);
  diff = $state<ReviewDiff | null>(null);
  /** The hunk in hand (0-based). */
  hunk = $state(0);
  /** Inline (unified) instead of side by side (`SPC g d`). */
  inline = $state(false);
  /** The selected Page's commits, newest first. */
  history = $state<Commit[]>([]);
  /** The Space's latest commits (the sidebar's History). */
  log = $state<LogEntry[]>([]);
  /** A commit shown in place of the review (History's <cr>), with the Page it is of. */
  showing = $state<{ path: string; diff: CommitDiff } | null>(null);
  /** Conflict Compare, shown in place of the review (and of a commit). */
  comparing = $state<Compare | null>(null);
  loaded = $state(false);

  private reads = latest();

  constructor(private deps: ReviewDeps) {}

  get pending(): number {
    return this.entries.filter((e) => e.state === "pending").length;
  }

  get reverted(): number {
    return this.entries.filter((e) => e.state === "reverted").length;
  }

  /** The selected Page's place in the list (0-based), -1 if not listed. */
  get index(): number {
    return this.entries.findIndex((e) => e.path === this.selected);
  }

  /** Where the diff is, for the status bar: the Page in the list, the hunk in it (1-based, of how many). */
  get position(): Position {
    return {
      file: this.index >= 0 ? [this.index + 1, this.entries.length] : null,
      hunk: this.diff?.hunks.length ? [this.hunk + 1, this.diff.hunks.length] : null,
    };
  }

  /** Reads everything again for the window's Space, keeping the selection (else the newest pending Page). */
  async load(): Promise<void> {
    const space = this.deps.space();
    const newest = this.reads.start();
    if (!space) return;
    try {
      const info = await api.historyInfo(space);
      if (!newest()) return;
      this.info = info;
      if (!info.repo) {
        this.entries = [];
        this.loaded = true;
        return;
      }
      const [entries, log] = await Promise.all([api.reviewList(space), api.spaceHistory(space)]);
      if (!newest()) return;
      this.entries = entries;
      this.log = log;
      this.loaded = true;
      const keep = this.selected;
      const next = keep ?? entries.find((e) => e.state === "pending")?.path ?? entries[0]?.path ?? null;
      await this.select(next, keep === next);
    } catch (e) {
      this.deps.report(message(e));
    }
  }

  /** Selects a Page (any Page: one not in the list diffs against its last commit). */
  async select(path: string | null, keepHunk = false): Promise<void> {
    this.comparing = null;
    const space = this.deps.space();
    this.showing = null;
    this.selected = path;
    if (!space || !path) {
      this.diff = null;
      this.history = [];
      return;
    }
    try {
      const [diff, history] = await Promise.all([api.reviewDiff(space, path), api.pageHistory(space, path)]);
      if (this.selected !== path) return;
      this.setDiff(diff, keepHunk);
      this.history = history;
    } catch (e) {
      this.deps.report(message(e));
    }
  }

  private setDiff(diff: ReviewDiff, keepHunk = true) {
    this.diff = diff;
    const last = Math.max(0, diff.hunks.length - 1);
    this.hunk = keepHunk ? Math.min(this.hunk, last) : 0;
    const at = this.entries.findIndex((e) => e.path === diff.entry.path);
    if (at >= 0) this.entries[at] = diff.entry;
  }

  /** `]c` / `[c`: the next or previous hunk, stopping at the ends. */
  moveHunk(by: 1 | -1): boolean {
    const n = this.diff?.hunks.length ?? 0;
    if (!n) return false;
    this.hunk = Math.max(0, Math.min(n - 1, this.hunk + by));
    return true;
  }

  /** `]g` / `[g`: the next or previous changed Page (wrapping). */
  async moveFile(by: 1 | -1): Promise<void> {
    const n = this.entries.length;
    if (!n) return;
    const at = this.index;
    const next = at < 0 ? 0 : (at + by + n) % n;
    await this.select(this.entries[next].path);
  }

  /** After the selected Page is done: the next pending one. */
  private async onwards() {
    if (this.diff?.hunks.length) return;
    const pending = this.entries.find((e) => e.state === "pending" && e.path !== this.selected);
    if (pending) await this.select(pending.path);
  }

  /** `ga` (a hunk) or `gA` (the file, `hunk` null). */
  async accept(hunk: number | null): Promise<void> {
    const space = this.deps.space();
    const path = this.selected;
    if (!space || !path || (hunk !== null && !this.diff?.hunks[hunk])) return;
    try {
      this.setDiff(await api.reviewAccept(space, path, hunk));
      this.deps.report(null);
      await this.onwards();
    } catch (e) {
      this.deps.report(message(e));
    }
  }

  /** `gr` (a hunk) or the whole file (`hunk` null): the Page is written back, as your change. */
  async revert(hunk: number | null): Promise<void> {
    const space = this.deps.space();
    const path = this.selected;
    const reviewed = this.diff?.current;
    if (!space || !path || reviewed === undefined || (hunk !== null && !this.diff?.hunks[hunk])) return;
    try {
      const left = await this.deps.coreEdit([path], () => api.reviewRevert(space, path, hunk, reviewed));
      if (!left) return;
      this.setDiff(left);
      this.deps.report(null);
      await this.onwards();
    } catch (e) {
      this.deps.report(message(e));
    }
  }

  /** `A` in the sidebar: accepts every pending Page. */
  async acceptAll(): Promise<void> {
    const space = this.deps.space();
    if (!space) return;
    const pending = this.entries.filter((e) => e.state === "pending").map((e) => e.path);
    try {
      for (const path of pending) {
        const d = await api.reviewAccept(space, path, null);
        const at = this.entries.findIndex((e) => e.path === path);
        if (at >= 0) this.entries[at] = d.entry;
        if (path === this.selected) this.setDiff(d);
      }
      if (pending.length) this.deps.notice(`Accepted ${pending.length} ${pending.length === 1 ? "Page" : "Pages"}`);
    } catch (e) {
      this.deps.report(message(e));
    }
  }

  /** History's <cr>: shows what commit `hash` changed in `path` (the selected Page by default). */
  async showCommit(hash: string, path = this.selected): Promise<void> {
    this.comparing = null;
    const space = this.deps.space();
    if (!space || !path) return;
    try {
      const diff = await api.commitDiff(space, path, hash);
      this.showing = { path, diff };
    } catch (e) {
      this.deps.report(message(e));
    }
  }

  /** Conflict Compare's Reload from disk or Keep my edits. */
  chooseInConflict(choice: "reload" | "keep"): void {
    if (this.comparing) this.deps.conflict[choice]();
  }

  /** Back from a shown commit (or Conflict Compare) to the review. */
  back(): boolean {
    if (this.comparing) {
      this.deps.conflict.close();
      return true;
    }
    if (!this.showing) return false;
    this.showing = null;
    return true;
  }

  /** Restore: the Page's text at `hash` comes back as a new commit. */
  async restore(hash: string, path = this.showing?.path ?? this.selected): Promise<void> {
    const space = this.deps.space();
    if (!space || !path) return;
    try {
      const made = await this.deps.coreEdit([path], () => api.restorePage(space, path, hash));
      if (!made) return;
      this.deps.notice(`Restored ${path}: ${made.subject}`);
      this.showing = null;
      await this.load();
    } catch (e) {
      this.deps.report(message(e));
    }
  }

  /**
   * The selected Page is a ticket in Awaiting you (`status: awaiting-you`,
   * or an old `state:`/`status: review`): REVIEW offers Mark done for it.
   */
  get ticketInReview(): boolean {
    const text = this.diff?.current ?? "";
    const end = frontmatterEnd(text);
    if (end === null) return false;
    const front = text.slice(0, end);
    return /^type:\s*ticket\s*$/m.test(front) && (/^(state|status):\s*review\s*$/m.test(front) || /^status:\s*awaiting-you\s*$/m.test(front));
  }

  /** `gm` Mark done, on the ticket in review (`set_page`). */
  async markTicket(edit: PageEdit, said: string): Promise<boolean> {
    const space = this.deps.space();
    const path = this.selected;
    if (!space || !path || !this.ticketInReview) return false;
    try {
      const card = await this.deps.coreEdit([path], () => api.setPage(space, path, edit));
      if (!card) return true;
      this.deps.notice(`${card.title}: ${said}`);
      await this.load();
    } catch (e) {
      this.deps.report(message(e));
    }
    return true;
  }

  /** Syncs: the core commits what waits, pulls, then pushes; what is typed is saved first. Reports what moved. From any mode, so it asks the core, not `info` (REVIEW's), about the remote. */
  async sync(): Promise<void> {
    const space = this.deps.space();
    if (!space) return;
    try {
      await this.deps.flush();
      this.deps.notice(syncText(await api.sync(space)));
      if (this.loaded && this.deps.space() === space) await this.load();
    } catch (e) {
      this.deps.report(`Couldn't sync: ${message(e)}`);
    } finally {
      // A refused sync fetched too: the badge says how far apart they are.
      this.deps.refreshGit();
    }
  }

  /** Pushes the Space's branch, what waits to be committed included (only offered with a remote). */
  async push(): Promise<void> {
    const space = this.deps.space();
    if (!space || !this.info?.remote) return;
    try {
      await this.deps.flush();
      await api.push(space);
      this.deps.notice("Pushed");
    } catch (e) {
      this.deps.report(`Couldn't push: ${message(e)}`);
    }
  }

  /** `git init` for a Space that isn't a repository. */
  async gitInit(): Promise<void> {
    const space = this.deps.space();
    if (!space) return;
    try {
      await api.gitInit(space);
      this.deps.notice(`${space} is a git repository now: slate keeps its history`);
      await this.load();
    } catch (e) {
      this.deps.report(`Couldn't git init: ${message(e)}`);
    }
  }
}
