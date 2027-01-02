// Hunks, the style of a code review that shows one change at a time: the
// changes of what is shown in the order to read them (`order.ts`; by commit,
// commit by commit), the one in hand, which is the store's file and hunk, and
// what the user said of each: fine, skipped, or a comment. Past the last one is
// the summary. Fine and skipped are kept for the review's last commit until the
// window closes, and never written to the Page: another commit starts afresh.
// A file with nothing to show is one change too, so that it is seen. The Tour
// shows the changes of a step at once: what shows of each file is worked out
// here for both (`groups`), and the one in hand, the verdicts and the summary
// are the same.
import type { CodeFile } from "../../api";
import type { CodeDeps, CodeStore } from "./codeStore.svelte";
import type { Part } from "./commits.svelte";
import { readingOrder } from "./order";
import { type Segment, aroundHunk, hunkNear, lineAt, pairOf, partsOf, rowsOf, startsOf } from "./segments";
import type { Place, Thread } from "./threads";

/** How many more lines `e` shows on each side. */
const MORE = 10;

export type Verdict = "fine" | "skipped";
/** What became of a change: a comment that goes to the agent counts before a verdict, and that before having `seen` it in the Tour. */
export type State = Verdict | "commented" | "seen" | "unseen";

/** A change to look at. */
export interface Hunk {
  /** Its file, and its place in that; null: the file has no lines to show. */
  file: number;
  hunk: number | null;
  /** "src/login.ts, line 12" */
  where: string;
  line: string | null;
  /** The same in every range that shows it. */
  key: string;
}

/** What `CodeRows` draws of a file: the lines around a change, or around some so near each other that these meet. */
export interface Around {
  /** The first of them. */
  hunk: number;
  /** The inline rows `from` up to `to`. */
  from: number;
  to: number;
  segments: Segment[];
}

/** The changes of one file that show together. */
export interface Group {
  file: number;
  hunks: Hunk[];
  /** None: the file has no lines to show. */
  blocks: Around[];
  /** What is said on the file, or near these changes on a line that doesn't show. */
  aside: Thread[];
}

/** What was said of the changes of a review, up to `head`. */
interface Kept {
  head: string;
  verdicts: Readonly<Record<string, Verdict>>;
  /** In the order they were given, each with the one before it. */
  given: readonly { key: string; before?: Verdict }[];
  /** Those of the Tour's steps gone over. */
  seen: ReadonlySet<string>;
}

function hunksOf(file: CodeFile, at: number, fileKey: string): Hunk[] {
  if (file.no_text || !file.hunks.length) return [{ file: at, hunk: null, where: file.path, line: null, key: fileKey }];
  const starts = startsOf(file);
  return file.hunks.map((h, hunk) => {
    const line = h.new.length ? `line ${h.new_start + 1}` : `removed line ${lineAt(file, starts[hunk])!.n}`;
    // A range is up to the same commit as every other, so its lines have the same numbers there.
    return { file: at, hunk, where: `${file.path}, ${line}`, line, key: [file.path, h.new_start, h.old.join("\n"), h.new.join("\n")].join("\0") };
  });
}

export class Hunks {
  /** Past the last change: the summary shows. */
  done = $state(false);
  /** How many lines more than the usual few show around a change, by its key. */
  private more = $state.raw<Record<string, number>>({});
  /** By Space and Page. */
  private kept = $state.raw<Record<string, Kept>>({});
  /** Going back to those only. */
  private only: State | null = null;

