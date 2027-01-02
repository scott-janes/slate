// Hunks, the style of a code review that shows one change at a time: the
// changes of what is shown in the order to read them (`order.ts`; by commit,
// commit by commit), the one in hand, which is the store's file and hunk, and
// what the user said of each: fine, skipped, or a comment. Past the last one is
// the summary. Fine and skipped are kept for the review's last commit until the
// window closes, and never written to the Page: another commit starts afresh.
// A file with nothing to show is one change too, so that it is seen.
import type { CodeFile } from "../../api";
import type { CodeDeps, CodeStore } from "./codeStore.svelte";
import type { Part } from "./commits.svelte";
import { readingOrder } from "./order";
import { type Segment, aroundHunk, hunkNear, lineAt, pairOf, partsOf, rowsOf, startsOf } from "./segments";
import type { Place, Thread } from "./threads";

/** How many more lines `e` shows on each side. */
const MORE = 10;

export type Verdict = "fine" | "skipped";
/** What became of a change: a comment that goes to the agent counts before a verdict. */
export type State = Verdict | "commented" | "unseen";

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

/** What `CodeRows` draws of a file: the lines around one change. */
export interface Around {
  hunk: number;
  /** The inline rows `from` up to `to`. */
  from: number;
  to: number;
  segments: Segment[];
}

/** What was said of the changes of a review, up to `head`. */
interface Kept {
  head: string;
  verdicts: Readonly<Record<string, Verdict>>;
  /** In the order they were given, each with the one before it. */
  given: readonly { key: string; before?: Verdict }[];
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

  /** Every change, in the order to read them (TICK-013: the tour's, when there is one). */
  readonly all = $derived.by((): Hunk[] => {
    const { commits, files } = this.code;
    const parts = commits.on ? (commits.parts ?? []).map((p) => ({ from: p.from, files: p.diff?.files ?? [] })) : [{ from: 0, files }];
    return parts.flatMap((part) =>
      readingOrder(part.files.map((f) => f.path)).flatMap((i) => hunksOf(part.files[i], part.from + i, this.code.keyOf(part.files[i]))),
    );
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
    return kept?.head === head ? kept : { head, verdicts: {}, given: [] };
  });
  readonly states = $derived(
    this.all.map((h, i): State => (this.said.get(i)?.some((t) => t.comment.for_agent) ? "commented" : (this.judged.verdicts[h.key] ?? "unseen"))),
  );
  /** What shows of the file in hand. */
  readonly around = $derived.by((): Around | null => {
    const hunk = this.now?.hunk ?? null;
    if (!this.now || hunk === null) return null;
    const { code } = this;
    const file = code.files[this.now.file];
    const [from, to] = aroundHunk(file, hunk, this.more[this.now.key] ?? 0);
    const drawn = (row: number) => (code.split ? pairOf(file, row) : row);
    const box = code.boxRow(this.now.file);
    const marks = [...code.saidOn(this.now.file).rows.keys(), ...(box === null ? [] : [box])].filter((row) => from <= row && row < to);
    const segments = partsOf(drawn(from), drawn(to), marks.map(drawn).sort((a, b) => a - b));
    return { hunk, from, to, segments };
  });
  /** What is said on the file in hand, or near this change on a line that doesn't show: under it, saying which line. */
  readonly aside = $derived.by((): Thread[] => {
    if (!this.now) return [];
    const far = (this.said.get(this.at) ?? []).filter((t) => t.row !== null && !this.shows(t)).map((t) => ({ ...t, row: null }));
    return [...this.code.saidOn(this.now.file).head, ...far];
  });

  constructor(
    private code: CodeStore,
    private deps: CodeDeps,
  ) {}

  private get page(): string {
    return [this.deps.space(), this.code.selected].join("\n");
  }

  /** The file the review starts at. */
  get first(): number {
    return this.code.styles.hunks ? (this.all[0]?.file ?? 0) : 0;
  }

  /** For the status bar: 3 of 12. */
  get position(): [number, number] | null {
    return this.now ? [this.at + 1, this.all.length] : null;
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

  /** What is on the whole change shows: in the summary, and while a box on it is open. */
  get changeShows(): boolean {
    return this.done || !this.now || this.boxPlace()?.file === null;
  }

  private boxPlace(): Place | null {
    const { box, boxPlace, threads } = this.code;
    return box && "reply" in box ? (threads.find((t) => t.key === box.reply) ?? null) : boxPlace;
  }

  /** Whether `place`, of the file in hand, is among the lines shown. */
  private shows({ row }: Place): boolean {
    return !!this.around && row !== null && this.around.from <= row && row < this.around.to;
  }

  /** The store took another line, hunk or file in hand. */
  moved(): void {
    const { code } = this;
    this.done = false;
    if (!code.styles.hunks || !this.now) return;
    if (this.around && !this.shows(code)) code.row = startsOf(code.files[code.file])[this.around.hunk];
    this.leaveBox();
  }

  /** A box that doesn't show any more closes, its text kept. */
  private leaveBox(): void {
    const place = this.boxPlace();
    if (!this.code.box || place?.file === null) return;
    const here = !this.done && place?.file === this.code.file;
    if (!here || (place.row !== null && !this.shows(place) && this.hunkOf(place) !== this.now?.hunk)) this.code.closeBox();
  }

  private take(to: Hunk): void {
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
    this.keep({ ...verdicts, [key]: verdict }, [...given, { key, before: verdicts[key] }]);
    this.goOn();
  }

  private keep(verdicts: Kept["verdicts"], given: Kept["given"]): void {
    this.kept = { ...this.kept, [this.page]: { head: this.judged.head, verdicts, given } };
  }

  /** `u`: takes back the last verdict on a change shown here, and returns to it. Comments are on the Page: they stay. */
  undo(): void {
    const { verdicts, given } = this.judged;
    const last = given.filter((g) => this.all.some((h) => h.key === g.key)).at(-1);
    if (!last) return this.deps.notice("Nothing to undo: it takes back Fine and Skip, and a comment is resolved instead");
    const { [last.key]: _, ...others } = verdicts;
    this.keep(last.before ? { ...others, [last.key]: last.before } : others, given.filter((g) => g !== last));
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

  /** `j` / `k`: the next or previous line shown. */
  moveLine(by: 1 | -1): void {
    const { row } = this.code;
    const around = this.around;
    if (this.done || !around || row === null || !this.shows({ file: null, row: row + by })) return;
    this.code.goToLine(this.code.file, row + by, around.hunk);
  }

  /** What changed was read again. */
  reset(): void {
    this.more = {};
    this.only = null;
  }
}
