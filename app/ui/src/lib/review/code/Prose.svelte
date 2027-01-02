<script lang="ts">
  // What an agent wrote for the user, as text, never as HTML (`prose.ts`).
  import { partsOf, spansOf } from "./prose";

  let { text }: { text: string } = $props();
</script>

<div class="prose-text">
  {#each partsOf(text) as part, i (i)}
    {#if part.kind === "code"}
      <pre>{part.text}</pre>
    {:else}
      <p class={part.kind}>{#each spansOf(part.text) as span, n (n)}{#if span.code}<code>{span.text}</code>{:else}{span.text}{/if}{/each}</p>
    {/if}
  {/each}
</div>

<style>
  .prose-text {
    display: flex;
    flex-direction: column;
    gap: 10px;
    overflow-wrap: anywhere;
    user-select: text;
  }
  .item {
    padding-left: 14px;
    text-indent: -12px;
  }
  .item + .item {
    margin-top: -6px;
  }
  .heading {
    font-weight: 600;
  }
  code,
  pre {
    border-radius: 4px;
    background: var(--hover);
    font-family: var(--font-mono);
    font-size: 0.92em;
  }
  code {
    padding: 1px 4px;
    text-indent: 0;
  }
  pre {
    padding: 8px 10px;
    white-space: pre-wrap;
    tab-size: 4;
  }
</style>
