// The CodeMirror setup: markdown, Vim (with the user's Neovim conveniences,
// see vimrc.ts), scrolloff 8, markdown pairs and surround, line numbers,
// line width, theme and frontmatter hiding. Settings-driven parts sit in compartments so a
// settings change reconfigures the open editor without reloading it.
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import {
  HighlightStyle,
  bracketMatching,
  indentOnInput,
  syntaxHighlighting,
} from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { Compartment, type Extension } from "@codemirror/state";
import {
  EditorView,
  GutterMarker,
  drawSelection,
  gutter,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
} from "@codemirror/view";
import { tags as t } from "@lezer/highlight";
import { vim } from "@replit/codemirror-vim";
import type { LineNumbers, LineWidth, Settings } from "./api";
import { cardChips, changedLines, claudeComments, jumpedLines } from "./decorations";
import { hideFrontmatter, outsideFrontmatter } from "./frontmatter";
import { gitSigns } from "./gitsigns";
import { markdownPairs, surroundKeymap } from "./pairs";
import { configureVim } from "./vimrc";

configureVim();

/** What the status bar shows of the editor. */
export interface EditorStatus {
  /** The Vim mode (NORMAL, INSERT, VISUAL, …); empty without Vim. */
  mode: string;
  /** 1-based cursor line and column. */
  line: number;
  column: number;
}

/** Lines kept in view above and below the cursor (nvim `scrolloff`). */
export const SCROLLOFF = 8;

const scrolloff = EditorView.scrollMargins.of((view) => {
  const margin = SCROLLOFF * view.defaultLineHeight;
  return { top: margin, bottom: margin };
});

const v = (name: string) => `var(--${name})`;

/** Editor chrome from the theme's CSS variables (see themes.ts). */
const theme = EditorView.theme({
  "&": {
    height: "100%",
    color: v("editor-fg"),
    backgroundColor: v("editor-bg"),
    fontFamily: v("font-mono"),
    fontSize: v("font-size"),
  },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "inherit", lineHeight: "1.6" },
  ".cm-content": { caretColor: v("editor-cursor"), padding: "16px 0" },
  ".cm-line": { padding: "0 16px" },
  ".cm-cursor, .cm-dropCursor": { borderLeftColor: v("editor-cursor") },
  ".cm-fat-cursor": { background: v("editor-cursor"), color: v("editor-bg") },
  "&:not(.cm-focused) .cm-fat-cursor": { background: "none", outline: `solid 1px ${v("editor-cursor")}` },
  "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, ::selection":
    { backgroundColor: v("editor-selection") },
  ".cm-activeLine": { backgroundColor: v("editor-active-line") },
  ".cm-gutters": {
    backgroundColor: v("editor-gutter-bg"),
    color: v("editor-gutter-fg"),
    border: "none",
  },
  ".cm-activeLineGutter": { backgroundColor: v("editor-active-line"), color: v("editor-gutter-fg-active") },
  ".cm-searchMatch": { backgroundColor: v("editor-match") },
  ".cm-frontmatter-hidden": {
    color: v("editor-frontmatter"),
    fontSize: "0.85em",
    padding: "0 16px",
    userSelect: "none",
  },
  ".cm-claude-comment": { opacity: "0.55", fontStyle: "italic" },
  ".cm-changed-line": {
    backgroundColor: `color-mix(in srgb, ${v("chrome-accent")} 22%, transparent)`,
    transition: "background-color 0.4s",
  },
  ".cm-jump-line": {
    backgroundColor: `color-mix(in srgb, ${v("chrome-accent")} 30%, transparent)`,
    transition: "background-color 0.6s",
  },
  ".cm-panels": { backgroundColor: v("chrome-sidebar"), color: v("chrome-fg") },
  ".cm-vim-panel input": { color: v("editor-fg") },
});

/** Markdown and fenced-code colours from the theme's CSS variables. */
const highlight = HighlightStyle.define([
  { tag: t.heading1, color: v("syntax-heading-1"), fontWeight: "bold" },
  { tag: t.heading2, color: v("syntax-heading-2"), fontWeight: "bold" },
  { tag: t.heading3, color: v("syntax-heading-3"), fontWeight: "bold" },
  { tag: t.heading4, color: v("syntax-heading-4"), fontWeight: "bold" },
  { tag: t.heading5, color: v("syntax-heading-5"), fontWeight: "bold" },
  { tag: t.heading6, color: v("syntax-heading-6"), fontWeight: "bold" },
  { tag: t.emphasis, color: v("syntax-emphasis"), fontStyle: "italic" },
  { tag: t.strong, color: v("syntax-strong"), fontWeight: "bold" },
  { tag: t.strikethrough, textDecoration: "line-through" },
  { tag: t.link, color: v("syntax-link") },
  { tag: t.url, color: v("syntax-url"), textDecoration: "underline" },
  { tag: t.monospace, color: v("syntax-code") },
  { tag: t.quote, color: v("syntax-quote"), fontStyle: "italic" },
  // List items read as text; their marks (`-`, `1.`) take the meta colour (TICK-025: never orange).
  { tag: t.list, color: v("editor-fg") },
  { tag: t.contentSeparator, color: v("syntax-rule") },
  { tag: [t.processingInstruction, t.meta], color: v("syntax-meta") },
  { tag: t.comment, color: v("code-comment"), fontStyle: "italic" },
  { tag: [t.keyword, t.controlKeyword, t.moduleKeyword], color: v("code-keyword") },
  { tag: [t.string, t.special(t.string)], color: v("code-string") },
  { tag: [t.number, t.bool], color: v("code-number") },
  { tag: [t.function(t.variableName), t.function(t.propertyName)], color: v("code-function") },
  { tag: [t.variableName, t.propertyName], color: v("code-variable") },
  { tag: [t.typeName, t.className, t.namespace], color: v("code-type") },
  { tag: [t.constant(t.variableName), t.atom], color: v("code-constant") },
  { tag: t.operator, color: v("code-operator") },
  { tag: [t.punctuation, t.bracket], color: v("code-punctuation") },
  { tag: t.tagName, color: v("code-tag") },
  { tag: t.attributeName, color: v("code-attribute") },
]);

