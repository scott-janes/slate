<script lang="ts">
  // What a language server says of the symbol under the mouse: above it, or
  // below when there is more room, and always inside the window. The mouse can
  // go into it to select its text or scroll it. What it says comes from the
  // repository: it is drawn as text, its code in the code's colours. Its
  // button goes to where the symbol is defined, as `gd` does.
  import { tick } from "svelte";
  import { linesOf } from "../../diff";
  import { keysHere } from "../../platform";
  import CodeText from "./CodeText.svelte";
  import type { Highlights } from "./highlight.svelte";
  import type { Hovers, Tip } from "./hovers.svelte";

  interface Props {
    hovers: Hovers;
    tip: Tip;
    highlights: Highlights;
    ondefinition: () => void;
  }
  let { hovers, tip, highlights, ondefinition }: Props = $props();

  /** Clear of the window's edges (px). */
  const EDGE = 8;
  let host = $state<HTMLElement>();
  let place = $state.raw({ left: 0, top: 0, height: 0 });

  $effect(() => {
    const { box } = tip;
    const above = box.top - EDGE;
    const below = window.innerHeight - box.bottom - EDGE;
    place = { left: box.left, top: box.bottom, height: Math.max(above, below) };
    void tick().then(() => {
      if (!host) return;
      const { width, height } = host.getBoundingClientRect();
      const up = height <= above || above > below;
      place = {
        left: Math.max(EDGE, Math.min(box.left, window.innerWidth - width - EDGE)),
        top: up ? box.top - Math.min(height, above) : box.bottom,
        height: up ? above : below,
      };
    });
  });
</script>

<div
  class="dialog hover-tip"
  role="tooltip"
  bind:this={host}
  style:left="{place.left}px"
  style:top="{place.top}px"
  style:max-height="min(320px, {place.height}px)"
  onmouseenter={() => hovers.stay()}
  onmouseleave={() => hovers.leave()}
>
  {#each tip.parts as part, i (i)}
    {#if part.kind === "code"}
      {const tinted = $derived(highlights.of(`hover.${part.language}`, part.code))}
      <pre>{#each linesOf(part.code) as line, n (n)}<div><CodeText text={line} tints={tinted.lines[n]} /></div>{/each}</pre>
    {:else}
      <p>{part.text}</p>
    {/if}
  {/each}
  <div class="flex">
    <button
      class="btn btn-quiet btn-sm"
      data-action="code-review.definition"
      title="Open the file this is defined in, at its line (gd, or {keysHere('⌘')}-click)"
      onclick={ondefinition}>Go to definition <kbd>gd</kbd></button
    >
  </div>
</div>

<style>
  .hover-tip {
    position: fixed;
    z-index: 30;
    max-width: min(640px, calc(100vw - 16px));
    overflow: auto;
    border-radius: 8px;
    padding: 8px 12px;
    font-size: var(--text-xs);
    user-select: text;
  }
  .hover-tip > * + * {
    margin-top: 8px;
    border-top: var(--line);
    padding-top: 8px;
  }
  pre {
    font: 12px/18px var(--font-mono);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    tab-size: 4;
  }
  pre > div {
    min-height: 18px;
  }
  p {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    color: var(--chrome-fg);
  }
</style>
