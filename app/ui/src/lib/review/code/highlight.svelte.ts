// The colours of a code review's files, by extension, from the preview's
// Shiki (`lib/highlight.ts`), as where each colour ends in a line: the text
// itself is always the file's own, drawn as text (`CodeText.svelte`), and an
// unknown language, a big file or a very long line is plain. A side of a file
// is coloured whole (a string may run over lines) the first time any of it is
// drawn, a few lines at a time so the window never waits, and kept by what it
// says while the review is open.
import type { GrammarState } from "shiki/core";
import { type Piece, linesOf } from "../../diff";
import { OPTIONS, PLAIN, languageOf, shikiWith } from "../../highlight";

/** A longer text (in characters) is shown plain, and so is a longer line. */
const LONGEST_TEXT = 200_000;
const LONGEST_LINE = 1_000;
/** Lines coloured in one go, and how long (ms) to go on before the window gets a turn. */
const STEP = 20;
const TURN = 10;

/** A run of a line in one colour, up to column `to`; no colour: the text's own. */
export interface Tint {
  to: number;
  color?: string;
}

/** A text's lines as they are coloured; none until that is done. */
export class Tinted {
  lines = $state.raw<Tint[][]>([]);
}

const extensionOf = (path: string) => /\.([^./]+)$/.exec(path)?.[1] ?? "";

export class Highlights {
  private texts = new Map<string, Tinted>();
  private stopped = false;

  /** The colours of `text`, the file at `path` as it is or was. */
  of(path: string, text: string): Tinted {
    const language = languageOf(extensionOf(path));
    const key = `${language}\n${text}`;
    let tinted = this.texts.get(key);
    if (!tinted) {
      this.texts.set(key, (tinted = new Tinted()));
      // Without its colours code still reads: nothing to say when they fail.
      if (language && text && text.length <= LONGEST_TEXT) this.tint(tinted, language, linesOf(text)).catch(() => {});
    }
    return tinted;
  }

  /** The review is closed: what isn't coloured yet needn't be. */
  stop(): void {
    this.stopped = true;
  }

  private async tint(into: Tinted, lang: string, lines: string[]): Promise<void> {
    const shiki = await shikiWith(lang);
    const tints: Tint[][] = [];
    let state: GrammarState | undefined;
    let turn = performance.now();
    for (let at = 0; at < lines.length; at += STEP) {
      if (performance.now() - turn > TURN) {
        await new Promise((next) => setTimeout(next));
        turn = performance.now();
      }
      if (this.stopped) return;
      const tokens = shiki.codeToTokensBase(lines.slice(at, at + STEP).join("\n"), {
        lang,
        ...OPTIONS,
        tokenizeMaxLineLength: LONGEST_LINE,
        grammarState: state,
      });
      state = shiki.getLastGrammarState(tokens);
      for (const line of tokens) tints.push(tintsOf(line));
    }
    into.lines = tints;
  }
}

function tintsOf(tokens: { content: string; color?: string }[]): Tint[] {
  const tints: Tint[] = [];
  let to = 0;
  for (const t of tokens) {
    to += t.content.length;
    const color = t.color === PLAIN ? undefined : t.color;
    const last = tints.at(-1);
    if (last && last.color === color) last.to = to;
    else tints.push({ to, color });
  }
  return tints;
}

/** A run of a line as it is drawn. */
export interface Run extends Piece {
  color?: string;
}

/**
 * A line's pieces (`wordDiff`; none: the line is one) cut where its colours change. Together they are always the line. A changed
 * word keeps the text's own colour: on its mark a comment's or a string's can't be read.
 */
export function coloured(text: string, pieces: Piece[] | undefined, tints: Tint[] = []): Run[] {
  const runs: Run[] = [];
  let at = 0;
  let next = 0;
  for (const { text: piece, changed } of pieces ?? [{ text, changed: false }]) {
    const end = at + piece.length;
    while (at < end) {
      while (next < tints.length && tints[next].to <= at) next++;
      const tint = changed ? undefined : tints[next];
      const to = Math.min(tint?.to ?? end, end);
      runs.push({ text: text.slice(at, to), changed, color: tint?.color });
      at = to;
    }
  }
  return runs;
}
