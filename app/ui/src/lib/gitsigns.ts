// gitsigns in the editor, as in the user's Neovim: a bar in the gutter on
// each line added (green) or changed (orange) since the Page's last commit,
// a mark where lines were removed (red), following the text as you type;
// and a dim "Claude, 14m ago" after the cursor line when that line was last
// changed outside slate (git blame of Claude's and outside commits).
import { RangeSet, StateEffect, StateField, type EditorState, type Extension } from "@codemirror/state";
import { Decoration, EditorView, GutterMarker, WidgetType, gutter, type DecorationSet } from "@codemirror/view";
import type { LineBlame } from "./api";
import { type Sign, signs } from "./diff";
import { ago } from "./time";

/** What gitsigns compares the text with, and who changed which lines. */
export interface GitInfo {
  /** The Page at its last commit; null: not committed (no marks). */
  base: string | null;
  blame: LineBlame[];
  /** Now, in seconds since the epoch (for "14m ago"); the clock's by default. */
  now?: number;
}

/** Sets the base and blame (the Page opened, or slate committed). */
export const setGitInfo = StateEffect.define<GitInfo>();

interface GitState {
  info: GitInfo;
  signs: Sign[];
}

const compute = (info: GitInfo, state: EditorState): Sign[] =>
  info.base === null ? [] : signs(info.base, state.doc.toString());

const gitField = StateField.define<GitState>({
  create: () => ({ info: { base: null, blame: [] }, signs: [] }),
  update(value, tr) {
    let info = value.info;
    for (const e of tr.effects) if (e.is(setGitInfo)) info = e.value;
    if (info === value.info && !tr.docChanged) return value;
    return { info, signs: compute(info, tr.state) };
  },
});

class SignMarker extends GutterMarker {
  constructor(readonly kind: Sign["kind"]) {
    super();
  }
  eq(other: SignMarker) {
    return other.kind === this.kind;
  }
  toDOM() {
    const el = document.createElement("span");
    el.className = `cm-gitsign cm-gitsign-${this.kind}`;
    el.dataset.sign = this.kind;
    el.setAttribute("aria-label", `${this.kind} since the last commit`);
    return el;
  }
}

/** Holds the sign column's width open (never shown). */
class Spacer extends GutterMarker {
  toDOM() {
    const el = document.createElement("span");
    el.className = "cm-gitsign";
    return el;
  }
}

const SPACER = new Spacer();

const MARKERS = {
  added: new SignMarker("added"),
  changed: new SignMarker("changed"),
  removed: new SignMarker("removed"),
};

const signGutter = gutter({
  class: "cm-gitsigns",
  markers(view) {
    const doc = view.state.doc;
    const marks = view.state
      .field(gitField)
      .signs.filter((s) => s.line <= doc.lines)
      .map((s) => MARKERS[s.kind].range(doc.line(s.line).from));
    return RangeSet.of(marks, true);
  },
  initialSpacer: () => SPACER,
});

class BlameWidget extends WidgetType {
  constructor(readonly text: string) {
    super();
  }
  eq(other: BlameWidget) {
    return other.text === this.text;
  }
  toDOM() {
    const el = document.createElement("span");
    el.className = "cm-blame";
    el.dataset.testid = "blame";
    el.textContent = this.text;
    return el;
  }
  ignoreEvent() {
    return true;
  }
}

/** "Claude, 14m ago" for a blamed line. */
export const blameText = (b: LineBlame, now = Date.now() / 1000) => `${b.who}, ${ago(b.time, now)} ago`;

function blameDecorations(state: EditorState): DecorationSet {
  const { info } = state.field(gitField);
  if (!info.blame.length) return Decoration.none;
  const line = state.doc.lineAt(state.selection.main.head);
  const b = info.blame.find((l) => l.line === line.number);
  if (!b) return Decoration.none;
  return Decoration.set([
    Decoration.widget({ widget: new BlameWidget(blameText(b, info.now)), side: 1 }).range(line.to),
  ]);
}

const blameField = StateField.define<DecorationSet>({
  create: blameDecorations,
  update: (value, tr) =>
    tr.docChanged || tr.selection || tr.effects.some((e) => e.is(setGitInfo)) ? blameDecorations(tr.state) : value,
  provide: (f) => EditorView.decorations.from(f),
});

const theme = EditorView.theme({
  ".cm-gitsigns .cm-gutterElement": { padding: "0 1px", width: "4px" },
  ".cm-gitsign": { display: "block", width: "3px", height: "100%", borderRadius: "1px" },
  ".cm-gitsign-added": { background: "var(--diff-add)" },
  ".cm-gitsign-changed": { background: "var(--diff-change)" },
  ".cm-gitsign-removed": {
    height: "0",
    borderTop: "4px solid transparent",
    borderBottom: "4px solid transparent",
    borderLeft: "4px solid var(--diff-del)",
    background: "none",
    marginTop: "calc(1.6em - 4px)",
  },
  ".cm-blame": { color: "var(--editor-gutter-fg)", paddingLeft: "1.5em", fontStyle: "italic", fontSize: "0.9em", whiteSpace: "nowrap" },
});

/** The gutter marks and the cursor line's blame; fed by `setGitInfo`. */
export function gitSigns(): Extension {
  return [gitField, signGutter, blameField, theme];
}
