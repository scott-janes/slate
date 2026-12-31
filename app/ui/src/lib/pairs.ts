// Markdown auto-pairs and surround (as mini.pairs / mini.surround in the
// user's Neovim setup).
//
// Pairs: typing `(`, `[`, `{`, a backtick or `_` inserts its closer too;
// typing `**` gives `**|**`; typing a closer that is already next skips over
// it; Backspace between an empty pair deletes both. A single `*` stays
// single (it starts list items), as does `_` or a backtick after a word
// character (snake_case, ``` fences).
//
// Surround: bold, italic, code or link around the selection, or the word at
// the cursor; doing it again on already wrapped text unwraps it.
import { EditorSelection, EditorState, type Extension, type Transaction, type TransactionSpec } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { os } from "./platform";

const CLOSERS: Record<string, string> = { "(": ")", "[": "]", "{": "}" };
const SYMMETRIC = new Set(["`", "_"]);
const WORD = /[\p{L}\p{N}_]/u;

/** The character typed by a transaction: one character at an empty main cursor. */
function typedChar(tr: Transaction): { at: number; ch: string } | null {
  if (!tr.isUserEvent("input.type")) return null;
  const sel = tr.startState.selection;
  if (sel.ranges.length !== 1 || !sel.main.empty) return null;
  const changes: { from: number; to: number; text: string }[] = [];
  tr.changes.iterChanges((from, to, _f, _t, inserted) => changes.push({ from, to, text: inserted.toString() }));
  if (changes.length !== 1) return null;
  const [c] = changes;
  if (c.from !== c.to || c.from !== sel.main.head || [...c.text].length !== 1) return null;
  return { at: c.from, ch: c.text };
}

function pairFor(state: EditorState, at: number, ch: string): TransactionSpec | null {
  const before = state.sliceDoc(Math.max(0, at - 1), at);
  const after = state.sliceDoc(at, at + 1);
  const event = { userEvent: "input.type" } as const;
  const insert = (text: string, cursor: number): TransactionSpec => ({
    changes: { from: at, insert: text },
    selection: EditorSelection.cursor(at + cursor),
    ...event,
  });
  const skip: TransactionSpec = { selection: EditorSelection.cursor(at + 1), ...event };
  const closerAhead = after === "" || /[\s)\]}.,;:!?]/.test(after);

  if (ch in CLOSERS) return closerAhead ? insert(ch + CLOSERS[ch], 1) : null;
  if (Object.values(CLOSERS).includes(ch)) return after === ch ? skip : null;
  if (ch === "*") {
    if (after === "*") return skip;
    // `*` then `*`: bold, with its closing `**`.
    if (before === "*" && state.sliceDoc(at - 2, at - 1) !== "*" && closerAhead) return insert("***", 1);
    return null;
  }
  if (SYMMETRIC.has(ch)) {
    if (after === ch) return skip;
    if (before === ch || WORD.test(before)) return null;
    return closerAhead ? insert(ch + ch, 1) : null;
  }
  return null;
}

/** Pairs on typed characters (works for typing in any mode and for Vim's insert mode). */
const typedPairs = EditorState.transactionFilter.of((tr) => {
  if (!tr.docChanged) return tr;
  const typed = typedChar(tr);
  if (!typed) return tr;
  return pairFor(tr.startState, typed.at, typed.ch) ?? tr;
});

const EMPTY_PAIRS = ["()", "[]", "{}", "``", "__", "****"];

/** Backspace between an empty pair deletes both halves. */
function deletePair(view: EditorView): boolean {
  const { state } = view;
  const sel = state.selection;
  if (sel.ranges.length !== 1 || !sel.main.empty) return false;
  const at = sel.main.head;
  for (const pair of EMPTY_PAIRS) {
    const half = pair.length / 2;
    if (state.sliceDoc(at - half, at + half) === pair) {
      view.dispatch({ changes: { from: at - half, to: at + half }, userEvent: "delete.backward" });
      return true;
    }
  }
  return false;
}

export function markdownPairs(): Extension {
  return [typedPairs, keymap.of([{ key: "Backspace", run: deletePair }])];
}

export type SurroundStyle = "bold" | "italic" | "code" | "link";

const MARKERS: Record<Exclude<SurroundStyle, "link">, string> = { bold: "**", italic: "_", code: "`" };

/** The surround style for a key typed after Vim's `sa` (or undefined). */
export function surroundStyleFor(key: string): SurroundStyle | undefined {
  return (
    { b: "bold", "*": "bold", i: "italic", _: "italic", c: "code", "`": "code", l: "link", "[": "link" } as const
  )[key];
}

/**
 * Wraps the main selection, or the word at the cursor when nothing is
 * selected, in `style`; unwraps it if it is already wrapped. Returns the
 * position the cursor ends at.
 */
export function surround(view: EditorView, style: SurroundStyle): number {
  const { state } = view;
  let { from, to } = state.selection.main;
  if (from === to) {
    const word = state.wordAt(from);
    if (word) ({ from, to } = word);
  }
  const text = state.sliceDoc(from, to);
  if (style === "link") {
    const linked = /^\[(.*)\]\((.*)\)$/s.exec(text);
    if (linked) {
      view.dispatch({ changes: { from, to, insert: linked[1] }, selection: EditorSelection.cursor(from) });
      return from;
    }
    const insert = `[${text}]()`;
    const cursor = from + insert.length - 1;
    view.dispatch({ changes: { from, to, insert }, selection: EditorSelection.cursor(cursor), userEvent: "input" });
    return cursor;
  }
  const m = MARKERS[style];
  const n = m.length;
  // Already wrapped: the markers inside the selection, or just around it.
  if (text.length >= 2 * n && text.startsWith(m) && text.endsWith(m)) {
    view.dispatch({ changes: { from, to, insert: text.slice(n, -n) }, selection: EditorSelection.cursor(from) });
    return from;
  }
  if (state.sliceDoc(from - n, from) === m && state.sliceDoc(to, to + n) === m) {
    view.dispatch({
      changes: [
        { from: from - n, to: from },
        { from: to, to: to + n },
      ],
      selection: EditorSelection.cursor(from - n),
    });
    return from - n;
  }
  const cursor = from + n;
  view.dispatch({
    changes: [
      { from, insert: m },
      { from: to, insert: m },
    ],
    selection: EditorSelection.cursor(cursor),
    userEvent: "input",
  });
  return cursor;
}

/**
 * ⌘B bold, ⌘I italic, ⌘E code, ⌘K link (Ctrl off macOS): the surround without Vim (and in
 * Vim's insert mode).
 */
export function surroundKeymap(): Extension {
  const run = (style: SurroundStyle) => (view: EditorView) => {
    surround(view, style);
    return true;
  };
  const mod = os() === "mac" ? "Meta" : "Ctrl";
  return keymap.of([
    { key: `${mod}-b`, run: run("bold") },
    { key: `${mod}-i`, run: run("italic") },
    { key: `${mod}-e`, run: run("code") },
    { key: `${mod}-k`, run: run("link") },
  ]);
}
