// The code reviews of this window's Space, shared by REVIEW (the Code view
// and the sidebar's Code rows): the Pages waiting for one, the one open and
// what changed in it, the file, hunk and line in hand, what is folded, the
// comments (each in its place, `threads.ts`) and the one being written.
// Approving it is `approval.svelte.ts`, asking for changes `changes.svelte.ts`,
// what is new since the last round or all of it `round.svelte.ts`, reading it
// commit by commit `commits.svelte.ts`, check's findings `findings.ts`, what a
// symbol under the mouse is `hovers.svelte.ts`, the files opened to see where
// one is defined `definitions.svelte.ts`, Diff, Hunks or Tour
// `styles.svelte.ts`, going over it a hunk at a time `hunks.svelte.ts`, the
// steps its build wrote `tour.svelte.ts`, and how it stands when another model
// writes those `tourWriter.svelte.ts`. slate-core decides what waits, reads
// git and writes the review's Page (`code_review.rs`).
import { api, type CodeComment, type CodeDiff, type CodeEntry, type CodeFile, type CodeReview, type ReviewEdit, type ReviewPage, type ReviewRange, type ReviewStyle } from "../../api";
import { latest } from "../../latest";
import { message } from "../../pageSession.svelte";
import type { Position } from "../reviewStore.svelte";
import { type Opened, type Segment, hunkAt, segmentsOf, startsOf, stepRow } from "./segments";
import { Approval } from "./approval.svelte";
import { Changes } from "./changes.svelte";
import { Commits } from "./commits.svelte";
import { Definitions } from "./definitions.svelte";
import { Findings, undecided } from "./findings";
import { Hovers } from "./hovers.svelte";
import { Hunks } from "./hunks.svelte";
import { NIT, isBlank, nitMark } from "./nit";
import { type Held, Round, rowNear } from "./round.svelte";
import { Styles } from "./styles.svelte";
import { Tour } from "./tour.svelte";
import { TourWriter } from "./tourWriter.svelte";
import { type Anchor, type Place, type Thread, anchorOf, placeOf, threadsOf, whereOf } from "./threads";

/** A file with more changed lines than this starts folded. */
const LARGE = 600;

export interface CodeDeps {
  space(): string | null;
  /** Whether the user reads code reviews by commit, and keeping that. */
  byCommit(): boolean;
  setByCommit(on: boolean): void;
  /** The style a code review opens in, and keeping the one the user chose. */
  opensIn(): ReviewStyle;
  /** A change of more lines than this opens in the Tour; null: none does for that. */
  tourOver(): number | null;
  styleUsed(style: ReviewStyle): void;
  /** Another model than the builder's writes tours. */
  tourWriter(): boolean;
  coreEdit<T>(paths: string[], run: () => Promise<T>): Promise<T | undefined>;
  report(error: string): void;
  notice(text: string): void;
}

const sameRange = (a: ReviewRange, b: ReviewRange) => a.base === b.base && a.head === b.head;

/** A file too long to show before it is asked for. */
export const isLarge = (file: CodeFile) => file.added + file.removed > LARGE;

function countOpen(threads: Thread[]) {
  const open = threads.filter((t) => !t.comment.resolved && !undecided(t.comment));
  return { open: open.length, blocking: open.filter((t) => t.comment.blocking).length };
}

const NO_PAGE: ReviewPage = { path: null, comments: [], viewed: [] };
const HUNKS_ONLY: Opened = { whole: false, gaps: [] };

/** The comment being written: a reply to a thread, or a new one on its anchor. */
export type Box = {
  /** Its draft's, and its own. */
  key: string;
  /** "Comment on line 12 of src/login.ts" */
  label: string;
} & ({ reply: string } | { anchor: Anchor & { at: string } });

