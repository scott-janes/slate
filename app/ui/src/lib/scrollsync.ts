// Scroll sync: which preview block shows a given editor line.

/**
 * The block for 1-based `line`: the last of `blocks` (in document order,
 * each with `data-line`) starting on or before it. Null when every block
 * starts after it.
 */
export function blockAtLine(blocks: HTMLElement[], line: number): HTMLElement | null {
  let found: HTMLElement | null = null;
  for (const block of blocks) {
    const start = Number(block.dataset.line);
    if (start <= line && (!found || start >= Number(found.dataset.line))) found = block;
  }
  return found;
}
