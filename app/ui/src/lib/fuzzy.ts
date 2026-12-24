// Fuzzy matching for the picker (Telescope / fzf style): each
// space-separated term of the query must appear in order, letters
// possibly apart; smart case (case matters only if the term has a capital).
// Matches score higher when their letters run together, start words (after
// `/`, `-`, `_`, `.`, a space or a case change) or sit in the file name,
// most when they are the whole file name.

export interface FuzzyMatch {
  score: number;
  /** The indexes in the text of the matched letters, ascending. */
  positions: number[];
}

const BASE = 16;
const CONSECUTIVE = 12;
const BOUNDARY = 8;
const FILE_NAME = 6;
/** The term is the whole file name (without its extension). */
const WHOLE_NAME = 20;
const SEPARATORS = "/-_. ";

function isBoundary(text: string, i: number): boolean {
  if (i === 0) return true;
  const before = text[i - 1];
  if (SEPARATORS.includes(before)) return true;
  return before === before.toLowerCase() && text[i] !== text[i].toLowerCase();
}

/** The best way `term` matches `text` (already case-folded as needed), or null. */
function matchTerm(term: string, text: string, folded: string): FuzzyMatch | null {
  const fileStart = text.lastIndexOf("/") + 1;
  let best: FuzzyMatch | null = null;
  for (let start = folded.indexOf(term[0]); start !== -1; start = folded.indexOf(term[0], start + 1)) {
    const positions = [start];
    let at = start + 1;
    for (let k = 1; k < term.length; k++) {
      const next = folded.indexOf(term[k], at);
      if (next === -1) {
        positions.length = 0;
        break;
      }
      positions.push(next);
      at = next + 1;
    }
    if (!positions.length) break;
    let score = 0;
    positions.forEach((p, k) => {
      score += BASE;
      if (isBoundary(text, p)) score += BOUNDARY;
      if (p >= fileStart) score += FILE_NAME;
      if (k > 0) {
        const gap = p - positions[k - 1] - 1;
        score += gap === 0 ? CONSECUTIVE : -Math.min(gap, 8);
      }
    });
    const stem = text.slice(fileStart).replace(/\.[^.]*$/, "");
    if (positions[0] === fileStart && positions.length === stem.length && positions[positions.length - 1] === fileStart + stem.length - 1)
      score += WHOLE_NAME;
    if (!best || score > best.score) best = { score, positions: [...positions] };
  }
  return best;
}

/** How `query` matches `text`, or null if it doesn't. An empty query matches everything with score 0. */
export function fuzzyMatch(query: string, text: string): FuzzyMatch | null {
  const terms = query.trim().split(/\s+/).filter(Boolean);
  let score = 0;
  const positions = new Set<number>();
  for (const term of terms) {
    const exact = term !== term.toLowerCase();
    const m = matchTerm(exact ? term : term.toLowerCase(), text, exact ? text : text.toLowerCase());
    if (!m) return null;
    score += m.score;
    m.positions.forEach((p) => positions.add(p));
  }
  return { score, positions: [...positions].sort((a, b) => a - b) };
}

export interface Ranked<T> {
  item: T;
  positions: number[];
}

/**
 * The items `query` matches, best first (ties: shorter text, then the
 * order given). An empty query keeps every item in order.
 */
export function fuzzyFilter<T>(items: readonly T[], query: string, text: (item: T) => string): Ranked<T>[] {
  if (!query.trim()) return items.map((item) => ({ item, positions: [] }));
  const scored: (Ranked<T> & { score: number; length: number; index: number })[] = [];
  items.forEach((item, index) => {
    const t = text(item);
    const m = fuzzyMatch(query, t);
    if (m) scored.push({ item, positions: m.positions, score: m.score, length: t.length, index });
  });
  scored.sort((a, b) => b.score - a.score || a.length - b.length || a.index - b.index);
  return scored.map(({ item, positions }) => ({ item, positions }));
}

/** `text` cut into runs of matched and unmatched letters, for highlighting. */
export function highlightParts(text: string, positions: readonly number[]): { text: string; match: boolean }[] {
  const hit = new Set(positions);
  const parts: { text: string; match: boolean }[] = [];
  for (let i = 0; i < text.length; i++) {
    const match = hit.has(i);
    const last = parts[parts.length - 1];
    if (last && last.match === match) last.text += text[i];
    else parts.push({ text: text[i], match });
  }
  return parts;
}