/** What shows in one file besides its diff, or above the files. */
export interface Said {
  /** In its header. */
  head: Thread[];
  /** Under a row. */
  rows: Map<number, Thread[]>;
}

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
  /** Its comments and viewed files: read again on their own. */
  page = $state.raw<ReviewPage>(NO_PAGE);
  /** The file in hand, its hunk (0-based) and its line, a row of its inline diff. */
  file = $state(0);
  hunk = $state(0);
  row = $state<number | null>(null);
  /** The last move: to a hunk, a line, a file's top or that of them all. A new one each time, so the view scrolls there again. */
  move = $state.raw<{ to: "hunk" | "line" | "file" | "top" } | null>(null);
  /** Side by side (`SPC g d`), not inline. Rows are counted inline in both: a row is one line. */
  split = $state(false);
  /** A line to draw wherever it is: the one kept in its place from one layout to the other. */
  kept = $state.raw<Place | null>(null);
  /** Files folded or unfolded by hand, by `keyOf`. */
  private folds = $state<Record<string, boolean>>({});
  /** What of each file is shown beside its hunks, by `keyOf`. */
  private opened = $state.raw<Record<string, Opened>>({});

  box = $state.raw<Box | null>(null);
  /** What was typed and not saved, by box: a closed one's is there when it opens again. */
  private drafts = $state<Record<string, string>>({});
  /** The whole change was asked for, not only what is new. */
  whole = false;
  /** The box's comment is on its way. */
  saving = $state(false);

  /** Every comment, in its place. */
  threads = $derived.by((): Thread[] => {
    if (!this.review) return [];
    const { diff, anchors } = this.review;
    return this.commits.on ? this.commits.threads(diff, this.page.comments, anchors) : threadsOf(diff, this.page.comments, anchors);
  });
  /** Where the box for a new comment is. */
  readonly boxPlace = $derived.by((): Place | null => {
    const box = this.box;
    if (!this.review || !box || !("anchor" in box)) return null;
    return this.commits.on ? this.commits.placeOf(box.anchor) : placeOf(this.review.diff, box.anchor);
  });
  /** What is said on each file of the change; `null`: on all of it. */
  private said = $derived.by(() => {
    const all = new Map<number | null, Said>();
    for (const t of this.threads) {
      // Its commit isn't open, and says so.
      if (t.commit && t.file === null) continue;
      let here = all.get(t.file);
      if (!here) all.set(t.file, (here = { head: [], rows: new Map() }));
      if (t.row === null) here.head.push(t);
      else here.rows.set(t.row, [...(here.rows.get(t.row) ?? []), t]);
    }
    return all;
  });

  /** The files ticked as viewed that are as they were then. */
  private viewed = $derived.by(() => {
    const head = this.review?.diff.head ?? "";
    const still = new Set(this.review?.viewed.map((v) => `${v.path}@${v.at}`));
    return new Set(this.page.viewed.filter((v) => (v.at && head.startsWith(v.at)) || still.has(`${v.path}@${v.at}`)).map((v) => v.path));
  });

  private lists = latest();
  private opens = latest();
  private pages = latest();
  /** Edits go one after another; how many began or ended says whether a read was before one. */
  private edits: Promise<unknown> = Promise.resolve();
  private edited = 0;

  readonly approval: Approval;
  readonly changes: Changes;
  readonly round = new Round(this);
  readonly commits: Commits;
  readonly findings: Findings;
  readonly hovers: Hovers;
  readonly definitions: Definitions;
  readonly styles: Styles;
  readonly hunks: Hunks;
  readonly tour: Tour;
  readonly writer: TourWriter;

  constructor(private deps: CodeDeps) {
    this.approval = new Approval(this, deps);
    this.changes = new Changes(this, deps);
    this.commits = new Commits(this, deps);
    this.findings = new Findings(this, deps);
    this.hovers = new Hovers(this, deps);
    this.definitions = new Definitions(this, deps);
    this.styles = new Styles(this, deps);
    this.hunks = new Hunks(this, deps);
    this.tour = new Tour(this);
    this.writer = new TourWriter(this, deps);
  }

  /** The files shown: the change's, or those of the commits that are open. */
  get files(): CodeFile[] {
    return this.commits.on ? this.commits.files : (this.review?.diff.files ?? []);
  }

  /** The change the file at `at` is in: one commit's, or all of it. */
  private diffOf(at: number): CodeDiff | null {
    return (this.commits.on ? this.commits.partOf(at)?.diff : this.review?.diff) ?? null;
  }

  /** What tells a file from every other, also of other commits. */
  keyOf(file: CodeFile): string {
    return `${this.commits.shaOf(file) ?? ""}:${file.path}`;
  }

  /** For the status bar: the file in the change (or its commit), the hunk in the file. */
  get position(): Position {
    if (!this.styles.diff) return { file: null, hunk: this.hunks.position };
    const hunks = this.files[this.file]?.hunks.length;
    const from = this.commits.on ? (this.commits.partOf(this.file)?.from ?? 0) : 0;
    const files = this.diffOf(this.file)?.files.length;
    return {
      file: files ? [this.file - from + 1, files] : null,
      hunk: hunks ? [this.hunk + 1, hunks] : null,
    };
  }

  /**
   * Reads what waits again; the open one follows: closed when it no longer
   * waits, read again when its commits changed, else only its comments and its
   * tour.
   */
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
      // Being approved or sent back: that closes it.
      if (this.leaving === this.selected) return;
      const title = this.review?.entry.title ?? this.selected;
      this.close();
      this.deps.notice(`${title} isn't waiting for a code review any more`);
    } else if (this.review && !sameRange(now.range, this.review.entry.range)) await this.open(now.path);
    else if (this.review) {
      await Promise.all([this.readPage(), this.writer.read(space, now.path)]);
      if (this.selected === now.path) this.writer.tell();
    }
  }

  /** Reads the comments and viewed files again (an agent answered): nothing else of the view changes. */
  private async readPage(): Promise<void> {
    const [space, path] = [this.deps.space(), this.selected];
    if (!space || !path) return;
    const newest = this.pages.start();
    const before = this.edited;
    try {
      const page = await api.codeReviewPage(space, path);
      if (!newest() || this.selected !== path) return;
      // An edit meanwhile: this may be from before it.
      if (before !== this.edited) return await this.readPage();
      this.page = page;
      if (page.tour_mark !== this.review?.page.tour_mark) await this.follow();
    } catch (e) {
      if (newest()) this.deps.report(message(e));
    }
  }

  /** Opens the code review of the Page at `path`; the one that is open, read again, in the range it shows. */
  async open(path: string): Promise<void> {
    const space = this.deps.space();
    if (!space) return;
    const newest = this.opens.start();
    if (this.selected !== path) {
      this.leave();
      this.styles.reset();
    }
    this.selected = path;
    this.failed = false;
    const before = this.edited;
    try {
      const [review] = await Promise.all([api.codeReview(space, path, this.whole), this.writer.read(space, path)]);
      if (!newest()) return;
      this.folds = {};
      this.show(review, before);
      this.styles.opened();
      this.start();
      this.move = null;
      if (this.commits.on) void this.commits.read();
    } catch (e) {
      if (!newest()) return;
      this.review = null;
      this.failed = true;
      this.deps.report(message(e));
    }
  }

  /** Shows the whole change of the review that is open, or only what is new, staying where `held` is; on a failure nothing changes. */
  async showRange(whole: boolean, held: Held | null): Promise<void> {
    const [space, path] = [this.deps.space(), this.selected];
    if (!space || !path) return;
    const newest = this.opens.start();
    const before = this.edited;
    try {
      const review = await api.codeReview(space, path, whole);
      if (!newest()) return;
      const moved = this.move !== null || held?.path !== this.files[this.file]?.path;
      this.whole = whole;
      this.show(review, before);
      if (this.commits.on) return void this.commits.read();
      const at = this.files.findIndex((f) => f.path === held?.path);
      const line = at < 0 || !this.showsRows(at) ? null : (held?.line ?? null);
      const row = line === null ? null : rowNear(this.files[at], line);
      if (moved) return this.arrive(at < 0 ? null : at, row);
      if (at < 0) this.start();
      else this.take(at);
      this.move = null;
    } catch (e) {
      if (newest()) this.deps.report(message(e));
    }
  }

  /** Takes a file, and a line of it, in hand, and shows it; `null`: the first file, from the top of them all. */
  arrive(at: number | null, row: number | null): void {
    if (at === null) this.start();
    else this.take(at);
    if (at !== null && row !== null) {
      this.fold(this.files[at], false);
      this.goToLine(at, row);
    }
    this.move = { to: at === null ? "top" : row === null ? "file" : "hunk" };
  }

  /** Takes what the style begins with in hand. */
  private start(): void {
    const first = this.styles.diff ? null : this.hunks.all[0];
    this.take(first?.file ?? 0, first?.hunk ?? 0);
    if (this.styles.tour) this.tour.start();
  }

  /** Takes what was read for the one shown; `before`: the edits begun or ended when it was asked for. */
  private show(review: CodeReview, before: number): void {
    this.review = review;
    this.page = review.page;
    this.opened = {};
    this.hunks.reset();
    this.definitions.reset();
    void this.hovers.open();
    if (before !== this.edited) void this.readPage();
  }

  /** Back to REVIEW's Pages. */
  close(): void {
    this.opens.start();
    this.leave();
    this.selected = null;
    this.failed = false;
  }

  /** Puts away what belongs to the review that was open: it, its box (the draft is kept) and what was asked about it. */
  private leave(): void {
    if (this.selected) this.hovers.close();
    this.closeBox();
    this.approval.cancel();
    this.changes.cancel();
    this.definitions.reset();
    this.review = null;
    this.whole = false;
    this.commits.reset();
  }

  isFolded(file: CodeFile): boolean {
    return this.folds[this.keyOf(file)] ?? (isLarge(file) || file.status === "deleted" || this.isViewed(file));
  }

  fold(file: CodeFile, folded: boolean): void {
    this.folds[this.keyOf(file)] = folded;
  }

  isViewed(file: CodeFile): boolean {
    return !this.commits.shaOf(file) && this.viewed.has(file.path);
  }

  openedOf(file: CodeFile): Opened {
    return this.opened[this.keyOf(file)] ?? HUNKS_ONLY;
  }

  /** Shows more of a file (or less): all of it, or one more gap. */
  showMore(file: CodeFile, more: { whole: boolean } | { gap: Segment }): void {
    const now = this.openedOf(file);
    const next = "whole" in more ? { ...now, whole: more.whole } : { ...now, gaps: [...now.gaps, [more.gap.from, more.gap.to] as const] };
    this.opened = { ...this.opened, [this.keyOf(file)]: next };
  }

  /** The parts of the file at `at`, each row with something under it ending one. */
  segmentsAt(at: number, split = this.split): Segment[] {
    const file = this.files[at];
    const marks = new Set(this.saidOn(at).rows.keys());
    const box = this.boxRow(at);
    if (box !== null) marks.add(box);
    return segmentsOf(
      file,
      this.openedOf(file),
      [...marks].sort((a, b) => a - b),
      split,
    );
  }

  /** `]c` / `[c`: the next or previous hunk from the line in hand, on into the next or previous file, stopping at the ends. */
  moveHunk(by: 1 | -1): void {
    if (this.styles.tour) return this.tour.stepHunk(by);
    if (this.styles.hunks) return this.hunks.step(by);
    const here = this.files[this.file];
    const row = this.row ?? 0;
    const starts = here ? startsOf(here) : [];
    const next = by === 1 ? starts.findIndex((s) => s > row) : starts.filter((s) => s < row).length - 1;
    if (next >= 0) return this.goTo(this.file, next);
    this.onward(by, () => this.moveHunk(by), (at) => {
      const hunks = this.files[at].hunks.length;
      if (hunks) this.goTo(at, by === 1 ? 0 : hunks - 1);
      return !!hunks;
    });
  }

  /**
   * Goes over the files after (or before) the one in hand until one is taken. By commit, one on the way that isn't open is opened
   * first, and then `again` is done, unless the user went elsewhere meanwhile.
   */
  private onward(by: 1 | -1, again: () => void, take: (at: number) => boolean): void {
    for (let at = this.file; ; at += by) {
      const sha = this.commits.on ? this.commits.unread(at, by) : null;
      if (sha) {
        const [file, row] = [this.files[this.file], this.row];
        void this.commits.open(sha).then((open) => {
          if (open && file && this.files[this.file] === file && this.row === row) again();
        });
        return;
      }
      if (!this.files[at + by] || take(at + by)) return;
    }
  }

  /** `]f` / `[f`: the next or previous file, stopping at the ends. */
  moveFile(by: 1 | -1): void {
    if (this.styles.tour) return this.tour.stepFile(by);
    if (this.styles.hunks) return this.hunks.stepFile(by);
    this.onward(by, () => this.moveFile(by), (at) => {
      this.goTo(at);
      return true;
    });
  }

  /** Takes a file in hand, at hunk `hunk`, unfolding it for one. */
  goTo(file: number, hunk?: number): void {
    this.take(file, hunk);
    if (hunk !== undefined) this.fold(this.files[file], false);
    this.move = { to: hunk === undefined ? "file" : "hunk" };
  }

  take(file: number, hunk = 0): void {
    const to = this.files[file];
    this.file = file;
    this.hunk = hunk;
    this.row = to ? (startsOf(to)[hunk] ?? null) : null;
    this.hunks.moved();
  }

  /** `j` / `k`: the next or previous line shown (side by side too a change's removed lines, then its added ones), on into the next or previous file that shows any, stopping at the ends. */
  moveLine(by: 1 | -1): void {
    if (!this.styles.diff) return this.hunks.moveLine(by);
    const step = (at: number, row: number | null) => {
      const next = this.showsRows(at) ? stepRow(this.segmentsAt(at, false), row, by) : null;
      if (next !== null) this.goToLine(at, next);
      return next !== null;
    };
    if (!step(this.file, this.row)) this.onward(by, () => this.moveLine(by), (at) => step(at, null));
  }

  /** Takes a line in hand, and the hunk it is in or near. */
  goToLine(file: number, row: number, hunk = this.styles.diff ? hunkAt(this.files[file], row) : this.hunks.hunkOn(file, row)): void {
    this.file = file;
    this.row = row;
    this.hunk = hunk;
    this.move = { to: "line" };
    this.hunks.moved();
  }

  /** Hunks and Tour show a folded file's too. */
  private showsRows(at: number): boolean {
    const file = this.files[at];
    return !!file && !file.no_text && !!file.hunks.length && (!this.styles.diff || !this.isFolded(file));
  }

  /** What is said on the file at `at`; null: above the files. */
  saidOn(at: number | null): Said {
    return this.said.get(at) ?? { head: [], rows: new Map() };
  }

  /** How many open comments are in a commit. */
  openIn(sha: string): { open: number; blocking: number } {
    return countOpen(this.threads.filter((t) => t.commit === sha));
  }

  /** How many comments on the file at `at` are open, and how many of those hold up Approve. */
  openOn(at: number): { open: number; blocking: number } {
    return countOpen(this.threads.filter((t) => t.file === at));
  }

  /** The comments that hold up Approve. */
  get blocking(): Thread[] {
    return this.threads.filter((t) => t.comment.blocking);
  }

  /** The open ones whose last word is the user's: Request changes sends them. */
  get forAgent(): CodeComment[] {
    return this.page.comments.filter((c) => c.for_agent);
  }

  /** The Page being approved or sent back, until slate-core has answered. */
  get leaving(): string | null {
    return this.approval.sending ?? this.changes.sending;
  }

  /** Whether a comment is still being written, which it then says: the review can't end yet. */
  unsaved(): boolean {
    const writing = !!this.box && !isBlank(this.draft);
    if (writing) this.deps.notice("Save the comment you're writing first, or cancel it");
    return writing;
  }

  /** Takes the place of a comment in hand, opening its commit and unfolding its file for a line. */
  async showThread(thread: Thread): Promise<void> {
    if (thread.commit && thread.file === null && !(await this.commits.open(thread.commit))) return;
    const now = this.threads.find((t) => t.key === thread.key);
    if (!now) return;
    const { file, row } = now;
    if (file === null) {
      // In Hunks and Tour the summary has it.
      if (!this.styles.diff) this.hunks.finish();
      this.move = { to: "top" };
    } else if (row === null) this.goTo(file);
    else {
      this.fold(this.files[file], false);
      this.goToLine(file, row);
    }
  }

  /** The box for a new comment, when it is on the whole file at `file` (null: on the whole change). */
  boxOn(file: number | null): Box | null {
    return this.boxPlace?.file === file && this.boxPlace.row === null ? this.box : null;
  }

  /** The row of the file at `at` that box is under. */
  boxRow(at: number): number | null {
    return this.boxPlace?.file === at ? this.boxPlace.row : null;
  }

  /** `c`: a comment on the line in hand, or on its file when no line of that shows; `n`: a nit. */
  comment(nit = false): void {
    this.write(this.file, this.showsRows(this.file) ? this.row : null);
    if (isBlank(this.draft)) this.draft = nit ? NIT : "";
    else if (nit && !nitMark(this.draft)) this.draft = NIT + this.draft;
  }

  /** `C`: a comment on the whole file at `at`, else the one in hand. */
  commentFile(at = this.file): void {
    this.write(at, null);
  }

  /** A comment on the whole change. */
  commentChange(): void {
    this.write(null, null);
  }

  private write(file: number | null, row: number | null): void {
    if (!this.review) return;
    const on = file === null ? null : this.files[file];
    if (file !== null && !on) return;
    const diff = (file !== null && this.diffOf(file)) || this.review.diff;
    const anchor = anchorOf(diff, on, row);
    const where = anchor.location;
    const sha = on && this.commits.shaOf(on);
    const inCommit = sha ? ` in ${sha.slice(0, 7)}` : "";
    const label = where === null ? "the whole change" : where.line === null ? where.path : `${whereOf(where)} of ${where.path}`;
    // A line is another one in another commit, a removed one in the other range too.
    this.openBox({ key: where ? `${where.path}:${where.old || sha ? `${anchor.at}-` : ""}${where.line ?? ""}` : "", label: `Comment on ${label}${inCommit}`, anchor });
  }

  reply(thread: Thread): void {
    this.openBox({ key: `reply:${thread.key}`, label: "Reply", reply: thread.key });
  }

  /** The box of a reply to `thread`, when it is open. */
  replyBox(thread: Thread): Box | null {
    return this.box && "reply" in this.box && this.box.reply === thread.key ? this.box : null;
  }

  private openBox(box: Box): void {
    this.box = { ...box, key: [this.deps.space(), this.selected, box.key].join("\n") };
  }

  get draft(): string {
    return (this.box && this.drafts[this.box.key]) ?? "";
  }
  set draft(text: string) {
    if (this.box) this.drafts[this.box.key] = text;
  }

  /** <esc> in the box: closes it, keeping what was typed for when it opens again. */
  closeBox(): void {
    if (!isBlank(this.draft)) this.deps.notice("Your comment isn't saved yet: it is kept here, for when you open that box again");
    this.box = null;
  }

  /** Saves the box's comment or reply. It stays open, its text too, when that fails. */
  async save(): Promise<void> {
    const box = this.box;
    const text = this.draft;
    if (!box || this.saving || isBlank(text)) return;
    this.saving = true;
    const place = this.boxPlace;
    const done = await ("anchor" in box
      ? this.edit(() => ({ kind: "comment", ...box.anchor, text }))
      : this.change({ key: box.reply }, (id) => ({ kind: "reply", id, text })));
    this.saving = false;
    if (!done) return;
    delete this.drafts[box.key];
    if ("anchor" in box && this.commits.on) void this.follow();
    if (this.box?.key === box.key) this.box = null;
    if (place && !this.box) this.hunks.commented(place);
  }

  /** Reads again what goes by the review's Page and git both: the tour, and where comments made on one commit are in By file. The rest stays as it shows. */
  private async follow(): Promise<void> {
    const [space, path, review] = [this.deps.space(), this.selected, this.review];
    if (!space || !path || !review) return;
    try {
      const { anchors, diff, tour, page } = await api.codeReview(space, path, this.whole);
      const same = diff.base === review.diff.base && diff.head === review.diff.head;
      if (this.review !== review || !same) return;
      this.review = { ...review, anchors, tour, page };
      if (page.tour_mark !== review.page.tour_mark) this.tour.changed(!review.tour);
    } catch (e) {
      this.deps.report(message(e));
    }
  }

  /** Ticks a thread, or opens it again. */
  async resolve(thread: Thread, resolved: boolean): Promise<void> {
    await this.change(thread, (id) => ({ kind: "resolve", id, resolved }));
  }

  /** Makes an edit to a thread's comment, by the id it has by then. */
  change(thread: Pick<Thread, "key">, edit: (id: string) => ReviewEdit): Promise<boolean> {
    return this.edit(() => {
      const now = this.threads.find((t) => t.key === thread.key);
      return now ? edit(now.comment.id) : null;
    });
  }

  /** `v`: ticks the file at `at` (else the one in hand) as viewed, which folds it, or unticks it. */
  async toggleViewed(at = this.file): Promise<void> {
    const file = this.files[at];
    const head = this.review?.diff.head;
    if (!file || !head) return;
    if (this.commits.on) return this.deps.notice("Files are ticked as viewed in By file, where each shows all that changed in it");
    const done = await this.edit(() => ({ kind: "viewed", path: file.path, viewed: !this.isViewed(file), at: head }));
    if (done) delete this.folds[this.keyOf(file)];
  }

  /** When the edits asked for so far are done. */
  async settled(): Promise<void> {
    await this.edits;
  }

  /** Changes the review's Page after the edits before it (`what` is asked for then); whether it did. */
  private edit(what: () => ReviewEdit | null): Promise<boolean> {
    const [space, path] = [this.deps.space(), this.selected];
    const run = async () => {
      if (!space || !path || this.selected !== path) return false;
      const edit = what();
      if (!edit) {
        this.deps.report("That comment isn't there any more");
        return false;
      }
      this.edited++;
      try {
        const page = await api.editCodeReview(space, path, edit);
        if (this.selected === path) this.page = page;
        return true;
      } catch (e) {
        this.deps.report(message(e));
        return false;
      } finally {
        this.edited++;
      }
    };
    const done = this.edits.then(run);
    this.edits = done;
    return done;
  }
}
