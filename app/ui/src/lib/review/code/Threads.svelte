<script lang="ts">
  // The comments of a code review that are in one place (under a line, in a
  // file's header, above the files), and the box for a new one there.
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
</script>

<div class="code-threads">
  {#each threads as thread (thread.key)}
    <ThreadView {code} {thread} />
  {/each}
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
</style>
