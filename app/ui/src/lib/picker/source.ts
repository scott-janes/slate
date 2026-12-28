// What the picker (Picker.svelte) shows: a source of results for a query,
// a preview of the selected one, and what opening one does. The quick
// switcher, open/recent Pages, the command palette and "New from template"
// are sources; full-text search is another (`searchSource`), matching in
// slate-core instead of with `fuzzySource`.
import { fuzzyFilter } from "../fuzzy";

export interface PickerItem {
  id: string;
  /** What is shown, and what the query matches. */
  text: string;
  /** A name shown before `text` (a search hit's Page title; `text` is then its path). */
  title?: string;
  /** Dim text after it (where it lives). */
  detail?: string;
  /** Its shortcuts, shown as keycaps on the right (a command's `SPC z`, `⌘P`). */
  keys?: string[];
  /** Can't be opened yet; `detail` says why. */
  disabled?: boolean;
  /** A line under it (full-text search: the line that matched), with its matched words. */
  snippet?: { text: string; ranges: [number, number][] };
}

export interface PickerResult {
  item: PickerItem;
  /** The indexes in `item.text` of the letters the query matched, for highlighting. */
  positions: number[];
}

/** How a result was opened: <cr>, <c-v> (vertical split) or <c-x> (horizontal split). */
export type OpenHow = "open" | "vsplit" | "split";

/**
 * The preview pane: a title and markdown (rendered like the preview), or
 * plain text. Markdown may name a 1-based `line` to show (scrolled to and
 * marked) and `words` to mark wherever they appear.
 */
export type PickerPreview = { title: string; markdown: string; line?: number; words?: string[] } | { title: string; text: string };

/**
 * Ways of searching the same query that the picker switches between
 * (full-text and semantic search): `<c-s>` goes to the next, and the
 * prompt's toggle picks one by click. Both call `set`.
 */
export interface PickerModes {
  /** Their names, in order, as the toggle shows them: "Text", "Semantic". */
  names: string[];
  /** The one in use. */
  current: number;
  set(i: number): void;
  /** Each one's placeholder, by index (else the source's). */
  placeholders?: string[];
}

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
  /**
   * What the list says while `results` runs (a source whose results take a
   * while: search): "Searching…" until this answers, then what it says
   * (null keeps "Searching…"). Without it the list shows `empty` meanwhile.
   */
  pending?(query: string): string | null | Promise<string | null>;
  /** Shown when nothing matches (for the query typed). */
  empty?: string | ((query: string) => string);
  /**
   * Where the picker keeps its query and selection while open, so opening
   * the same source again resumes them (Telescope's resume, `SPC f r`).
   */
  memory?: { query: string; active: number };
  /** Ways to search, switched with `<c-s>` or the toggle. */
  modes?: PickerModes;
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
