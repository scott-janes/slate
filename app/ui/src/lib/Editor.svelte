<script lang="ts">
  // CodeMirror 6 over one Page. Opening another Page (a new `page`) replaces
  // the document; settings and the frontmatter toggle reconfigure in place.
  import { Annotation, ChangeSet, EditorState } from "@codemirror/state";
  import { EditorView } from "@codemirror/view";
  import { onDestroy, onMount, untrack } from "svelte";
  import type { Settings } from "./api";
  import { FLASH_MS, flashLines } from "./decorations";
  import { EditorConfig, diffChange } from "./editor";

  interface Props {
    /** The open Page: a new object means a newly opened Page. */
    page: { path: string; text: string };
    editor: Settings["editor"];
    showFrontmatter: boolean;
    onchange: (path: string, text: string) => void;
    /** The first line in view (1-based) changed as the editor scrolled. */
    onscrollline?: (line: number) => void;
  }

  let { page, editor, showFrontmatter, onchange, onscrollline }: Props = $props();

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

  function stateFor(p: { path: string; text: string }): EditorState {
    inFlight.clear();
    return EditorState.create({
      doc: p.text,
      extensions: [
        config.extensions(editor, showFrontmatter),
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

  onMount(() => {
    view = new EditorView({ state: stateFor(page), parent: host });
    view.focus();
    let last = 0;
    view.scrollDOM.addEventListener("scroll", () => {
      if (!view || !onscrollline) return;
      const block = view.lineBlockAtHeight(view.scrollDOM.scrollTop);
      const line = view.state.doc.lineAt(block.from).number;
      if (line !== last) onscrollline((last = line));
    });
  });

  /** The text in the editor now. */
  export function text(): string {
    return view?.state.doc.toString() ?? "";
  }

  /**
   * Starts a core write from the text as it is now (e.g. ticking a task):
   * edits made while it is in flight are kept, see `finishCoreEdit`.
   */
  export function startCoreEdit(): CoreEdit {
    const edit = { before: text(), since: ChangeSet.empty(view?.state.doc.length ?? 0) };
    inFlight.add(edit);
    return edit;
  }

  /**
   * Shows `written`, the text the core wrote from `edit.before`, merged
   * with whatever was typed meanwhile. If something typed meanwhile touched
   * 1-based line `line` of the text it started from, nothing is merged and
   * this returns false. Merged text isn't saved again unless it differs
   * from what the core wrote (the caller checks with `text()`).
   */
  export function finishCoreEdit(edit: CoreEdit, written: string, line?: number): boolean {
    inFlight.delete(edit);
    if (!view || view.state.doc.length !== edit.since.newLength) return false;
    if (line !== undefined) {
      const start = lineStart(edit.before, line);
      const end = start + (edit.before.split("\n")[line - 1]?.length ?? 0);
      if (edit.since.touchesRange(start, end)) return false;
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
    clearTimeout(clearFlash);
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

  $effect(() => {
    // Read both so the effect reruns when either changes.
    const settings = $state.snapshot(editor);
    const show = showFrontmatter;
    if (view) config.reconfigure(view, settings, show);
  });
</script>

<div class="h-full overflow-hidden" data-testid="editor" bind:this={host}></div>
