// Editor decorations: Card attributes shown as chips (the raw text comes
// back on the line the cursor is on), `<!-- claude: … -->` agent
// instructions dimmed, and lines changed outside slate flashed briefly
// after a reload, and the line a jump lands on.
import { RangeSetBuilder, StateEffect, StateField, type EditorState, type Extension } from "@codemirror/state";
import { Decoration, EditorView, WidgetType, type DecorationSet } from "@codemirror/view";
import { attributesOf, chip, chipElement } from "./chips";

/** How long changed lines stay highlighted after an outside change. */
export const FLASH_MS = 1500;

class ChipWidget extends WidgetType {
  constructor(
    readonly key: string,
    readonly value: string,
  ) {
    super();
  }
  eq(other: ChipWidget): boolean {
    return other.key === this.key && other.value === this.value;
  }
  toDOM(): HTMLElement {
    return chipElement(this.key, this.value) ?? document.createElement("span");
  }
}

const FENCE = /^ {0,3}(`{3,}|~{3,})/;

/** The 1-based numbers of the lines the cursor or a selection is on. */
function selectedLines(state: EditorState): Set<number> {
  const lines = new Set<number>();
  for (const r of state.selection.ranges) {
    const first = state.doc.lineAt(r.from).number;
    const last = state.doc.lineAt(r.to).number;
    for (let n = first; n <= last; n++) lines.add(n);
  }
  return lines;
}

function chipDecorations(state: EditorState): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  const raw = selectedLines(state);
  let fence: string | null = null;
  for (let n = 1; n <= state.doc.lines; n++) {
    const line = state.doc.line(n);
    const open = FENCE.exec(line.text);
    if (fence) {
      if (open && open[1][0] === fence[0] && open[1].length >= fence.length) fence = null;
      continue;
    }
    if (open) {
      fence = open[1];
      continue;
    }
    if (raw.has(n)) continue;
    for (const a of attributesOf(line.text)) {
      if (!chip(a.key, a.value)) continue;
      builder.add(
        line.from + a.from,
        line.from + a.to,
        Decoration.replace({ widget: new ChipWidget(a.key, a.value) }),
      );
    }
  }
  return builder.finish();
}

const chipsField = StateField.define<DecorationSet>({
  create: chipDecorations,
  update: (value, tr) => (tr.docChanged || tr.selection ? chipDecorations(tr.state) : value),
  provide: (field) => EditorView.decorations.from(field),
});

/** Card attributes as chips, except on the lines being edited. */
export function cardChips(): Extension {
  return chipsField;
}

/** Highlight these document ranges' lines; an empty list clears it. */
export const flashLines = StateEffect.define<{ from: number; to: number }[]>();

const changedLine = Decoration.line({ class: "cm-changed-line" });

const flashField = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(value, tr) {
    value = value.map(tr.changes);
    for (const effect of tr.effects) {
      if (!effect.is(flashLines)) continue;
      const builder = new RangeSetBuilder<Decoration>();
      for (const { from, to } of effect.value) {
        const first = tr.state.doc.lineAt(from).number;
        const last = tr.state.doc.lineAt(to).number;
        for (let n = first; n <= last; n++) builder.add(tr.state.doc.line(n).from, tr.state.doc.line(n).from, changedLine);
      }
      value = builder.finish();
    }
    return value;
  },
  provide: (field) => EditorView.decorations.from(field),
});

/** Lines changed outside slate, highlighted until cleared. */
export function changedLines(): Extension {
  return flashField;
}

/** Highlight the line at this position (a jump from the Board or a sidebar); null clears it. */
export const jumpLine = StateEffect.define<number | null>();

const jumpedLine = Decoration.line({ class: "cm-jump-line" });

const jumpField = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(value, tr) {
    value = value.map(tr.changes);
    for (const effect of tr.effects) {
      if (!effect.is(jumpLine)) continue;
      value =
        effect.value === null
          ? Decoration.none
          : Decoration.set([jumpedLine.range(tr.state.doc.lineAt(effect.value).from)]);
    }
    return value;
  },
  provide: (field) => EditorView.decorations.from(field),
});

/** The line jumped to, highlighted until cleared. */
export function jumpedLines(): Extension {
  return jumpField;
}

/** A `<!-- claude: … -->` comment, over several lines too. */
const CLAUDE_COMMENT = /<!--\s*claude:[\s\S]*?-->/g;

const claudeMark = Decoration.mark({ class: "cm-claude-comment" });

function claudeDecorations(state: EditorState): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  // The document's fenced code, as [from, to) ranges: comments there are code.
  const code: [number, number][] = [];
  let fence: { mark: string; from: number } | null = null;
  for (let n = 1; n <= state.doc.lines; n++) {
    const line = state.doc.line(n);
    const open = FENCE.exec(line.text);
    if (fence) {
      if (open && open[1][0] === fence.mark[0] && open[1].length >= fence.mark.length) {
        code.push([fence.from, line.to]);
        fence = null;
      }
    } else if (open) fence = { mark: open[1], from: line.from };
  }
  if (fence) code.push([fence.from, state.doc.length]);
  const text = state.doc.toString();
  for (const m of text.matchAll(CLAUDE_COMMENT)) {
    const from = m.index;
    if (code.some(([a, b]) => from >= a && from < b)) continue;
    builder.add(from, from + m[0].length, claudeMark);
  }
  return builder.finish();
}

const claudeField = StateField.define<DecorationSet>({
  create: claudeDecorations,
  update: (value, tr) => (tr.docChanged ? claudeDecorations(tr.state) : value),
  provide: (field) => EditorView.decorations.from(field),
});

/** `<!-- claude: … -->` agent instructions, dimmed. */
export function claudeComments(): Extension {
  return claudeField;
}
