<script lang="ts">
  // CodeMirror 6 over one Page. Opening another Page (a new `page`) replaces
  // the document; settings and the frontmatter toggle reconfigure in place.
  import { Annotation, EditorState } from "@codemirror/state";
  import { EditorView } from "@codemirror/view";
  import { onDestroy, onMount, untrack } from "svelte";
  import type { Settings } from "./api";
  import { EditorConfig } from "./editor";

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

  function stateFor(p: { path: string; text: string }): EditorState {
    return EditorState.create({
      doc: p.text,
      extensions: [
        config.extensions(editor, showFrontmatter),
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !update.transactions.some((t) => t.annotation(fromCore))) {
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

  /**
   * Shows `text`, which the core has written (e.g. a task ticked in the
   * preview): only the changed part is replaced, so the cursor, scroll and
   * undo history stay, and it isn't saved again.
   */
  export function replaceText(text: string) {
    if (!view) return;
    const old = view.state.doc.toString();
    if (old === text) return;
    let from = 0;
    while (from < old.length && from < text.length && old[from] === text[from]) from++;
    let end = 0;
    while (
      end < old.length - from &&
      end < text.length - from &&
      old[old.length - 1 - end] === text[text.length - 1 - end]
    )
      end++;
    view.dispatch({
      changes: { from, to: old.length - end, insert: text.slice(from, text.length - end) },
      annotations: fromCore.of(true),
    });
  }

  onDestroy(() => view?.destroy());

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
