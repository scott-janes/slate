// The Tour, the style of a code review that follows the steps its build wrote
// (`## Tour` on the review's Page): one at a time, each with the changes it is
// about, which slate-core found in the change shown (`code_review/tour.rs`).
// After them come the changes no step has, so none goes unseen, and then the
// summary Hunks ends with. Only what is new since the last review shown, a step
// with none of that is passed over, and is there when it is asked for. A
// change gone over here counts as looked at in Hunks, which follows the order
// of the steps too.
import type { TourStep } from "../../api";
import type { CodeStore } from "./codeStore.svelte";
import type { Hunk } from "./hunks.svelte";

/** A step, or (`step` null) the changes that are in none. */
export interface Stop {
  step: TourStep | null;
  hunks: Hunk[];
}

export class Tour {
  /** The stop that shows. */
  at = $state(0);

  /** Empty with no tour, and by commit: it is about the whole change. */
  readonly stops = $derived.by((): Stop[] => {
    const { review, commits, files, hunks } = this.code;
    if (!review?.tour || commits.on) return [];
    const by = new Map(hunks.usual.map((h) => [`${files[h.file].path}\0${h.hunk}`, h]));
    const stops: Stop[] = review.tour.steps.map((step) => ({ step, hunks: step.hunks.flatMap((h) => by.get(`${h.path}\0${h.hunk}`) ?? []) }));
    const told = new Set(stops.flatMap((s) => s.hunks));
    const rest = hunks.usual.filter((h) => !told.has(h));
    return rest.length ? [...stops, { step: null, hunks: rest }] : stops;
  });
  readonly stop = $derived<Stop | null>(this.stops[Math.min(this.at, this.stops.length - 1)] ?? null);

  constructor(private code: CodeStore) {}

  /** Its build wrote one. */
  get there(): boolean {
    return !!this.code.review?.tour;
  }

  /** How many steps it has, the changes in none aside. */
  get steps(): number {
    return this.code.review?.tour?.steps.length ?? 0;
  }

  /** The step a change is first in, for Hunks. */
  of(hunk: Hunk): string | null {
    const at = this.stops.findIndex((s) => s.step && s.hunks.includes(hunk));
    return at < 0 ? null : `Step ${at + 1}: ${this.stops[at].step!.title}`;
  }

  /** Nothing is new in it since the last review. */
  quiet({ step, hunks }: Stop): boolean {
    return this.code.round.onlyNew && !hunks.length && !!step?.refs.every((r) => r.state === "here");
  }

  /** It was written, or written again, while the review is open: what is in hand stays so. `first`: there was none. */
  changed(first: boolean): void {
    const { styles, hunks } = this.code;
    if (!styles.tour || hunks.done) return;
    if (first) this.start();
    else if (hunks.now) this.follow(hunks.now);
  }

  /** The review begins. */
  start(): void {
    this.at = Math.max(0, this.stops.findIndex((s) => !this.quiet(s)));
    const first = this.stop?.hunks[0];
    if (first) this.code.take(first.file, first.hunk ?? 0);
  }

  /** The change in hand is another one: to the first stop that has it, unless this one does. */
  follow(hunk: Hunk): void {
    if (this.stop?.hunks.includes(hunk)) return;
    this.at = Math.max(0, this.stops.findIndex((s) => s.hunks.includes(hunk)));
  }

  /** Going on from a stop, its changes were looked at. */
  leave(): void {
    if (this.stop) this.code.hunks.saw(this.stop.hunks);
  }

  /** `j` / `k`: the next or previous step, and past the last one the summary. */
  step(by: 1 | -1): void {
    const { hunks } = this.code;
    if (!this.stop) return;
    if (hunks.done) return by === -1 ? this.goTo(this.at) : undefined;
    let to = this.at + by;
    while (this.stops[to] && this.quiet(this.stops[to])) to += by;
    if (this.stops[to]) this.goTo(to);
    else if (by === 1) hunks.finish();
  }

  /** Shows a stop from its top, its first change in hand. */
  goTo(at: number): void {
    const { hunks } = this.code;
    if (!hunks.done) this.leave();
    this.at = at;
    hunks.done = false;
    const first = this.stop?.hunks[0];
    if (first) hunks.take(first);
    else hunks.leaveBox();
    this.code.move = { to: "top" };
  }

  /** `]c` / `[c`: the next or previous change of the step. */
  stepHunk(by: 1 | -1): void {
    const { now, done } = this.code.hunks;
    const all = this.stop?.hunks ?? [];
    const to = now && all.includes(now) ? all[all.indexOf(now) + by] : all[0];
    if (to && !done) this.code.hunks.take(to);
  }

  /** `]f` / `[f`: the first change of its next or previous file. */
  stepFile(by: 1 | -1): void {
    const { groups, done } = this.code.hunks;
    const to = groups[groups.findIndex((g) => g.file === this.code.file) + by];
    if (to && !done) this.code.hunks.take(to.hunks[0]);
  }
}
