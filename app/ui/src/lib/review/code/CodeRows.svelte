<script lang="ts">
  // A file's inline diff in a code review: both line numbers, removed lines
  // above added ones with the changed words marked, and the unchanged lines
  // away from a change folded into "Show 40 lines" gaps. The rows are made
  // when a part of them is first drawn (`Lazy.svelte`). What a repository
  // holds is shown as text, never as HTML.
  import { SvelteSet } from "svelte/reactivity";
  import UnfoldVerticalIcon from "@lucide/svelte/icons/unfold-vertical";
  import type { CodeFile } from "../../api";
  import { inlineRows } from "../rows";
  import Lazy from "./Lazy.svelte";
  import { GAP, ROW, heightOf, rowOf, segmentsOf } from "./segments";

  interface Props {
    file: CodeFile;
    /** The hunk in hand, when this file is. */
    hunk: number | null;
    /** Every line, not only those around the changes. */
    whole: boolean;
  }
  let { file, hunk, whole }: Props = $props();

  /** The gaps opened, by their first row. */
  const open = new SvelteSet<number>();
  const segments = $derived(segmentsOf(file, open, whole));
  // Read only inside a drawn part: a derived nobody reads isn't computed.
  const rows = $derived(inlineRows(file.base, file.head, file.hunks));
  const current = $derived(hunk !== null && file.hunks[hunk] ? rowOf(file, hunk) : null);
  const marker = { same: " ", del: "-", add: "+" } as const;
</script>

<div class="code-rows" role="group" aria-label="Changes in {file.path}" style:--code-row="{ROW}px" style:--code-gap="{GAP}px">
  <div class="code-lines">
    {#each segments as s (`${s.kind}:${s.from}`)}
      {#if s.kind === "gap"}
        <button class="code-gap" onclick={() => open.add(s.from)}>
          <UnfoldVerticalIcon size={12} strokeWidth={1.5} aria-hidden="true" /> Show {s.to - s.from} unchanged lines
        </button>
      {:else}
        <Lazy height={heightOf(s)} now={current !== null && current >= s.from && current < s.to}>
          {#each rows.slice(s.from, s.to) as row, i (i)}
            <div
              class={["code-row", row.kind !== "same" && row.kind, row.hunk !== null && row.hunk === hunk && "current"]}
              data-kind={row.kind}
              data-current-hunk={s.from + i === current ? "" : undefined}
            >
              <span class="code-n">{row.kind === "del" ? row.n : (row.old ?? "")}</span>
              <span class="code-n">{row.kind === "del" ? "" : row.n}</span>
              <span class="code-mark">{marker[row.kind]}</span>
              <span class="code-text"
                >{#if row.pieces}{#each row.pieces as p, k (k)}<span class={p.changed ? "word" : undefined}>{p.text}</span>{/each}{:else}{row.text}{/if}</span
              >
            </div>
          {/each}
        </Lazy>
      {/if}
    {/each}
  </div>
</div>

<style>
  .code-rows {
    overflow-x: auto;
    font: 12.5px / var(--code-row) var(--font-mono);
  }
  /* As wide as the longest line, so a changed line's colour reaches its end. */
  .code-lines {
    width: max-content;
    min-width: 100%;
  }
  .code-row {
    display: flex;
    height: var(--code-row);
    white-space: pre;
    tab-size: 4;
  }
  .code-n {
    width: 44px;
    flex: none;
    padding-right: 8px;
    text-align: right;
    color: var(--chrome-muted);
    user-select: none;
  }
  .code-mark {
    width: 18px;
    flex: none;
    text-align: center;
    user-select: none;
  }
  .code-text {
    padding-right: 16px;
    color: var(--editor-fg);
  }
  .code-row.del {
    background: color-mix(in srgb, var(--diff-del) 16%, transparent);
  }
  .code-row.del .code-mark {
    color: var(--diff-del);
  }
  .code-row.add {
    background: color-mix(in srgb, var(--diff-add) 13%, transparent);
  }
  .code-row.add .code-mark {
    color: var(--diff-add);
  }
  .code-row.current {
    box-shadow: inset 3px 0 0 var(--diff-change);
  }
  .word {
    border-radius: 2px;
  }
  .del .word {
    background: color-mix(in srgb, var(--diff-del) 35%, transparent);
  }
  .add .word {
    background: color-mix(in srgb, var(--diff-add) 32%, transparent);
  }
  .code-gap {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: var(--code-gap);
    padding-left: 30px;
    background: var(--hover);
    color: var(--chrome-muted);
    font: 11px / var(--code-gap) var(--font-ui);
  }
  .code-gap:hover {
    background: var(--select);
    color: var(--chrome-fg);
  }
</style>
