<script lang="ts">
  // A changed file's viewed tick (`v` on the file in hand), in the file
  // list and in the file's header.
  import CheckIcon from "@lucide/svelte/icons/check";
  import type { CodeFile } from "../../api";
  import type { CodeStore } from "./codeStore.svelte";

  interface Props {
    code: CodeStore;
    file: CodeFile;
    at: number;
    /** Says "Viewed" beside the box. */
    label?: boolean;
  }
  let { code, file, at, label = false }: Props = $props();

  const viewed = $derived(code.isViewed(file));
</script>

<button
  class="viewed"
  role="checkbox"
  aria-checked={viewed}
  aria-label="Viewed: {file.path}"
  title={viewed ? "Viewed (v)" : "Mark as viewed (v)"}
  data-action="code-review.viewed"
  onclick={() => void code.toggleViewed(at)}
>
  <span class="box">{#if viewed}<CheckIcon size={11} strokeWidth={2.5} aria-hidden="true" />{/if}</span>
  {#if label}Viewed{/if}
</button>

<style>
  .viewed {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 6px;
    height: 24px;
    color: var(--chrome-muted);
    font-size: var(--text-xs);
  }
  .viewed:hover {
    color: var(--chrome-fg);
  }
  .box {
    display: grid;
    width: 14px;
    height: 14px;
    place-items: center;
    border: 1px solid var(--chrome-muted);
    border-radius: 3px;
  }
  .viewed[aria-checked="true"] .box {
    border-color: var(--chrome-accent);
    background: var(--chrome-accent);
    color: var(--chrome-accent-fg);
  }
</style>
