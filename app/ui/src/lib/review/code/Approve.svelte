<script lang="ts">
  // Approve's question, when open comments hold it up: which ones (a click
  // closes the question and goes there), Approve anyway (`y`) or Cancel
  // (`n`, <esc>). The keys are `APPROVE_KEYS`; no other reaches the code
  // review under it.
  import { dispatchKey, keysOf } from "../../keymap";
  import type { CodeStore } from "./codeStore.svelte";
  import { APPROVE_KEYS } from "./keys";
  import { type Thread, whereOf } from "./threads";

  interface Props {
    code: CodeStore;
    comments: Thread[];
    /** Gives the code review its keys back. */
    onclose: () => void;
  }
  let { code, comments, onclose }: Props = $props();

  const where = ({ comment: { location } }: Thread) =>
    location === null ? "The whole change" : location.line === null ? location.path : `${location.path}, ${whereOf(location)}`;

  function cancel() {
    onclose();
    code.approval.cancel();
  }

  function approve() {
    onclose();
    void code.approval.confirm();
  }

  function show(thread: Thread) {
    cancel();
    code.showThread(thread);
  }

  function key(e: KeyboardEvent) {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    e.stopPropagation();
    if (dispatchKey(APPROVE_KEYS, { approve, cancel }, e)) e.preventDefault();
  }
</script>

<div class="scrim z-40 flex items-start justify-center pt-[18vh]" role="presentation" onclick={cancel}>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="approve-title"
    aria-describedby="approve-why"
    tabindex="-1"
    class="dialog w-[520px] overflow-hidden"
    onclick={(e) => e.stopPropagation()}
    onkeydown={key}
    {@attach (n) => n.focus()}
  >
    <header class="px-4 pt-4 pb-3">
      <h2 class="pane-title" id="approve-title">Approve with {comments.length === 1 ? "an open comment" : `${comments.length} open comments`}?</h2>
      <p class="mt-0.5 text-xs text-chrome-muted" id="approve-why">Once it is Done, no agent acts on {comments.length === 1 ? "it" : "them"}.</p>
    </header>
    <ul class="max-h-72 overflow-y-auto border-t border-chrome-border p-1.5" aria-label="Open comments">
      {#each comments as thread (thread.key)}
        <li>
          <button class="row approve-comment" title="Go to this comment" onclick={() => show(thread)}>
            <span class="approve-where">{where(thread)}</span>
            <span class="w-full truncate">{thread.comment.text.split("\n")[0]}</span>
          </button>
        </li>
      {/each}
    </ul>
    <footer class="flex items-center justify-end gap-2 border-t border-chrome-border px-4 py-3">
      <button class="btn btn-quiet" data-action="code-approve.cancel" onclick={cancel}>Cancel <kbd aria-hidden="true">{keysOf(APPROVE_KEYS, "cancel")}</kbd></button>
      <button class="btn btn-primary" data-action="code-approve.approve" onclick={approve}>Approve anyway <kbd aria-hidden="true">{keysOf(APPROVE_KEYS, "approve")}</kbd></button>
    </footer>
  </div>
</div>

<style>
  .approve-comment {
    height: auto;
    flex-direction: column;
    align-items: flex-start;
    gap: 0;
    padding-block: 6px;
  }
  .approve-where {
    width: 100%;
    overflow: hidden;
    color: var(--chrome-muted);
    font: 11px/16px var(--font-mono);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
