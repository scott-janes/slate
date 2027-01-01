<script lang="ts">
  // A file's inline diff in a code review: both line numbers, removed lines
  // above added ones with the changed words marked, and the unchanged lines
  // away from a change folded into "Show 40 lines" gaps. The rows are made
  // when a part of them is first drawn (`Lazy.svelte`); the comments under a
  // row are always there, so their height is never guessed. A click takes a
  // line in hand; the line in hand, and the one under the mouse, have a
  // button to comment on them. What a repository holds is shown as text,
  // never as HTML.
  import PlusIcon from "@lucide/svelte/icons/plus";
  import UnfoldVerticalIcon from "@lucide/svelte/icons/unfold-vertical";
  import type { CodeFile } from "../../api";
  import { inlineRows } from "../rows";
  import Lazy from "./Lazy.svelte";
  import type { CodeStore } from "./codeStore.svelte";
  import { GAP, ROW, heightOf } from "./segments";
  import Threads from "./Threads.svelte";

  interface Props {
    code: CodeStore;
    file: CodeFile;
    /** Its place in the change. */
    at: number;
  }
  let { code, file, at }: Props = $props();

  const segments = $derived(code.segmentsAt(at));
  const said = $derived(code.saidOn(at).rows);
  /** The hunk and the row in hand, when this file is. */
  const hunk = $derived(code.file === at ? code.hunk : null);
  const inHand = $derived(code.file === at ? code.row : null);
  let hovered = $state<number | null>(null);
  // Read only inside a drawn part: a derived nobody reads isn't computed.
  const rows = $derived(inlineRows(file.base, file.head, file.hunks));
  const marker = { same: " ", del: "-", add: "+" } as const;

  const rowUnder = (e: Event): number | null => {
    const row = (e.target as HTMLElement).closest<HTMLElement>("[data-row]")?.dataset.row;
    return row === undefined ? null : Number(row);
  };
  function click(e: MouseEvent) {
    const row = rowUnder(e);
    // Not at the end of selecting some of the text.
    if (row !== null && (getSelection()?.isCollapsed ?? true)) code.goToLine(at, row);
  }
  function comment(row: number) {
    code.goToLine(at, row);
    code.comment();
  }
</script>

<div class="code-rows" role="group" aria-label="Changes in {file.path}" style:--code-row="{ROW}px" style:--code-gap="{GAP}px">
  <!-- The keys move the line in hand (`j` `k`): a click is the mouse's way. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions, a11y_mouse_events_have_key_events -->
  <div class="code-lines" onclick={click} onmouseover={(e) => (hovered = rowUnder(e))} onmouseleave={() => (hovered = null)}>
    {#each segments as s (`${s.kind}:${s.from}`)}
      {#if s.kind === "gap"}
        <button class="code-gap" onclick={() => code.showMore(file, { gap: s })}>
          <UnfoldVerticalIcon size={12} strokeWidth={1.5} aria-hidden="true" /> Show {s.to - s.from} unchanged lines
        </button>
      {:else}
        <Lazy height={heightOf(s)} now={inHand !== null && inHand >= s.from - 1 && inHand < s.to}>
          {#each rows.slice(s.from, s.to) as row, i (i)}
            {const here = $derived(s.from + i)}
            <div
              class={["code-row", row.kind !== "same" && row.kind, row.hunk !== null && row.hunk === hunk && "current", here === inHand && "in-hand"]}
              data-kind={row.kind}
              data-row={here}
              data-in-hand={here === inHand ? "" : undefined}
            >
              {#if here === inHand || here === hovered}
                <button
                  class="code-add"
                  aria-label="Comment on this line"
                  title="Comment on this line (c)"
                  data-action="code-review.comment"
                  onclick={(e) => {
                    e.stopPropagation();
                    comment(here);
                  }}><PlusIcon size={12} strokeWidth={2.5} aria-hidden="true" /></button
                >
              {/if}
              <span class="code-n">{row.kind === "del" ? row.n : (row.old ?? "")}</span>
              <span class="code-n">{row.kind === "del" ? "" : row.n}</span>
              <span class="code-mark">{marker[row.kind]}</span>
              <span class="code-text"
                >{#if row.pieces}{#each row.pieces as p, k (k)}<span class={p.changed ? "word" : undefined}>{p.text}</span>{/each}{:else}{row.text}{/if}</span
              >
            </div>
          {/each}
        </Lazy>
        {const under = $derived(said.get(s.to - 1))}
        {const box = $derived(code.boxAt(at, s.to - 1))}
        {#if under || box}
          <div class="code-said"><Threads {code} threads={under ?? []} {box} /></div>
        {/if}
      {/if}
    {/each}
  </div>
</div>

<style>
  .code-rows {
    container-type: inline-size;
    overflow-x: auto;
    font: 12.5px / var(--code-row) var(--font-mono);
  }
  /* As wide as the longest line, so a changed line's colour reaches its end. */
  .code-lines {
    width: max-content;
    min-width: 100%;
  }
  .code-row {
    position: relative;
    display: flex;
    /* Clear of the file's header, which stays on top. */
    scroll-margin: 44px 0 24px;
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
  .code-row.in-hand {
    outline: 1px solid color-mix(in srgb, var(--chrome-accent) 55%, transparent);
    outline-offset: -1px;
  }
  .code-add {
    position: absolute;
    top: 1px;
    left: 4px;
    display: grid;
    width: 18px;
    height: 18px;
    place-items: center;
    border-radius: 4px;
    background: var(--chrome-accent);
    color: var(--chrome-accent-fg);
  }
  /* As wide as what is on screen, and staying there, however long the lines are. */
  .code-said {
    position: sticky;
    left: 0;
    width: 100cqw;
    border-block: var(--line);
    background: var(--chrome-bg);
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
