// The styles of the code review that is open: three ways to look at the same
// change, with the same comments, viewed ticks, range and hunk in hand. Diff
// (`CodeReview.svelte`) has the files, each with its diff; Hunks
// (`HunksView.svelte`) one change at a time, Tour (`TourView.svelte`) the steps
// its build wrote; with none, Hunks stands in for it. When another model writes
// them (`tourWriter.svelte.ts`), a review with none yet still opens in Hunks,
// but the Tour can be gone to: it is where one is asked for. `SPC g v` goes
// to the next one, `1` `2` `3` to one of them, and which one a review opens in
// is a setting (`[code_review]`, `open_in` and, for a big change, `large`).
import type { ReviewStyle } from "../../api";
import type { CodeDeps, CodeStore } from "./codeStore.svelte";
import { hunkNear } from "./segments";

const NO_TOUR = "This change has no tour: here it is in Hunks";

export const STYLES: { id: ReviewStyle; label: string; title: string }[] = [
  { id: "diff", label: "Diff", title: "The files, each with its diff" },
  { id: "hunks", label: "Hunks", title: "One change at a time" },
  { id: "tour", label: "Tour", title: "Step by step, as its agent explains it" },
];

export class Styles {
  on = $state<ReviewStyle>("diff");
  /** The review that opens hasn't been read yet. */
  private opening = true;

  constructor(
    private code: CodeStore,
    private deps: CodeDeps,
  ) {}

  get hunks(): boolean {
    return this.on === "hunks";
  }

  get diff(): boolean {
    return this.on === "diff";
  }

  get tour(): boolean {
    return this.on === "tour";
  }

  /** Another code review opens. */
  reset(): void {
    this.opening = true;
  }

  /** It was read, or read again: takes the style it opens in, or stays in this one. */
  opened(): void {
    const files = this.code.review?.diff.files ?? [];
    const lines = files.reduce((n, f) => n + f.added + f.removed, 0);
    if (this.opening) this.on = lines > (this.deps.tourOver() ?? Infinity) ? "tour" : this.deps.opensIn();
    this.opening = false;
    const { tour, writer, commits } = this.code;
    const failed = writer.tell();
    if (!this.tour) return;
    if (tour.there && !failed) commits.byFile();
    else if (failed || writer.writing) this.on = "hunks";
    else this.on = this.noTour();
  }

  private noTour(): ReviewStyle {
    this.deps.notice(NO_TOUR);
    return "hunks";
  }

  /** There is one, or a button that has it written. */
  private get hasTour(): boolean {
    return this.code.tour.there || this.code.writer.on;
  }

  /** `1` `2` `3`: the user chose one, which is then the last used. */
  choose(style: ReviewStyle): void {
    const to = style === "tour" && !this.hasTour ? this.noTour() : style;
    this.show(to);
    this.deps.styleUsed(to);
  }

  /** `SPC g v` */
  next(): void {
    const open = STYLES.filter((s) => s.id !== "tour" || this.hasTour).map((s) => s.id);
    this.choose(open[(open.indexOf(this.on) + 1) % open.length]);
  }

  /** Shows the hunk in hand in another style. */
  show(style: ReviewStyle): void {
    const { code } = this;
    if (style === this.on) return;
    if (this.tour) code.tour.leave();
    if (style === "tour") code.commits.byFile();
    this.on = style;
    code.definitions.reset();
    const file = code.files[code.file];
    if (!file) return;
    if (style === "diff") return code.arrive(code.file, code.row);
    if (code.row !== null) code.hunk = hunkNear(file, code.row);
    code.hunks.moved();
    code.move = { to: "hunk" };
  }
}
