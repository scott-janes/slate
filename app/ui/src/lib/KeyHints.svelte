<script lang="ts">
  // Key hints that can be clicked: each `[keys, label]` shows its keys and
  // what they do, and a click presses the key (`press.ts`), so it runs
  // exactly what the key runs, from where the key would. A hint with
  // alternatives (`j/k`, `h l`, `[ ]`) has a button per key; a hint with one
  // is a single button, label and all. Used inside the hint footers
  // (`.hint-footer`), the Board's hint line and the hunk float.
  import { hintKeys, pressFrom } from "./press";

  interface Props {
    hints: [string, string][];
    /** Classes for each hint (the footers lay them out themselves). */
    itemClass?: string;
  }

  let { hints, itemClass = "inline-flex items-center gap-1.5" }: Props = $props();

  const sep = (shown: string) => (shown.includes("/") && shown !== "/" ? "/" : " ");
  /** How one alternative shows: as the hint wrote it. */
  const showKey = (k: string) => k;

  function click(e: MouseEvent, keys: string) {
    pressFrom(e.currentTarget as HTMLElement, keys);
  }
</script>

{#each hints.map(([shown, label]) => ({ shown, label, keys: hintKeys(shown) })) as { shown, label, keys }, i (`${i}:${shown}`)}
  {#if keys.length === 1}
    <button
      type="button"
      tabindex="-1"
      class={["hint-key", itemClass]}
      data-keys={keys[0]}
      title="{label} ({shown})"
      onmousedown={(e) => e.preventDefault()}
      onclick={(e) => click(e, keys[0])}><kbd>{shown}</kbd> {label}</button
    >{" "}
  {:else}
    <span class={itemClass}
      ><span class="inline-flex items-center"
        >{#each keys as k, j (j)}{#if j}<span class="text-chrome-muted">{sep(shown)}</span>{/if}<button
            type="button"
            tabindex="-1"
            class="hint-key"
            data-keys={k}
            title="{label} ({k})"
            onmousedown={(e) => e.preventDefault()}
            onclick={(e) => click(e, k)}><kbd>{showKey(k)}</kbd></button
          >{/each}</span
      > {label}</span
    >{" "}
  {/if}
{/each}
