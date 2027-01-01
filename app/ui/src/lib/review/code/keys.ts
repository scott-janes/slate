// The Code view's keys: `]c` `[c` walk the hunks over every file, `]f` `[f`
// the files, `j` `k` (and the arrows) the lines; `c` comments on the line in
// hand, `C` on its file, `v` ticks the file as viewed, <esc> goes back to
// REVIEW's Pages. Buttons and rows do the same; `reviewKeys` (`../keys.ts`)
// runs the keys.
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
  | "back";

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
  { keys: "Escape", action: "back", label: "back to the Pages" },
];

/** Keys that stand for another, by `KeyboardEvent.key`. */
export const LINE_ARROWS: Record<string, 1 | -1> = { ArrowDown: 1, ArrowUp: -1 };
