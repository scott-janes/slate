<script lang="ts">
  // The comments of a code review that are in one place (under a line, in a
  // file's header, above the files), and the box for a new one there. Resolved
  // ones are one line together, after the open ones, until they are shown:
  // after a few rounds most are.
  import CheckIcon from "@lucide/svelte/icons/check";
  import CommentBox from "./CommentBox.svelte";
  import ThreadView from "./Thread.svelte";
  import type { Box, CodeStore } from "./codeStore.svelte";
  import type { Thread } from "./threads";

  interface Props {
    code: CodeStore;
    threads: Thread[];
    box: Box | null;
  }
  let { code, threads, box }: Props = $props();

  const resolved = $derived(threads.filter((t) => t.comment.resolved));
  const many = $derived(resolved.length > 1);
  let shown = $state(false);
  const listed = $derived(many ? [...threads.filter((t) => !t.comment.resolved), ...(shown ? resolved : [])] : threads);
</script>

<div class="code-threads">
  {#each listed as thread (thread.key)}
    <ThreadView {code} {thread} />
  {/each}
  {#if many}
    <div class="threads-resolved">
      <CheckIcon size={14} strokeWidth={1.5} class="shrink-0" aria-hidden="true" />
      {resolved.length} resolved comments
      <button class="btn btn-quiet btn-sm" aria-expanded={shown} onclick={() => (shown = !shown)}>{shown ? "Hide" : "Show"}</button>
    </div>
  {/if}
  {#if box}
    {#key box.key}
      <div class="panel"><CommentBox {code} {box} /></div>
    {/key}
  {/if}
</div>

<style>
  .code-threads {
    display: flex;
    max-width: 760px;
    flex-direction: column;
    gap: 8px;
    padding: 8px 12px;
    font: var(--text-sm) / 20px var(--font-ui);
    white-space: normal;
  }
  .threads-resolved {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-left: 12px;
    color: var(--chrome-muted);
    font-size: var(--text-xs);
  }
</style>
