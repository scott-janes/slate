// REVIEW's keys, gitsigns style: `]c` `[c` walk hunks, `ga` accepts the hunk,
// `gr` reverts it, `gA` accepts the file, `]g` `[g` the next or previous
// Page; on a ticket in review, `gm` marks it done; in Conflict Compare, `gR`
// reloads from disk and `gK` keeps your edits. Two-key sequences, so `]` `[` `g` wait for the next key. One table
// runs the keys and renders the hints (the float and the footers).

export type ReviewAction =
  | "next-hunk"
  | "prev-hunk"
  | "accept-hunk"
  | "revert-hunk"
  | "accept-file"
  | "revert-file"
  | "accept-all"
  | "next-file"
  | "prev-file"
  | "open"
  | "back"
  | "restore"
  | "push"
  | "sync"
  | "mark-done"
  | "conflict-reload"
  | "conflict-keep";

export interface ReviewKey<A extends string = ReviewAction> {
  keys: string;
  action: A;
  label: string;
}

/** The diff's keys; the float shows them. */
export const HUNK_KEYS: ReviewKey[] = [
  { keys: "]c", action: "next-hunk", label: "next" },
  { keys: "[c", action: "prev-hunk", label: "prev" },
  { keys: "ga", action: "accept-hunk", label: "accept" },
  { keys: "gr", action: "revert-hunk", label: "revert" },
  { keys: "gA", action: "accept-file", label: "accept file" },
];

/** The diff's other keys (Help lists them). */
export const VIEW_KEYS: ReviewKey[] = [
  ...HUNK_KEYS,
  { keys: "]g", action: "next-file", label: "next file" },
  { keys: "[g", action: "prev-file", label: "prev file" },
  { keys: "R", action: "restore", label: "restore" },
  { keys: "Escape", action: "back", label: "back" },
  { keys: "gm", action: "mark-done", label: "mark done" },
  { keys: "gR", action: "conflict-reload", label: "reload from disk" },
  { keys: "gK", action: "conflict-keep", label: "keep my edits" },
];

/** The sidebar's Changed list: on the focused Page. */
export const CHANGED_KEYS: ReviewKey[] = [
  { keys: "Enter", action: "open", label: "diff" },
  { keys: "ga", action: "accept-file", label: "accept" },
  { keys: "gr", action: "revert-file", label: "revert" },
  { keys: "A", action: "accept-all", label: "accept all" },
  { keys: "]g", action: "next-file", label: "next file" },
];

/** The sidebar's History list. */
export const HISTORY_KEYS: ReviewKey[] = [
  { keys: "Enter", action: "open", label: "show commit" },
  { keys: "R", action: "restore", label: "restore" },
  { keys: "P", action: "push", label: "push" },
  { keys: "S", action: "sync", label: "sync" },
];

const SHOWN: Record<string, string> = { Enter: "<cr>", Escape: "<esc>" };

/** [keys, label] for hints. */
export const hintsOf = (table: ReviewKey<string>[]): [string, string][] => table.map((k) => [SHOWN[k.keys] ?? k.keys, k.label]);

/**
 * Runs REVIEW keys (the diff's, a sidebar list's, the Code view's) over `table`: a prefix (`]` `[` `g`) waits for its
 * second key. `run` returns false when the action isn't taken.
 */
export function reviewKeys<A extends string>(table: () => ReviewKey<A>[], run: (action: A) => boolean | void) {
  let pending: string | null = null;
  return (e: KeyboardEvent): boolean => {
    if (e.metaKey || e.ctrlKey || e.altKey) {
      pending = null;
      return false;
    }
    const keys = table();
    if (pending) {
      const seq = pending + e.key;
      pending = null;
      const hit = keys.find((k) => k.keys === seq);
      if (hit) run(hit.action);
      return true;
    }
    const exact = keys.find((k) => k.keys === e.key);
    if (exact) return run(exact.action) !== false;
    if (keys.some((k) => k.keys.length === 2 && k.keys[0] === e.key)) {
      pending = e.key;
      return true;
    }
    return false;
  };
}
