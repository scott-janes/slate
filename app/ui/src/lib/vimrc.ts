// The user's Neovim conveniences on top of @replit/codemirror-vim
// (~/dotfiles/nvim core/keymaps.lua and core/options.lua):
//
// - <C-d>, <C-u>, n and N keep the cursor centred (`<C-d>zz`, `nzzzv`);
//   zz / zt / zb scroll through CodeMirror 6 itself.
// - <Esc> in normal mode clears the search highlight (`:nohlsearch`).
// - Search ignores case unless it has a capital (Vim's `/` does this already).
// - Visual J / K move the selected lines and keep them selected; visual < / >
//   keep the selection (`<gv`); visual p leaves the register alone (`"_dP`).
// - The unnamed register is the system clipboard (`clipboard=unnamedplus`).
// - `sa` + b/i/c/l (or * _ ` [) surrounds the word or selection (mini.surround).
// - `gd` on a wiki link or relative `.md` link opens that Page (the editor
//   says how, through the `followLink` facet).
// - `zf` shows or hides the frontmatter (the `toggleFrontmatter` facet).
// - While the conflict banner shows, `gd` `gR` `gK` are its Compare, Reload
//   and Keep (the `conflictKey` facet says whether it took the key).
//
// Vim's keymap is global, so the mappings are made once.
import { CONFLICT_KEYS, type ConflictAction, editorKeysOf } from "./editorKeys";
import { Facet } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { type CodeMirror, Vim, getCM } from "@replit/codemirror-vim";
import { api } from "./api";
import { surround, surroundStyleFor } from "./pairs";

type CM = CodeMirror;

let configured = false;

/** What `gd` does in an editor: follow the link under the cursor. */
export const followLink = Facet.define<(view: EditorView) => void, ((view: EditorView) => void) | null>({
  combine: (values) => values[0] ?? null,
});

/** What `zf` does in an editor: show or hide the frontmatter (the window's toggle). */
export const toggleFrontmatter = Facet.define<() => void, (() => void) | null>({
  combine: (values) => values[0] ?? null,
});

/** The conflict banner's keys in an editor: true when the banner took the key (it shows). */
export const conflictKey = Facet.define<(action: ConflictAction) => boolean, ((action: ConflictAction) => boolean) | null>({
  combine: (values) => values[0] ?? null,
});

/** Makes the mappings, once. */
export function configureVim(): void {
  if (configured) return;
  configured = true;

  // `s` waits for `sa` (surround) as with mini.surround; `cl` still substitutes.
  // Unmapped first: later noremaps then still see Vim's own keys.
  Vim.unmap("s", "normal");
  Vim.unmap("s", "visual");
  for (const context of ["normal", "visual"])
    Vim.mapCommand("sa<character>", "action", "slateSurround", {}, { context, isEdit: true });

  Vim.defineAction("slateFollowLink", (cm) => {
    const view = (cm as unknown as CM).cm6;
    if (view.state.facet(conflictKey)?.("compare")) return;
    view.state.facet(followLink)?.(view);
  });
  for (const k of CONFLICT_KEYS.filter((k) => k.action !== "compare")) {
    const name = `slateConflict-${k.action}`;
    Vim.defineAction(name, (cm) => {
      (cm as unknown as CM).cm6.state.facet(conflictKey)?.(k.action);
    });
    Vim.mapCommand(k.keys, "action", name, {}, { context: "normal" });
  }
  Vim.mapCommand(editorKeysOf("follow-link"), "action", "slateFollowLink", {}, { context: "normal" });
  Vim.defineAction("slateToggleFrontmatter", (cm) => {
    (cm as unknown as CM).cm6.state.facet(toggleFrontmatter)?.();
  });
  Vim.mapCommand(editorKeysOf("toggle-frontmatter"), "action", "slateToggleFrontmatter", {}, { context: "normal" });

  Vim.defineAction("scrollToCursor", (cm, args) => {
    const view = (cm as unknown as CM).cm6;
    const y = args.position === "top" ? "start" : args.position === "bottom" ? "end" : "center";
    view.dispatch({ effects: EditorView.scrollIntoView(view.state.selection.main.head, { y }) });
  });
  Vim.noremap("<C-d>", "<C-d>zz", "normal");
  Vim.noremap("<C-u>", "<C-u>zz", "normal");
  Vim.noremap("n", "nzz", "normal");
  Vim.noremap("N", "Nzz", "normal");

  Vim.noremap("<", "<gv", "visual");
  Vim.noremap(">", ">gv", "visual");
  Vim.defineEx("slatemove", "slatemove", (cm, params) => {
    const view = (cm as unknown as CM).cm6;
    const first = params.line + 1;
    const last = (params.lineEnd ?? params.line) + 1;
    const dir = params.argString.trim() === "up" ? -1 : 1;
    if (!moveLines(view, first, last, dir)) return;
    // Point `gv` at the moved lines.
    const selection = (cm.state.vim as unknown as { lastSelection?: LastSelection }).lastSelection;
    if (selection) {
      const moved = (p: { line: number; ch: number }) => ({ line: p.line + dir, ch: p.ch });
      selection.anchor = moved(selection.anchor);
      selection.head = moved(selection.head);
      selection.anchorMark = cm.setBookmark(selection.anchor);
      selection.headMark = cm.setBookmark(selection.head);
    }
  });
  Vim.noremap("J", ":slatemove down<CR>gv", "visual");
  Vim.noremap("K", ":slatemove up<CR>gv", "visual");

  Vim.defineAction("slateSurround", (cm, args, vim) => {
    const style = surroundStyleFor(args.selectedCharacter ?? "");
    if (!style) return;
    const view = (cm as unknown as CM).cm6;
    if (vim.visualMode) Vim.exitVisualMode(cm, false);
    surround(view, style);
    // A link's URL goes between the parentheses the cursor is on.
    if (style === "link" && view.state.sliceDoc(view.state.selection.main.head - 1, view.state.selection.main.head + 1) === "()")
      Vim.handleKey(cm, "i", "mapping");
  });
}

