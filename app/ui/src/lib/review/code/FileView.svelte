<script lang="ts">
  // A file of the repository as it is at the review's last commit, to read
  // only: where a symbol is defined, its line marked and in view. It lies over
  // the code review, which stays as it was under it; a file gone on to lies
  // over this one (`hidden`). Its symbols can be asked about and gone to as in
  // the diff, when a language server knows it. Drawn in parts near the screen,
  // as the diff is, and as text.
  import { onMount } from "svelte";
  import FileCodeIcon from "@lucide/svelte/icons/file-code";
  import { linesOf } from "../../diff";
  import { isCmd } from "../../platform";
  import CodeText from "./CodeText.svelte";
  import Lazy from "./Lazy.svelte";
  import type { CodeStore } from "./codeStore.svelte";
  import type { Opened } from "./definitions.svelte";
  import { dirOf, nameOf } from "./files";
  import type { Highlights } from "./highlight.svelte";
  import { ROW, heightOf, partsOf } from "./segments";
  import { rowUnder, symbolAt } from "./symbol";

  interface Props {
    code: CodeStore;
    file: Opened;
    /** The commit it is at, in full. */
    head: string;
    highlights: Highlights;
    hidden: boolean;
  }
  let { code, file, head, highlights, hidden }: Props = $props();

  const lines = $derived(linesOf(file.text));
  const parts = $derived(partsOf(0, lines.length));
  const tinted = $derived(highlights.of(file.path, file.text));
  /** The definition's line: the last one, when the server counts more (it reads some files from disk). */
  const marked = $derived(Math.min(file.line, lines.length));

  let scroller = $state<HTMLElement>();
  onMount(() => scroller?.querySelector("[data-marked]")?.scrollIntoView?.({ block: "center" }));

  /** `j` `k` and the arrows. */
  export function scroll(by: number): void {
    if (scroller) scroller.scrollTop += by * ROW;
  }

  function pointedAt(e: MouseEvent) {
    const line = file.answers ? rowUnder(e)?.dataset.row : undefined;
    const symbol = line ? symbolAt(e) : null;
    return symbol && { spot: { path: file.path, line: Number(line), column: symbol.column }, box: symbol.box };
  }
  function point(e: MouseEvent) {
    const on = e.buttons ? null : pointedAt(e);
    code.hovers.over(on?.spot ?? null, on?.box);
  }
  function click(e: MouseEvent) {
    const on = isCmd(e) ? pointedAt(e) : null;
    if (on) void code.definitions.go(on.spot);
  }
</script>

<section class="file-view" aria-label="{file.path}, to read" style:visibility={hidden ? "hidden" : undefined}>
  <header class="file-head">
    <FileCodeIcon size={16} strokeWidth={1.5} class="shrink-0 text-[var(--modes-review)]" aria-hidden="true" />
    <span class="file-path" title={file.path}><span class="text-chrome-muted">{dirOf(file.path)}</span>{nameOf(file.path)}</span>
    <span class="shrink-0 text-2xs text-chrome-muted">read-only, at <span class="font-mono">{head.slice(0, 7)}</span></span>
    <span class="flex-1"></span>
    <button class="btn btn-quiet btn-sm" data-action="code-review.back" title="Back to where you were (<esc>)" onclick={() => code.definitions.back()}>Back <kbd>&lt;esc&gt;</kbd></button>
  </header>
  <div class="file-scroll" data-testid="file-view" bind:this={scroller} onscroll={() => code.hovers.hide()}>
    <!-- The keys go to a definition too (`gd`): a click is the mouse's way. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="file-lines" style:--code-row="{ROW}px" onclick={click} onmousemove={point} onmouseleave={() => code.hovers.over(null)}>
      {#each parts as part (part.from)}
        <Lazy height={heightOf(part)} now={marked > part.from && marked <= part.to}>
          {#each lines.slice(part.from, part.to) as text, i (i)}
            {const n = $derived(part.from + i + 1)}
            <div class={["file-row", n === marked && "marked"]} data-row={n} data-marked={n === marked ? "" : undefined}>
              <span class="file-n">{n}</span><CodeText {text} tints={tinted.lines[n - 1]} />
            </div>
          {/each}
        </Lazy>
      {:else}
        <p class="p-4 text-xs text-chrome-muted">An empty file.</p>
      {/each}
    </div>
  </div>
</section>

<style>
  .file-view {
    position: absolute;
    inset: 0;
    z-index: 2;
    display: flex;
    flex-direction: column;
    background: var(--chrome-bg);
  }
  .file-head {
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    padding: 6px 18px;
    border-bottom: var(--line);
  }
  .file-path {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 12px/16px var(--font-mono);
    color: var(--chrome-fg);
  }
  .file-scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .file-lines {
    width: max-content;
    min-width: 100%;
    font: 12.5px / var(--code-row) var(--font-mono);
  }
  .file-row {
    display: flex;
    height: var(--code-row);
    white-space: pre;
    tab-size: 4;
  }
  .file-row.marked {
    background: color-mix(in srgb, var(--chrome-accent) 16%, transparent);
    box-shadow: inset 3px 0 0 var(--chrome-accent);
  }
  .file-n {
    width: 62px;
    flex: none;
    padding-right: 18px;
    text-align: right;
    color: var(--chrome-muted);
    user-select: none;
  }
</style>
