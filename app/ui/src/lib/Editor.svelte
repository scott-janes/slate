<script lang="ts">
  // CodeMirror 6 over one Page. Opening another Page (a new `page`) replaces
  // the document; settings and the frontmatter toggle reconfigure in place.
  import { isolateHistory } from "@codemirror/commands";
  import { Annotation, ChangeSet, EditorState, Prec, Text } from "@codemirror/state";
  import { EditorView, ViewPlugin } from "@codemirror/view";
  import { Vim, getCM } from "@replit/codemirror-vim";
  import { onDestroy, onMount, untrack } from "svelte";
  import type { Settings } from "./api";
  import { FLASH_MS, flashLines, jumpLine } from "./decorations";
  import { EditorConfig, type EditorStatus, diffChange } from "./editor";
  import { linkAt } from "./links";
  import {
    beforeVimKey,
    conflictKey,
    followLink,
    leaveVisual,
    modeName,
    pullClipboard,
    pushClipboard,
    selectedLineRange,
    toggleFrontmatter,
    vimTakesAppKeys,
  } from "./vimrc";
  import { outsideFrontmatter } from "./frontmatter";
  import type { ConflictAction } from "./editorKeys";
  import { wikiLinkCompletion } from "./wikiComplete";
  import { type GitInfo, setGitInfo } from "./gitsigns";

  interface Props {
    /** The open Page: a new object means a newly opened Page. */
    page: { path: string; text: string };
    editor: Settings["editor"];
    showFrontmatter: boolean;
    onchange: (path: string, text: string) => void;
    /** The first line in view (1-based) changed as the editor scrolled. */
    onscrollline?: (line: number) => void;
    /**
     * A key pressed in Vim normal mode with no command pending (the leader,
     * <C-h/j/k/l>): return true to take it from Vim.
     */
    onnormalkey?: (e: KeyboardEvent) => boolean;
    onstatus?: (status: EditorStatus) => void;
    /** The Space's Pages, offered after `[[`. */
    pages?: readonly string[];
    /** `gd` on a link: open the Page at Space-relative `path`. */
    onopenlink?: (path: string) => void;
    /** `zf`: show or hide the frontmatter. */
    ontogglefrontmatter?: () => void;
    /** `gd` `gR` `gK` while the conflict banner shows: true when it took the key. */
    onconflictkey?: (action: ConflictAction) => boolean;
    /**
     * An image was pasted or dropped: save it (through the core) and
     * resolve to its link from the Page, or null if it wasn't saved.
     */
    onimage?: (file: File) => Promise<string | null>;
    /** The Page at its last commit and its blame, for gitsigns (gutter marks, "Claude, 14m ago"). */
    git?: GitInfo | null;
  }

  let {
    page,
    editor,
    showFrontmatter,
    onchange,
    onscrollline,
    onnormalkey,
    onstatus,
    pages = [],
    onopenlink,
    ontogglefrontmatter,
    onconflictkey,
    onimage,
    git = null,
  }: Props = $props();

  /** Marks a change the core already wrote, so it isn't saved again. */
  const fromCore = Annotation.define<boolean>();

  let host: HTMLDivElement;
  let view: EditorView | undefined;
  const config = new EditorConfig();

  /** Core writes in flight: the text they started from and the edits made since. */
  interface CoreEdit {
    before: string;
    since: ChangeSet;
  }
  const inFlight = new Set<CoreEdit>();

  /** The image files among `files`, if any. */
  const imagesIn = (files: FileList | File[] | undefined | null): File[] =>
    Array.from(files ?? []).filter((f) => f.type.startsWith("image/"));

  /** Saves each image (through `onimage`) and inserts `![](link)` at `at`, in order. */
  async function insertImages(view: EditorView, files: File[], at: number) {
    for (const file of files) {
      const link = await onimage?.(file);
      if (!link || view.state.doc.length < at) continue;
      const insert = `![](${link})`;
      view.dispatch({ changes: { from: at, insert }, selection: { anchor: at + insert.length }, userEvent: "input.paste" });
      at += insert.length;
    }
  }

  /**
   * Keys for the app (the leader, focus moves; in normal mode, and in
   * visual mode so the leader acts on the selection) and the Vim tweaks
   * Vim must not see first; pasted and dropped images.
   */
  const beforeVim = Prec.highest(
    EditorView.domEventHandlers({
      keydown(e, view) {
        if (vimTakesAppKeys(view) && onnormalkey?.(e)) {
          e.preventDefault();
          return true;
        }
        beforeVimKey(view, e);
        return false;
      },
      paste(e, view) {
        const files = imagesIn(e.clipboardData?.files);
        if (!files.length || !onimage) return false;
        e.preventDefault();
        const { from, to } = view.state.selection.main;
        if (from !== to) view.dispatch({ changes: { from, to }, selection: { anchor: from } });
        void insertImages(view, files, from);
        return true;
      },
      drop(e, view) {
        const files = imagesIn(e.dataTransfer?.files);
        if (!files.length || !onimage) return false;
        e.preventDefault();
        let at = view.state.selection.main.head;
        try {
          at = view.posAtCoords({ x: e.clientX, y: e.clientY }) ?? at;
        } catch {
          // No layout to place the drop by (jsdom): the cursor it is.
        }
        void insertImages(view, files, at);
        return true;
      },
    }),
  );

  let mode = "";

  function report(view: EditorView) {
    // In visual mode Vim's cursor is its selection's head, not CodeMirror's.
    const vim = getCM(view)?.state.vim;
    if (vim?.visualMode) {
      onstatus?.({ mode, line: vim.sel.head.line + 1, column: vim.sel.head.ch + 1 });
      return;
    }
    const head = view.state.selection.main.head;
    const line = view.state.doc.lineAt(head);
    onstatus?.({ mode, line: line.number, column: head - line.from + 1 });
  }

  /** Follows the Vim mode and keeps the clipboard in step, across Vim being turned on and off. */
  const vimStatus = ViewPlugin.define((view) => {
    // Undefined until first attached; null without Vim.
    let attached: ReturnType<typeof getCM> | undefined;
    const attach = () => {
      const cm = getCM(view);
      if (cm === attached) return;
      attached = cm;
      mode = cm ? "NORMAL" : "";
      cm?.on("vim-mode-change", (e: { mode: string; subMode?: string }) => {
        mode = modeName(e.mode, e.subMode);
        report(view);
      });
      cm?.on("vim-command-done", () => queueMicrotask(pushClipboard));
      report(view);
    };
    // The Vim plugin may be set up after this one.
    queueMicrotask(attach);
    return {
      update(u) {
        attach();
        if (u.selectionSet || u.docChanged) report(u.view);
      },
    };
  });

  function stateFor(p: { path: string; text: string }): EditorState {
    inFlight.clear();
    return EditorState.create({
      doc: p.text,
      // The cursor starts on the first body line while the frontmatter is hidden.
      selection: { anchor: showFrontmatter ? 0 : outsideFrontmatter(Text.of(p.text.split(/\r\n?|\n/)), 0) },
      extensions: [
        beforeVim,
        vimStatus,
        config.extensions(editor, showFrontmatter),
        wikiLinkCompletion(() => pages),
        followLink.of((view) => void follow(view, p.path)),
        toggleFrontmatter.of(() => ontogglefrontmatter?.()),
        conflictKey.of((action) => onconflictkey?.(action) ?? false),
        EditorView.updateListener.of((update) => {
          if (!update.docChanged) return;
          for (const edit of inFlight) edit.since = edit.since.compose(update.changes);
          if (!update.transactions.some((t) => t.annotation(fromCore))) {
            onchange(p.path, update.state.doc.toString());
          }
        }),
      ],
    });
  }

  const focused = () => {
    if (editor.vim) void pullClipboard();
  };

  onMount(() => {
    view = new EditorView({ state: stateFor(page), parent: host });
    view.focus();
    focused();
    window.addEventListener("focus", focused);
    let last = 0;
    view.scrollDOM.addEventListener("scroll", () => {
      if (!view || !onscrollline) return;
      const block = view.lineBlockAtHeight(view.scrollDOM.scrollTop);
      const line = view.state.doc.lineAt(block.from).number;
      if (line !== last) onscrollline((last = line));
    });
  });

  export function focus() {
    view?.focus();
  }

  /** `gd` (and the editor menu's Open link): opens the Page the link under the cursor goes to; false if there's none. */
  function follow(v: EditorView, path: string): boolean {
    const head = v.state.selection.main.head;
    const line = v.state.doc.lineAt(head);
    const target = linkAt(line.text, head - line.from, path);
    if (target) onopenlink?.(target);
    return !!target;
  }

  /** The link under the cursor goes somewhere (the editor menu shows Open link). */
  export function linkUnderCursor(): boolean {
    if (!view) return false;
    const head = view.state.selection.main.head;
    const line = view.state.doc.lineAt(head);
    return !!linkAt(line.text, head - line.from, page.path);
  }

  /** What `gd` does: follows the link under the cursor. */
  export function followLinkAtCursor(): boolean {
    return !!view && follow(view, page.path);
  }

  /**
   * A right-click at (x, y): the cursor goes there, unless the point is
   * inside the selection (a visual selection stays, for Copy code block).
   */
  export function pointAt(x: number, y: number, target: EventTarget | null = null) {
    if (!view) return;
    let pos = view.posAtCoords({ x, y });
    const sel = view.state.selection.main;
    // The line clicked, as a check on the point (it must be on that line);
    // a right-click on the lines of a selection keeps it.
    const lineEl = target instanceof Element ? target.closest(".cm-line") : null;
    if (lineEl && view.contentDOM.contains(lineEl)) {
      const line = view.state.doc.lineAt(view.posAtDOM(lineEl));
      if (!sel.empty && line.from <= sel.to && line.to >= sel.from) return;
      if (pos === null || pos < line.from || pos > line.to) pos = line.from;
    }
    if (pos === null || (!sel.empty && pos >= sel.from && pos <= sel.to)) return;
    view.dispatch({ selection: { anchor: pos } });
  }

  let clearJump: ReturnType<typeof setTimeout> | undefined;

  /**
   * Puts the cursor at the start of 1-based `line` (clamped), scrolls it to
   * the middle and focuses the editor; a line below the first is
   * highlighted for a moment, so the eye finds it.
   */
  export function goToLine(line: number) {
    if (!view) return;
    const doc = view.state.doc;
    const at = doc.line(Math.max(1, Math.min(line, doc.lines))).from;
    view.dispatch({
      selection: { anchor: at },
      effects: [EditorView.scrollIntoView(at, { y: "center" }), jumpLine.of(line > 1 ? at : null)],
    });
    view.focus();
    // The editor is hidden outside WRITE and has only just been shown: its
    // own scroll can run before it has a size. Scroll once it is measured.
    view.requestMeasure({
      key: "goToLine",
      read: (v) => ({ top: v.lineBlockAt(at).top, height: v.scrollDOM.clientHeight }),
      write: ({ top, height }, v) => {
        v.scrollDOM.scrollTop = Math.max(0, top - height / 2);
      },
    });
    clearTimeout(clearJump);
    if (line > 1) clearJump = setTimeout(() => view?.dispatch({ effects: jumpLine.of(null) }), FLASH_MS * 2);
  }

  /** Starts typing where the cursor is: Vim's INSERT (`i`); without Vim the editor already types. */
  export function startInsert() {
    const cm = view ? getCM(view) : null;
    if (cm && !cm.state.vim?.insertMode) Vim.handleKey(cm, "i", "user");
    view?.focus();
  }

  /**
   * The lines (1-based) of the Vim visual selection, or the cursor's line,
   * with their text; leaves visual mode, as a yank does.
   */
  export function takeSelection(): { from: number; to: number; visual: boolean; text: string } | null {
    if (!view) return null;
    const range = selectedLineRange(view);
    const doc = view.state.doc;
    const text = doc.sliceString(doc.line(range.from).from, doc.line(range.to).to);
    leaveVisual(view);
    return { ...range, text };
  }

  /** The text in the editor now. */
  export function text(): string {
    return view?.state.doc.toString() ?? "";
  }

  /**
   * Starts a core write from the text as it is now (e.g. ticking a task):
   * edits made while it is in flight are kept, see `finishCoreEdit`. Given
   * `before`, the text on disk, what the editor has beside it counts as
   * made since.
   */
  export function startCoreEdit(before = text()): CoreEdit {
    const edit = { before, since: ChangeSet.of(diffChange(before, text()), before.length) };
    inFlight.add(edit);
    return edit;
  }

  /** Forgets a core write that won't be shown (the Page it was for has closed). */
  export function cancelCoreEdit(edit: CoreEdit) {
    inFlight.delete(edit);
  }

  /**
   * Shows `written`, the text the core wrote from `edit.before`, merged
   * with whatever was typed meanwhile. If something typed meanwhile touched
   * 1-based line `line` of the text it started from, nothing is merged and
   * this returns false: the typed text stays, with the core's text one undo
   * step back, so undo brings the core's write back rather than losing it.
   * Merged text isn't saved again unless it differs from what the core
   * wrote (the caller checks with `text()`).
   */
  export function finishCoreEdit(edit: CoreEdit, written: string, line?: number): boolean {
    inFlight.delete(edit);
    if (!view || view.state.doc.length !== edit.since.newLength) return false;
    if (line !== undefined) {
      const start = lineStart(edit.before, line);
      const end = start + (edit.before.split("\n")[line - 1]?.length ?? 0);
      if (edit.since.touchesRange(start, end)) {
        const mine = view.state.doc.toString();
        const selection = view.state.selection;
        view.dispatch({
          changes: diffChange(mine, written),
          annotations: [fromCore.of(true), isolateHistory.of("full")],
        });
        view.dispatch({ changes: diffChange(written, mine), selection, annotations: isolateHistory.of("full") });
        return false;
      }
    }
    const core = ChangeSet.of(diffChange(edit.before, written), edit.before.length);
    view.dispatch({ changes: core.map(edit.since), annotations: fromCore.of(true) });
    return true;
  }

  function lineStart(text: string, line: number): number {
    let at = 0;
    for (let n = 1; n < line; n++) at = text.indexOf("\n", at) + 1;
    return at;
  }

  let clearFlash: ReturnType<typeof setTimeout> | undefined;

  /**
   * Replaces the Page's text with `text` as one edit of the user's (Format):
   * only the changed part, so the cursor mostly stays; saved like typing and
   * undone with `u`. False if nothing changed.
   */
  export function applyText(text: string): boolean {
    if (!view) return false;
    const change = diffChange(view.state.doc.toString(), text);
    if (change.from === change.to && !change.insert) return false;
    view.dispatch({ changes: change, userEvent: "input.format" });
    return true;
  }

  /**
   * Shows `text`, the Page as changed outside slate: only the changed part
   * is replaced, so the cursor, scroll and undo history stay, and the
   * changed lines are highlighted for a moment. It isn't saved again.
   */
  export function reload(disk: string) {
    if (!view) return;
    const change = diffChange(view.state.doc.toString(), disk);
    if (change.from === change.to && !change.insert) return;
    view.dispatch({
      changes: change,
      effects: flashLines.of([{ from: change.from, to: change.from + change.insert.length }]),
      annotations: fromCore.of(true),
    });
    clearTimeout(clearFlash);
    clearFlash = setTimeout(() => view?.dispatch({ effects: flashLines.of([]) }), FLASH_MS);
  }

  onDestroy(() => {
    window.removeEventListener("focus", focused);
    clearTimeout(clearFlash);
    clearTimeout(clearJump);
    view?.destroy();
  });

  // The Page the view holds, so only a newly opened Page replaces it.
  let shown = untrack(() => page);
  $effect(() => {
    if (view && page !== shown) {
      shown = page;
      view.setState(stateFor(page));
      view.focus();
    }
  });

  // gitsigns: the base and blame for the open Page, as the app reads them.
  $effect(() => {
    const info = git;
    void page;
    if (view) view.dispatch({ effects: setGitInfo.of(info ?? { base: null, blame: [] }) });
  });

  $effect(() => {
    // Read both so the effect reruns when either changes.
    const settings = $state.snapshot(editor);
    const show = showFrontmatter;
    if (view) config.reconfigure(view, settings, show);
  });
</script>

<div class="h-full overflow-hidden" data-testid="editor" bind:this={host}></div>
