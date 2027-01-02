// The Code view's keys: `]c` `[c` walk the hunks over every file, `]f` `[f`
// the files, `j` `k` (and the arrows) the lines; `c` comments on the line in
// hand, `C` on its file, `v` ticks the file as viewed, `gk` `gx`
// keep and dismiss check's finding there, `1` `2` `3` go to a style (`SPC g v`
// to the next), `gw`
// shows what is new since the last review or the whole change, `gc` the
// files or the commits, `gd` the definition of the symbol in hand, `gA`
// approves it all, `gR` asks the agent for changes, <esc> goes back to REVIEW's Pages. Buttons and rows do the same; `reviewKeys` (`../keys.ts`)
// runs the keys. In Hunks they work too, over the changes in its order, with
// some of its own (`HUNKS_KEYS`); in the Tour `j` `k` go from step to step, and
// the arrows alone over the lines (`TOUR_KEYS`).
import type { KeyBinding } from "../../keymap";
import type { ReviewKey } from "../keys";

export type CodeAction =
  | "next-hunk"
  | "prev-hunk"
  | "next-file"
  | "prev-file"
  | "next-line"
  | "prev-line"
  | "comment"
  | "comment-file"
  | "viewed"
  | "keep"
  | "dismiss"
  | "range"
  | "by-commit"
  | "definition"
  | "approve"
  | "request-changes"
  | "style-diff"
  | "style-hunks"
  | "style-tour"
  | "back";

export type HunksAction = "fine" | "nit" | "skip" | "undo" | "more-context" | "in-diff";

export type TourAction = "next-step" | "prev-step";

export const CODE_KEYS: ReviewKey<CodeAction>[] = [
  { keys: "]c", action: "next-hunk", label: "next hunk" },
  { keys: "[c", action: "prev-hunk", label: "previous hunk" },
  { keys: "]f", action: "next-file", label: "next file" },
  { keys: "[f", action: "prev-file", label: "previous file" },
  { keys: "j", action: "next-line", label: "next line" },
  { keys: "k", action: "prev-line", label: "previous line" },
  { keys: "c", action: "comment", label: "comment on the line" },
  { keys: "C", action: "comment-file", label: "comment on the file" },
  { keys: "v", action: "viewed", label: "viewed" },
  { keys: "gk", action: "keep", label: "keep check's finding" },
  { keys: "gx", action: "dismiss", label: "dismiss check's finding" },
  { keys: "gw", action: "range", label: "since my last review, or whole" },
  { keys: "gc", action: "by-commit", label: "by file, or by commit" },
  { keys: "gd", action: "definition", label: "go to definition" },
  { keys: "gA", action: "approve", label: "approve" },
  { keys: "gR", action: "request-changes", label: "request changes" },
  { keys: "1", action: "style-diff", label: "Diff" },
  { keys: "2", action: "style-hunks", label: "Hunks" },
  { keys: "3", action: "style-tour", label: "Tour" },
  { keys: "Escape", action: "back", label: "back to the Pages" },
];

/** Those of Hunks alone (`HunksView.svelte`), beside all the others. */
export const HUNKS_KEYS: ReviewKey<HunksAction>[] = [
  { keys: "a", action: "fine", label: "fine, and on to the next hunk" },
  { keys: "n", action: "nit", label: "nit on the line" },
  { keys: "s", action: "skip", label: "skip, and on to the next hunk" },
  { keys: "u", action: "undo", label: "undo the last fine or skip" },
  { keys: "e", action: "more-context", label: "more lines around the hunk" },
  { keys: "f", action: "in-diff", label: "this hunk in Diff" },
];

/** The Tour's (`TourView.svelte`): steps where the other styles have lines. */
export const TOUR_KEYS: ReviewKey<TourAction>[] = [
  { keys: "j", action: "next-step", label: "next step" },
  { keys: "k", action: "prev-step", label: "previous step" },
];

/** All that work in the Tour. */
export const IN_TOUR = [...TOUR_KEYS, ...CODE_KEYS.filter((k) => k.action !== "next-line" && k.action !== "prev-line"), ...HUNKS_KEYS.filter((k) => k.action === "nit")];

/** Those that work in a file a definition is in (`FileView.svelte`), over the review: `gd` goes on, <esc> back. */
export const FILE_KEYS = CODE_KEYS.filter((k) => k.action === "definition" || k.action === "back");

/** Approve's question, when open comments hold it up (`Approve.svelte`). */
export const APPROVE_KEYS: KeyBinding<"approve" | "cancel">[] = [
  { keys: ["y"], action: "approve", label: "approve anyway" },
  { keys: ["Escape", "n"], action: "cancel", label: "cancel", show: "<esc>" },
];

/** `j` `k` in a file a definition is in: no line is in hand there, so they scroll it, as the arrows do. */
export const FILE_SCROLL: Record<string, 1 | -1> = { j: 1, k: -1 };

/** Keys that stand for another, by `KeyboardEvent.key`. */
export const LINE_ARROWS: Record<string, 1 | -1> = { ArrowDown: 1, ArrowUp: -1 };
