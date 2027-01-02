// The symbol under the mouse in a line of code: where its word starts, as
// an offset in the line's text (UTF-16, as a language server counts too), and
// where it is on screen.

export interface CodeSymbol {
  /** Its first column, from 0. */
  column: number;
  box: DOMRect;
}

const WORD = /[\p{L}\p{N}_$]+/gu;
/** The most of a word, and so of its line, that is looked at on each side. */
const AROUND = 200;

/** The text between two characters nearest to a point: WebKit has had only the second. */
function caretAt(x: number, y: number): { node: Node; offset: number } | null {
  const position = document.caretPositionFromPoint?.(x, y);
  if (position) return { node: position.offsetNode, offset: position.offset };
  const range = document.caretRangeFromPoint?.(x, y);
  return range ? { node: range.startContainer, offset: range.startOffset } : null;
}

/** The range from column `from` to `to` of a line, over the runs it is drawn in. */
function rangeOf(line: HTMLElement, from: number, to: number): Range {
  const range = document.createRange();
  const texts = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
  for (let at = 0; texts.nextNode(); ) {
    const { length } = texts.currentNode as Text;
    if (from >= at && from < at + length) range.setStart(texts.currentNode, from - at);
    if (to <= at + length) {
      range.setEnd(texts.currentNode, to - at);
      break;
    }
    at += length;
  }
  return range;
}

/** The row (`data-row`) an event is on. */
export const rowUnder = (e: Event) => (e.target as HTMLElement).closest<HTMLElement>("[data-row]");

export function symbolAt(e: MouseEvent): CodeSymbol | null {
  const { clientX: x, clientY: y } = e;
  const caret = caretAt(x, y);
  const line = (caret?.node instanceof Element ? caret.node : caret?.node.parentElement)?.closest<HTMLElement>(".code-text");
  // The nearest text may be another line's.
  if (!caret || !line || !rowUnder(e)?.contains(line)) return null;
  const before = document.createRange();
  before.setStart(line, 0);
  before.setEnd(caret.node, caret.offset);
  const at = before.toString().length;
  const start = Math.max(0, at - AROUND);
  for (const word of (line.textContent ?? "").slice(start, at + AROUND).matchAll(WORD)) {
    const column = start + word.index;
    if (column > at) break;
    // A number has nothing to say.
    if (at > column + word[0].length || /^\d/.test(word[0])) continue;
    // The nearest text may be far off: past the end of the line.
    const box = rangeOf(line, column, column + word[0].length).getBoundingClientRect();
    return x >= box.left && x <= box.right ? { column, box } : null;
  }
  return null;
}