  /** Every change: the source, the tests, the docs. */
  readonly usual = $derived.by((): Hunk[] => {
    const { commits, files } = this.code;
    const parts = commits.on ? (commits.parts ?? []).map((p) => ({ from: p.from, files: p.diff?.files ?? [] })) : [{ from: 0, files }];
    return parts.flatMap((part) =>
      readingOrder(part.files.map((f) => f.path)).flatMap((i) => hunksOf(part.files[i], part.from + i, this.code.keyOf(part.files[i]))),
    );
  });
  /** In the order to read them: the tour's, when there is one. */
  readonly all = $derived.by((): Hunk[] => {
    const { stops } = this.code.tour;
    return stops.length ? [...new Set(stops.flatMap((s) => s.hunks))] : this.usual;
  });
  readonly at = $derived(this.all.findIndex((h) => h.file === this.code.file && (h.hunk === null || h.hunk === this.code.hunk)));
  /** The one in hand. */
  readonly now = $derived<Hunk | null>(this.all[this.at] ?? null);
  /** The comments on each, by its place in `all`. */
  private said = $derived.by(() => {
    const places = new Map(this.all.map((h, i) => [`${h.file}:${h.hunk}`, i]));
    const said = new Map<number, Thread[]>();
    for (const t of this.code.threads) {
      const at = places.get(`${t.file}:${this.hunkOf(t)}`);
      if (at !== undefined) said.set(at, [...(said.get(at) ?? []), t]);
    }
    return said;
  });
  private judged = $derived.by((): Kept => {
    const head = this.code.review?.diff.head ?? "";
    const kept = this.kept[this.page];
    return kept?.head === head ? kept : { head, verdicts: {}, given: [], seen: new Set() };
  });
  readonly states = $derived(
    this.all.map((h, i): State => (this.said.get(i)?.some((t) => t.comment.for_agent) ? "commented" : (this.judged.verdicts[h.key] ?? (this.judged.seen.has(h.key) ? "seen" : "unseen")))),
  );
  /** The changes that show at once: the one in hand, or a step's. */
  readonly shown = $derived.by((): Hunk[] => (this.code.styles.tour ? (this.code.tour.stop?.hunks ?? []) : this.now ? [this.now] : []));
  /** What shows of each of their files. */
  readonly groups = $derived.by((): Group[] => {
    const files = new Map<number, Hunk[]>();
    for (const h of this.shown) files.set(h.file, [...(files.get(h.file) ?? []), h]);
    return [...files].map(([file, hunks]) => this.group(file, hunks));
  });
  /** What shows around the change in hand, in Hunks. */
  private around = $derived(this.groups[0]?.blocks[0] ?? null);

  constructor(
    private code: CodeStore,
    private deps: CodeDeps,
  ) {}

  private group(at: number, hunks: Hunk[]): Group {
    const { code } = this;
    const file = code.files[at];
    const blocks: Omit<Around, "segments">[] = [];
    for (const { hunk, key } of hunks) {
      if (hunk === null) continue;
      const [from, to] = aroundHunk(file, hunk, this.more[key] ?? 0);
      const last = blocks.at(-1);
      if (!last || from > last.to) blocks.push({ hunk, from, to });
      else [last.from, last.to] = [Math.min(last.from, from), Math.max(last.to, to)];
    }
    const drawn = (row: number) => (code.split ? pairOf(file, row) : row);
    const box = code.boxRow(at);
    const marks = [...code.saidOn(at).rows.keys(), ...(box === null ? [] : [box])];
    const shows = (row: number | null) => row !== null && blocks.some((b) => b.from <= row && row < b.to);
    const far = hunks.flatMap((h) => this.said.get(this.all.indexOf(h)) ?? []).filter((t) => t.row !== null && !shows(t.row));
    return {
      file: at,
      hunks,
      blocks: blocks.map((b) => {
        const ends = marks.filter((row) => b.from <= row && row < b.to).map(drawn);
        return { ...b, segments: partsOf(drawn(b.from), drawn(b.to), ends.sort((x, y) => x - y)) };
      }),
      aside: [...code.saidOn(at).head, ...far.map((t) => ({ ...t, row: null }))],
    };
  }

  private get page(): string {
    return [this.deps.space(), this.code.selected].join("\n");
  }

  /** For the status bar: 3 of 12, in the Tour of the step. */
  get position(): [number, number] | null {
    const all = this.code.styles.tour ? this.shown : this.all;
    const at = this.now ? all.indexOf(this.now) : -1;
    return at < 0 ? null : [at + 1, all.length];
  }

  /** No change shows to say something of: the summary does, or a step with none. */
  get idle(): boolean {
    return this.done || (this.code.styles.tour && !this.shown.length);
  }

