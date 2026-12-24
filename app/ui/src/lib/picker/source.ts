// What the picker (Picker.svelte) shows: a source of results for a query,
// a preview of the selected one, and what opening one does. The quick
// switcher, open/recent Pages, the command palette and "New from template"
// are sources; full-text search (TICK-013) plugs in as another, matching
// on its own instead of with `fuzzySource`.
import { fuzzyFilter } from "../fuzzy";

export interface PickerItem {
  id: string;
  /** What is shown, and what the query matches. */
  text: string;
  /** Dim text after it (where it lives). */
  detail?: string;
  /** Its shortcuts, shown as keycaps on the right (a command's `SPC z`, `⌘P`). */
  keys?: string[];
  /** Can't be opened yet; `detail` says why. */
  disabled?: boolean;
}

export interface PickerResult {
  item: PickerItem;
  /** The indexes in `item.text` of the letters the query matched, for highlighting. */
  positions: number[];
}

/** How a result was opened: <cr>, <c-v> (vertical split) or <c-x> (horizontal split). */
export type OpenHow = "open" | "vsplit" | "split";

/** The preview pane: a title and markdown (rendered like the preview), or plain text. */
export type PickerPreview = { title: string; markdown: string } | { title: string; text: string };

export interface PickerSource {
  /** The prompt's titled border, and the dialog's name: "Find Pages". */
  title: string;
  /** What the count counts: "Pages". */
  noun: string;
  placeholder?: string;
  /** The results for `query`, best first, and how many there are in all. */
  results(query: string): { results: PickerResult[]; total: number } | Promise<{ results: PickerResult[]; total: number }>;
  preview?(item: PickerItem): PickerPreview | null | Promise<PickerPreview | null>;
  /** Opens a result; the picker closes first. */
  open(item: PickerItem, how: OpenHow): void;
  /** Opens several results as a list (<c-q>: Telescope's quickfix list; for Pages, the Buffers list). */
  openList?(items: PickerItem[]): void;
  /** Shown when nothing matches. */
  empty?: string;
}

/** A source over a fixed list, fuzzy-matched on each item's text. */
export function fuzzySource(
  spec: Omit<PickerSource, "results"> & { items: () => PickerItem[] },
): PickerSource {
  const { items, ...rest } = spec;
  return {
    ...rest,
    results(query) {
      const all = items();
      return { results: fuzzyFilter(all, query, (i) => i.text), total: all.length };
    },
  };
}