class LineNumber extends GutterMarker {
  constructor(readonly text: string) {
    super();
  }
  eq(other: LineNumber): boolean {
    return other.text === this.text;
  }
  toDOM(): Node {
    return document.createTextNode(this.text);
  }
}

/** Vim-style relative numbers: the cursor line shows its own number. */
function relativeLineNumbers(): Extension {
  return gutter({
    class: "cm-lineNumbers",
    lineMarker(view, line) {
      const cursor = view.state.doc.lineAt(view.state.selection.main.head).number;
      const number = view.state.doc.lineAt(line.from).number;
      return new LineNumber(String(number === cursor ? number : Math.abs(cursor - number)));
    },
    lineMarkerChange: (update) => update.selectionSet || update.docChanged,
    initialSpacer: (view) => new LineNumber(String(view.state.doc.lines)),
  });
}

function lineNumbersFor(mode: LineNumbers): Extension {
  switch (mode) {
    case "absolute":
      return [lineNumbers(), highlightActiveLineGutter()];
    case "relative":
      return [relativeLineNumbers(), highlightActiveLineGutter()];
    case "off":
      return [];
  }
}

function lineWidthFor(width: LineWidth): Extension {
  return width === "full"
    ? []
    : EditorView.theme({ ".cm-content": { maxWidth: `calc(${width}ch + 32px)` } });
}

/** The editor's settings-driven parts, reconfigurable on an open view. */
export class EditorConfig {
  private vim = new Compartment();
  private numbers = new Compartment();
  private width = new Compartment();
  private frontmatter = new Compartment();

  /** Everything the editor needs, for `EditorState.create`. */
  extensions(editor: Settings["editor"], showFrontmatter: boolean): Extension[] {
    return [
      // Vim must come before the other keymaps.
      this.vim.of(editor.vim ? vim() : []),
      // The sign column, left of the numbers (as in nvim).
      gitSigns(),
      this.numbers.of(lineNumbersFor(editor.line_numbers)),
      this.width.of(lineWidthFor(editor.line_width)),
      this.frontmatter.of(showFrontmatter ? [] : hideFrontmatter()),
      history(),
      drawSelection(),
      indentOnInput(),
      bracketMatching(),
      highlightActiveLine(),
      markdownPairs(),
      surroundKeymap(),
      scrolloff,
      keymap.of([...defaultKeymap, ...historyKeymap]),
      markdown({ base: markdownLanguage, codeLanguages: languages }),
      syntaxHighlighting(highlight),
      cardChips(),
      claudeComments(),
      changedLines(),
      jumpedLines(),
      EditorView.lineWrapping,
      theme,
    ];
  }

  /** Applies new settings and the frontmatter toggle to an open view. */
  reconfigure(view: EditorView, editor: Settings["editor"], showFrontmatter: boolean): void {
    const head = view.state.selection.main.head;
    const out = showFrontmatter ? head : outsideFrontmatter(view.state.doc, head);
    view.dispatch({
      // Hiding the frontmatter takes the cursor out of it.
      selection: out === head ? undefined : { anchor: out },
      effects: [
        this.vim.reconfigure(editor.vim ? vim() : []),
        this.numbers.reconfigure(lineNumbersFor(editor.line_numbers)),
        this.width.reconfigure(lineWidthFor(editor.line_width)),
        this.frontmatter.reconfigure(showFrontmatter ? [] : hideFrontmatter()),
      ],
    });
  }
}

/**
 * The one change that turns `old` into `text`: everything between their
 * common start and common end, so the rest (and the cursor in it) stays.
 */
export function diffChange(old: string, text: string): { from: number; to: number; insert: string } {
  let from = 0;
  while (from < old.length && from < text.length && old[from] === text[from]) from++;
  let end = 0;
  while (
    end < old.length - from &&
    end < text.length - from &&
    old[old.length - 1 - end] === text[text.length - 1 - end]
  )
    end++;
  return { from, to: old.length - end, insert: text.slice(from, text.length - end) };
}