  /** How many open comments are on the change at `at`. */
  openOn(at: number): number {
    return (this.said.get(at) ?? []).filter((t) => !t.comment.resolved).length;
  }

  count(state: State): number {
    return this.states.filter((s) => s === state).length;
  }

  /** By commit, those not opened yet, so their changes aren't here. */
  get closed(): Part[] {
    return this.code.commits.on ? (this.code.commits.parts ?? []).filter((p) => !p.commit.merge && !p.diff) : [];
  }

  openCommit(): void {
    const [next] = this.closed;
    if (next) void this.code.commits.goTo(next.commit.sha);
  }

  /** All of the file in hand shows. */
  get whole(): boolean {
    const around = this.around;
    return !around || (around.from === 0 && around.to === rowsOf(this.code.files[this.code.file]));
  }

  /** Which change of its file a comment is on: on a line between two, the nearest. */
  private hunkOf({ file, row }: Place): number | null {
    return file === null || row === null ? null : hunkNear(this.code.files[file], row);
  }

  /** Which change a line is taken with: one that shows it, else the nearest. */
  hunkOn(file: number, row: number): number {
    const shown = this.shows({ file, row }) ? this.shown.flatMap((h) => (h.file === file && h.hunk !== null ? [h.hunk] : [])) : undefined;
    return hunkNear(this.code.files[file], row, shown);
  }

  /** What is on the whole change shows: in the summary, and while a box on it is open. */
  get changeShows(): boolean {
    return this.done || !this.now || this.boxPlace()?.file === null;
  }

  private boxPlace(): Place | null {
    const { box, boxPlace, threads } = this.code;
    return box && "reply" in box ? (threads.find((t) => t.key === box.reply) ?? null) : boxPlace;
  }

  /** Whether `place` is among the lines shown. */
  private shows({ file, row }: Place): boolean {
    return row !== null && this.groups.some((g) => g.file === file && g.blocks.some((b) => b.from <= row && row < b.to));
  }

  /** The store took another line, hunk or file in hand. */
  moved(): void {
    const { code } = this;
    this.done = false;
    if (code.styles.diff || !this.now) return;
    if (code.styles.tour) code.tour.follow(this.now);
    if (code.row !== null && !this.shows(code)) code.row = startsOf(code.files[code.file])[code.hunk];
    this.leaveBox();
  }

  /** A box that doesn't show any more closes, its text kept. */
  leaveBox(): void {
    const place = this.boxPlace();
    if (!this.code.box || place?.file === null) return;
    const here = this.done || !place ? [] : this.shown.filter((h) => h.file === place.file);
    if (!here.length || (place!.row !== null && !this.shows(place!) && !here.some((h) => h.hunk === this.hunkOf(place!)))) this.code.closeBox();
  }

  take(to: Hunk): void {
    this.code.take(to.file, to.hunk ?? 0);
    this.code.move = { to: "hunk" };
  }

  /** A click on the strip. */
  goTo(to: Hunk): void {
    this.only = null;
    this.take(to);
  }

  /** `]c` / `[c`: the next or previous change, and past the last one the summary. */
  step(by: 1 | -1): void {
    this.only = null;
    if (!this.done) return this.walk(by, () => this.step(by), (to) => this.take(to), () => by === 1 && this.finish());
    if (by === -1 && this.now) this.take(this.now);
  }

  /** `]f` / `[f`: the first change of the next or previous file. */
  stepFile(by: 1 | -1): void {
    this.only = null;
    const from = this.now?.file;
    this.walk(by, () => this.stepFile(by), (to) => this.take(this.all.find((h) => h.file === to.file)!), () => {}, (h) => h.file !== from);
  }

  /** Goes on from the change in hand to one that is `wanted`, else to the end. By commit, a commit on the way that isn't open is opened first, as in Diff. */
  private walk(by: 1 | -1, again: () => void, take: (to: Hunk) => void, end: () => void, wanted: (h: Hunk) => boolean = () => true): void {
    for (let at = this.at; ; at += by) {
      const sha = this.unread(at, by);
      if (sha) {
        const now = this.now?.key;
        void this.code.commits.open(sha).then((open) => {
          if (open && this.code.styles.hunks && this.now?.key === now) again();
        });
        return;
      }
      const next = this.all[at + by];
      if (!next) return end();
      if (wanted(next)) return take(next);
    }
  }

