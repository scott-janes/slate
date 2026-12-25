// A view's keys as data: one table per view (the Board, TODAY, each
// sidebar) lists its bindings with the label its hints show. The view runs
// a key through `dispatchKey` with its handlers, and renders its hints
// from the same table, so the keys and their hints can't drift apart.

export interface KeyBinding<A extends string> {
  /** The `KeyboardEvent.key` values that run it (`Enter`, `>`, `j`, …). */
  keys: string[];
  action: A;
  /** What the hint calls it. */
  label: string;
  /** How the hint writes the keys: the keys joined with `/` (`<cr>` for Enter) by default. */
  show?: string;
  /** Left out of the hints (still runs). */
  hidden?: boolean;
  /** Runs with Ctrl held (`<c-…>`); other bindings run with no modifier. */
  ctrl?: boolean;
}

/** What each action does; false means "not taken" (the key goes on). */
export type KeyHandlers<A extends string> = Record<A, (e: KeyboardEvent) => boolean | void>;

const SHOWN: Record<string, string> = { Enter: "<cr>", Escape: "<esc>", " ": "<space>" };
/** A named key inside a chord: `<c-cr>`, never `<c-Enter>`. */
const CHORD: Record<string, string> = { Enter: "cr", Escape: "esc" };

/** How a binding's keys show in a hint. */
export const shownKeys = <A extends string>(b: KeyBinding<A>) =>
  b.show ?? b.keys.map((k) => (b.ctrl ? `<c-${CHORD[k] ?? k}>` : (SHOWN[k] ?? k))).join("/");

/** The keys of `action` in `table`, as hints write them (a button's key, from the table it runs from). */
export const keysOf = <A extends string>(table: readonly KeyBinding<A>[], action: A) => {
  const b = table.find((x) => x.action === action && !x.hidden);
  return b ? shownKeys(b) : "";
};

/**
 * Runs the binding for `e` with its handler (no ⌘ or Alt; Ctrl only for a
 * `ctrl` binding); true if one took the key.
 */
export function dispatchKey<A extends string>(
  table: readonly KeyBinding<A>[],
  handlers: KeyHandlers<A>,
  e: KeyboardEvent,
): boolean {
  if (e.metaKey || e.altKey) return false;
  const binding = table.find((b) => !!b.ctrl === e.ctrlKey && b.keys.includes(e.key));
  if (!binding) return false;
  return handlers[binding.action](e) !== false;
}

/** The table's hints, in order: [keys, label]. */
export function keyHints<A extends string>(table: readonly KeyBinding<A>[]): [string, string][] {
  return table.filter((b) => !b.hidden).map((b) => [shownKeys(b), b.label]);
}

/** At most `max` hints for a 28px hint footer: past that, the first ones and `? more` (`?` opens Help's keys). */
export function footerHints(hints: [string, string][], max = 6): [string, string][] {
  return hints.length <= max ? hints : [...hints.slice(0, max - 1), ["?", "more"]];
}
