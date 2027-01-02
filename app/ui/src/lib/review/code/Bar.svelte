<script lang="ts">
  // A row of buttons over what Hunks or Tour shows, or (`end`) under it.
  import type { Snippet } from "svelte";

  interface Props {
    end?: boolean;
    /** What its buttons are about. */
    label: string;
    children: Snippet;
  }
  let { end = false, label, children }: Props = $props();
</script>

<div class={["bar", end && "end"]} role="toolbar" aria-label={label}>{@render children()}</div>

<style>
  .bar {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px 12px;
    padding: 6px 18px;
    border-bottom: var(--line);
    font-size: var(--text-xs);
  }
  .bar > :global(button) {
    flex: none;
  }
  .bar.end {
    flex-wrap: wrap;
    gap: 6px 8px;
    padding-block: 8px;
    border-top: var(--line);
    border-bottom: 0;
  }
</style>