  /** The commit to open between the change at `at` and the one after it. */
  private unread(at: number, by: 1 | -1): string | null {
    const { commits } = this.code;
    if (!commits.on) return null;
    const [here, next] = [at, at + by].map((i) => this.all[i] && commits.partOf(this.all[i].file));
    if (here && here === next) return null;
    // Its files are in the order of the diff there.
    return commits.unread(here ? (by === 1 ? here.from + here.diff!.files.length - 1 : here.from) : -1, by);
  }

  /** The summary. */
  finish(): void {
    this.only = null;
    if (this.code.styles.tour) this.code.tour.leave();
    this.done = true;
    this.leaveBox();
  }

  /** From the summary back to the first change that is `state`; from there on to the next such one. */
  back(state: State): void {
    const at = this.states.indexOf(state);
    if (at < 0) return;
    this.take(this.all[at]);
    this.only = state;
  }

  private goOn(): void {
    const only = this.only;
    if (!only) return this.step(1);
    const next = this.all.find((_, i) => i > this.at && this.states[i] === only);
    if (next) this.take(next);
    else this.finish();
  }

  /** `a` / `s`: what the user says of the change in hand, and on to the next. */
  judge(verdict: Verdict): void {
    if (!this.now || this.done) return;
    const { key } = this.now;
    const { verdicts, given } = this.judged;
    this.keep({ verdicts: { ...verdicts, [key]: verdict }, given: [...given, { key, before: verdicts[key] }] });
    this.goOn();
  }

  private keep(now: Partial<Kept>): void {
    this.kept = { ...this.kept, [this.page]: { ...this.judged, ...now } };
  }

  /** The user went over these in the Tour. */
  saw(hunks: Hunk[]): void {
    this.keep({ seen: new Set([...this.judged.seen, ...hunks.map((h) => h.key)]) });
  }

  /** `u`: takes back the last verdict on a change shown here, and returns to it. Comments are on the Page: they stay. */
  undo(): void {
    const { verdicts, given } = this.judged;
    const last = given.filter((g) => this.all.some((h) => h.key === g.key)).at(-1);
    if (!last) return this.deps.notice("Nothing to undo: it takes back Fine and Skip, and a comment is resolved instead");
    const { [last.key]: _, ...others } = verdicts;
    this.keep({ verdicts: last.before ? { ...others, [last.key]: last.before } : others, given: given.filter((g) => g !== last) });
    this.goTo(this.all.find((h) => h.key === last.key)!);
  }

  /** A comment was saved at `place`: on the change in hand, that is what the user says of it. */
  commented(place: Place): void {
    if (!this.code.styles.hunks || this.done || !this.now || place.file !== this.now.file) return;
    if (place.row !== null || this.now.hunk === null) this.goOn();
  }

  /** `e`: more lines around the change in hand. */
  expand(): void {
    if (!this.now || this.done || this.whole) return;
    const { key } = this.now;
    this.more = { ...this.more, [key]: (this.more[key] ?? 0) + MORE };
    this.code.move = { to: "hunk" };
  }

  /** `j` / `k`, in the Tour the arrows alone: the next or previous line shown. */
  moveLine(by: 1 | -1): void {
    const { file, row } = this.code;
    if (this.done) return;
    const blocks = this.groups.flatMap((g) => g.blocks.map((b) => ({ ...b, file: g.file })));
    const at = blocks.findIndex((b) => row !== null && b.file === file && b.from <= row && row < b.to);
    const here = blocks[at];
    if (here && here.from <= row! + by && row! + by < here.to) return this.code.goToLine(file, row! + by);
    const next = blocks[here ? at + by : 0];
    if (next) this.code.goToLine(next.file, by === 1 || !here ? next.from : next.to - 1);
  }

  /** What changed was read again. */
  reset(): void {
    this.more = {};
    this.only = null;
  }
}
