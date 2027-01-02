// The styles of the code review that is open: three ways to look at the same
// change, with the same comments, viewed ticks, range and hunk in hand. Diff
// (`CodeReview.svelte`) has the files, each with its diff; Hunks
// (`HunksView.svelte`) one change at a time; Tour is to come. `SPC g v` goes
// to the next one, `1` `2` `3` to one of them, and which one a review opens in
// is a setting (`[code_review]`, `open_in`).
import type { ReviewStyle } from "../../api";
import type { CodeDeps, CodeStore } from "./codeStore.svelte";
import { hunkNear } from "./segments";

/** Why there is no Tour. */
const NO_TOUR = "Tour, where the agent walks you through the change, comes in a later version of slate";

export const STYLES: { id: ReviewStyle | "tour"; label: string; title: string; off?: boolean }[] = [
  { id: "diff", label: "Diff", title: "The files, each with its diff" },
  { id: "hunks", label: "Hunks", title: "One change at a time" },
  { id: "tour", label: "Tour", title: NO_TOUR, off: true },
];

export class Styles {
  on = $state<ReviewStyle>("diff");

  constructor(
    private code: CodeStore,
    private deps: CodeDeps,
  ) {}

  get hunks(): boolean {
    return this.on === "hunks";
  }

  /** Another code review opens. */
  reset(): void {
    this.on = this.deps.opensIn();
  }

  /** `1` `2` `3`: the user chose one, which is then the last used. */
  choose(style: ReviewStyle | "tour"): void {
    if (style === "tour") return this.deps.notice(NO_TOUR);
    this.show(style);
    this.deps.styleUsed(style);
  }

  /** `SPC g v` */
  next(): void {
    const open = STYLES.filter((s) => !s.off).map((s) => s.id);
    this.choose(open[(open.indexOf(this.on) + 1) % open.length]);
  }

  /** Shows the hunk in hand in another style. */
  show(style: ReviewStyle): void {
    const { code } = this;
    if (style === this.on) return;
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