interface LastSelection {
  anchor: { line: number; ch: number };
  head: { line: number; ch: number };
  anchorMark: unknown;
  headMark: unknown;
}

/**
 * Moves 1-based lines `first`..`last` one line down (`dir` 1) or up (-1)
 * by moving the neighbouring line round them; false at the end of the Page.
 */
function moveLines(view: EditorView, first: number, last: number, dir: 1 | -1): boolean {
  const doc = view.state.doc;
  if (dir === 1 && last >= doc.lines) return false;
  if (dir === -1 && first <= 1) return false;
  if (dir === 1) {
    const below = doc.line(last + 1);
    view.dispatch({
      changes: [
        { from: doc.line(first).from, insert: below.text + "\n" },
        { from: doc.line(last).to, to: below.to },
      ],
    });
  } else {
    const above = doc.line(first - 1);
    view.dispatch({
      changes: [
        { from: above.from, to: doc.line(first).from },
        { from: doc.line(last).to, insert: "\n" + above.text },
      ],
    });
  }
  return true;
}

/** The Vim mode as the status bar shows it (lualine's names). */
export function modeName(mode: string, subMode?: string): string {
  if (mode === "visual") return subMode === "linewise" ? "V-LINE" : subMode === "blockwise" ? "V-BLOCK" : "VISUAL";
  return mode.toUpperCase();
}

/** Whether Vim is in normal mode with nothing typed towards a command yet. */
export function vimIdle(view: EditorView): boolean {
  const vim = getCM(view)?.state.vim;
  if (!vim || vim.insertMode || vim.visualMode) return false;
  const input = vim.inputState;
  return (
    !input.operator &&
    !input.motion &&
    input.keyBuffer.length === 0 &&
    input.prefixRepeat.length === 0 &&
    !input.registerName &&
    !getCM(view)?.state.dialog
  );
}

/** Whether the app may take a key now: Vim idle in normal mode, or in visual mode with nothing typed towards a command (the leader works on a selection). */
export function vimTakesAppKeys(view: EditorView): boolean {
  const vim = getCM(view)?.state.vim;
  if (!vim?.visualMode) return vimIdle(view);
  const input = vim.inputState;
  return !input.operator && !input.motion && input.keyBuffer.length === 0 && input.prefixRepeat.length === 0 && !input.registerName;
}

/** The lines (1-based) the Vim visual selection covers, or the cursor's line; whether it was visual. */
export function selectedLineRange(view: EditorView): { from: number; to: number; visual: boolean } {
  const vim = getCM(view)?.state.vim;
  if (vim?.visualMode) {
    const a = vim.sel.anchor.line + 1;
    const b = vim.sel.head.line + 1;
    return { from: Math.min(a, b), to: Math.max(a, b), visual: true };
  }
  const line = view.state.doc.lineAt(view.state.selection.main.head).number;
  return { from: line, to: line, visual: false };
}

/** Leaves Vim's visual mode, if it is in it. */
export function leaveVisual(view: EditorView): void {
  const cm = getCM(view);
  if (cm?.state.vim?.visualMode) Vim.exitVisualMode(cm as Parameters<typeof Vim.exitVisualMode>[0], false);
}

export function vimMode(view: EditorView): "normal" | "insert" | "visual" | null {
  const vim = getCM(view)?.state.vim;
  if (!vim) return null;
  return vim.insertMode ? "insert" : vim.visualMode ? "visual" : "normal";
}

/**
 * Keys Vim must see adjusted, before it handles them: <Esc> also clears the
 * search highlight; visual `p` keeps the register as it was.
 */
export function beforeVimKey(view: EditorView, e: KeyboardEvent): void {
  const cm = getCM(view);
  const mode = vimMode(view);
  if (!cm || !mode) return;
  if (e.key === "Escape" && mode === "normal") Vim.handleEx(cm as Parameters<typeof Vim.handleEx>[0], "nohlsearch");
  if (e.key === "p" && mode === "visual" && !e.metaKey && !e.ctrlKey) {
    const register = unnamed();
    const kept = { text: register.toString(), linewise: register.linewise, blockwise: register.blockwise };
    // Vim handles the key right after this handler returns.
    queueMicrotask(() => unnamed().setText(kept.text, kept.linewise, kept.blockwise));
  }
}

interface Register {
  toString(): string;
  setText(text: string, linewise?: boolean, blockwise?: boolean): void;
  linewise: boolean;
  blockwise: boolean;
}

function unnamed(): Register {
  return Vim.getRegisterController().unnamedRegister as unknown as Register;
}

/** The text last passed between the unnamed register and the system clipboard. */
let shared: string | null = null;

/** Takes the system clipboard into the unnamed register if it changed outside slate. */
export async function pullClipboard(): Promise<void> {
  let text: string;
  try {
    text = await api.clipboardText();
  } catch {
    return;
  }
  if (text === shared || text === "") return;
  shared = text;
  unnamed().setText(text, text.endsWith("\n"));
}

/** Puts the unnamed register on the system clipboard if a command changed it. */
export function pushClipboard(): void {
  const text = unnamed().toString();
  if (text === shared || text === "") return;
  shared = text;
  api.setClipboardText(text).catch(() => {});
}

/** Forgets what the clipboard held (tests start from a fresh register). */
export function resetClipboard(): void {
  shared = null;
}
