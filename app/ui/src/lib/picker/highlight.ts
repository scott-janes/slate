// The picker preview's marks for full-text search: the block holding the
// hit's line, and every whole word the search matched.
import { blockAtLine } from "../scrollsync";

/** Takes away what `markLine` and `markWords` added to `root`. */
export function clearMarks(root: HTMLElement) {
  for (const block of root.querySelectorAll(".picker-preview-line")) block.classList.remove("picker-preview-line");
  for (const mark of root.querySelectorAll("mark.match")) mark.replaceWith(mark.textContent ?? "");
  root.normalize();
}

/** Marks (`.picker-preview-line`) and returns the block of `root` holding 1-based `line`. */
export function markLine(root: HTMLElement, line: number): HTMLElement | null {
  const blocks = [...root.querySelectorAll<HTMLElement>("[data-line]")];
  const block = blockAtLine(blocks, line);
  block?.classList.add("picker-preview-line");
  return block;
}

/** Wraps each whole word of `root`'s text that is one of `words` (lowercase) in `<mark class="match">`. */
export function markWords(root: HTMLElement, words: string[]) {
  if (!words.length) return;
  const wanted = new Set(words);
  const walker = root.ownerDocument.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nodes: Text[] = [];
  for (let node = walker.nextNode(); node; node = walker.nextNode()) nodes.push(node as Text);
  for (const node of nodes) {
    const text = node.data;
    const found = [...text.matchAll(/[\p{L}\p{N}]+/gu)].filter((m) => wanted.has(m[0].toLowerCase()));
    if (!found.length) continue;
    const doc = root.ownerDocument;
    const out = doc.createDocumentFragment();
    let at = 0;
    for (const m of found) {
      if (m.index > at) out.append(text.slice(at, m.index));
      const mark = doc.createElement("mark");
      mark.className = "match";
      mark.textContent = m[0];
      out.append(mark);
      at = m.index + m[0].length;
    }
    if (at < text.length) out.append(text.slice(at));
    node.replaceWith(out);
  }
}
