<script lang="ts">
  // After Request changes, when no agent was started: why, and the prompt to
  // paste. It stays until it is closed (a click beside it doesn't): nobody is
  // on the ticket until the prompt is pasted.
  import type { Changes } from "./changes.svelte";

  interface Props {
    changes: Changes;
    held: NonNullable<Changes["held"]>;
    /** Gives REVIEW its keys back. */
    onclose: () => void;
  }
  let { changes, held, onclose }: Props = $props();

  function close() {
    onclose();
    changes.dismiss();
  }

  function key(e: KeyboardEvent) {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    e.stopPropagation();
    if (e.key !== "Escape") return;
    e.preventDefault();
    close();
  }
</script>

<div class="scrim z-40 flex items-start justify-center pt-[18vh]" role="presentation">
  <div
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="held-title"
    aria-describedby="held-why"
    tabindex="-1"
    class="dialog w-[560px] overflow-hidden"
    onkeydown={key}
    {@attach (n) => n.focus()}
  >
    <header class="px-4 pt-4 pb-3">
      <h2 class="pane-title" id="held-title">No agent was started</h2>
      <div class="mt-1 space-y-1.5 text-xs text-chrome-muted" id="held-why">
        <p>{held.held}.</p>
        <p>
          Your comments on {held.title} are saved and it is in Doing, but nobody acts on them until you paste this prompt into that session, or into a
          new one in the project's folder.
        </p>
      </div>
    </header>
    <pre class="prompt" aria-label="Prompt">{held.prompt}</pre>
    <footer class="flex items-center justify-end gap-2 border-t border-chrome-border px-4 py-3">
      <button class="btn btn-quiet" onclick={close}>Close <kbd aria-hidden="true">&lt;esc&gt;</kbd></button>
      <button class="btn btn-primary" onclick={() => void changes.copy()}>Copy prompt</button>
    </footer>
  </div>
</div>

<style>
  .prompt {
    max-height: 30vh;
    overflow-y: auto;
    border-top: 1px solid var(--chrome-border);
    padding: 12px 16px;
    font: 12px/18px var(--font-mono);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
</style>
