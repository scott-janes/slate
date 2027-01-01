<script lang="ts">
  // The text of a line of code: its changed words marked, the rest in its
  // colours. Only text, and nothing but the line's: a column is an offset in it.
  import type { Piece } from "../../diff";
  import { type Tint, coloured } from "./highlight.svelte";

  interface Props {
    text: string;
    pieces?: Piece[];
    tints?: Tint[];
  }
  let { text, pieces, tints }: Props = $props();
</script>

<span class="code-text"
  >{#each coloured(text, pieces, tints) as run, i (i)}{#if run.changed || run.color}<span class={run.changed ? "word" : undefined} style:color={run.color}>{run.text}</span
      >{:else}{run.text}{/if}{/each}</span
>

<style>
  .code-text {
    padding-right: 16px;
    color: var(--editor-fg);
  }
  .word {
    border-radius: 2px;
  }
  :global(.del) .word {
    background: color-mix(in srgb, var(--diff-del) 35%, transparent);
  }
  :global(.add) .word {
    background: color-mix(in srgb, var(--diff-add) 32%, transparent);
  }
</style>
