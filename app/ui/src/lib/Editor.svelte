<script lang="ts">
  // CodeMirror 6 over one Page. Opening another Page (a new `page`) replaces
  // the document; settings and the frontmatter toggle reconfigure in place.
  import { EditorState } from "@codemirror/state";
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
  }

  let { page, editor, showFrontmatter, onchange }: Props = $props();

  let host: HTMLDivElement;
  let view: EditorView | undefined;
  const config = new EditorConfig();

  function stateFor(p: { path: string; text: string }): EditorState {
    return EditorState.create({
      doc: p.text,
      extensions: [
        config.extensions(editor, showFrontmatter),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) onchange(p.path, update.state.doc.toString());
        }),
      ],
    });
  }

  onMount(() => {
    view = new EditorView({ state: stateFor(page), parent: host });
    view.focus();
  });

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
