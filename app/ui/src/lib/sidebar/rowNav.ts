// j/k through a sidebar's rows: the focusable elements under its host that
// match a selector (`[data-row]` by default). Shared by every sidebar.

export interface RowNav {
  /** The rows, top to bottom. */
  rows(): HTMLElement[];
  /** The row with focus, if it is one of ours. */
  focused(): HTMLElement | null;
  /** Moves focus `by` rows, stopping at the ends (from none: the first). */
  step(by: 1 | -1): void;
  /** Focuses the first row for which `which` holds; true if there was one. */
  focusWhere(which: (row: HTMLElement) => boolean): boolean;
}

export function rowNav(host: () => HTMLElement | undefined, selector = "[data-row]"): RowNav {
  const rows = () => Array.from(host()?.querySelectorAll<HTMLElement>(selector) ?? []);
  const focused = () => {
    const row = (document.activeElement as HTMLElement | null)?.closest?.<HTMLElement>(selector);
    return row && host()?.contains(row) ? row : null;
  };
  return {
    rows,
    focused,
    step(by) {
      const all = rows();
      const at = all.indexOf(focused() as HTMLElement);
      all[Math.max(0, Math.min(all.length - 1, at + by))]?.focus();
    },
    focusWhere(which) {
      const row = rows().find(which);
      row?.focus();
      return !!row;
    },
  };
}
