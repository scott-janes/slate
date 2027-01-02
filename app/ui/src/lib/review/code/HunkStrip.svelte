<script lang="ts">
  // Hunks' strip: a square for each change, in order, with what became of it,
  // and a dot when it has open comments; a click goes to it. A wider space is
  // between two files. Hundreds wrap into a few rows that scroll, and the one
  // in hand stays in view.
  import { pressing } from "../../press";
  import type { CodeStore } from "./codeStore.svelte";
  import type { State } from "./hunks.svelte";

  let { code }: { code: CodeStore } = $props();
  const hunks = $derived(code.hunks);

  const MARKS: Record<State, string> = { fine: "✓", skipped: "–", commented: "c", unseen: "" };
  const SAYS: Record<State, string> = { fine: "fine", skipped: "skipped", commented: "commented", unseen: "not looked at" };

  function name(at: number): string {
    const open = hunks.openOn(at);
    return `${hunks.all[at].where}: ${SAYS[hunks.states[at]]}${open ? `, ${open} open ${open === 1 ? "comment" : "comments"}` : ""}`;
  }

  let strip = $state<HTMLElement>();
  $effect(() => {
    void hunks.at;
    strip?.querySelector("[aria-current=true]")?.scrollIntoView?.({ block: "nearest" });
  });
</script>

<div class="strip-bar">
  <nav class="strip" aria-label="Hunks" bind:this={strip}>
    {#each hunks.all as hunk, at (at)}
      {const current = $derived(at === hunks.at && !hunks.done)}
      <button
        class={["square", hunks.states[at], hunks.openOn(at) && "open", at && hunks.all[at - 1].file !== hunk.file && "next-file"]}
        aria-current={current}
        aria-label={name(at)}
        title={name(at)}
        tabindex={at === hunks.at ? 0 : -1}
        onclick={() => hunks.goTo(hunk)}>{MARKS[hunks.states[at]]}</button
      >
    {/each}
  </nav>
  <span class="strip-at" data-testid="hunk-at">{hunks.done ? "" : `${hunks.at + 1} of `}{hunks.all.length}</span>
  {#if hunks.closed.length}
    <button class="btn btn-quiet btn-sm" title="Their hunks come after these: going on past the last one opens the next commit too" onclick={() => hunks.openCommit()}
      >{hunks.closed.length} more {hunks.closed.length === 1 ? "commit" : "commits"}</button
    >
  {/if}
  <span class="flex-1"></span>
  {#if hunks.done}
    <button class="btn btn-quiet btn-sm" title="The hunk you were at ([c)" onclick={pressing("[c")}>Back to the hunk</button>
  {:else}
    <button class="btn btn-quiet btn-sm" title="What you said of each hunk, and how the review ends" onclick={() => hunks.finish()}>Summary</button>
  {/if}
</div>

<style>
  .strip-bar {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px 12px;
    padding: 6px 18px;
    border-bottom: var(--line);
    font-size: var(--text-xs);
  }
  .strip {
    display: flex;
    flex-wrap: wrap;
    gap: 3px;
    max-height: 64px;
    overflow-y: auto;
    padding: 2px;
  }
  .square {
    position: relative;
    width: 16px;
    height: 16px;
    flex: none;
    border: 1px solid var(--chrome-muted);
    border-radius: 3px;
    color: var(--chrome-fg);
    font: 600 10px/14px var(--font-ui);
    text-align: center;
  }
  .square:hover {
    background: var(--hover);
  }
  .square.next-file {
    margin-left: 7px;
  }
  .square.fine {
    border-color: var(--diff-add);
    background: color-mix(in srgb, var(--diff-add) 24%, transparent);
  }
  .square.commented {
    border-color: var(--chrome-accent);
    background: color-mix(in srgb, var(--chrome-accent) 24%, transparent);
  }
  .square.skipped {
    border-style: dashed;
  }
  .square[aria-current="true"] {
    outline: 2px solid var(--chrome-accent);
    outline-offset: 1px;
  }
  .square.open::after {
    position: absolute;
    top: -2px;
    right: -2px;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--chrome-accent);
    content: "";
  }
  .strip-at {
    flex: none;
    color: var(--chrome-muted);
    font-variant-numeric: tabular-nums;
  }
  .strip-bar > :global(button) {
    flex: none;
  }
</style>
