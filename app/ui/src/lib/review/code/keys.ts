// The Code view's keys: `]c` `[c` walk the hunks over every file, `]f` `[f`
// the files, <esc> goes back to REVIEW's Pages. The header's buttons press
// them; `reviewKeys` (`../keys.ts`) runs them.
import type { ReviewKey } from "../keys";

export type CodeAction = "next-hunk" | "prev-hunk" | "next-file" | "prev-file" | "back";

export const CODE_KEYS: ReviewKey<CodeAction>[] = [
  { keys: "]c", action: "next-hunk", label: "next hunk" },
  { keys: "[c", action: "prev-hunk", label: "previous hunk" },
  { keys: "]f", action: "next-file", label: "next file" },
  { keys: "[f", action: "prev-file", label: "previous file" },
  { keys: "Escape", action: "back", label: "back to the Pages" },
];
