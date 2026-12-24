<script lang="ts">
  // The Telescope-style float (the canvas artboard "Picker"): a prompt on
  // top with the match count, the results under it with the matched
  // letters highlighted, and a preview of the selected one on the right,
  // each in a titled border. The keys are the user's Telescope mappings:
  // in the prompt (insert) <c-j>/<c-k> or the arrows move, <cr> opens,
  // <c-v>/<c-x> open too (slate has no splits yet, so in place), <tab>
  // marks the selected result and moves down (<s-tab> up), <c-q> opens the
  // marked results (all of them when none is marked) as a list (Pages: the
  // Buffers list), <c-u>/<c-d> scroll the preview, <c-p>/<c-n> cycle the
  // prompt history, <c-c> closes and <esc> goes to normal mode. There j/k,
  // gg/G, H/M/L move, the same ctrl keys and <tab> work, i/a type again and
  // <esc> closes. What it lists is a `PickerSource`.
  import { tick } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { highlightParts } from "../fuzzy";
  import { pickerHistory } from "./history";
  import { latest } from "../latest";
  import { renderMarkdown } from "../markdown";
  import type { OpenHow, PickerPreview, PickerResult, PickerSource } from "./source";

  interface Props {
    source: PickerSource;
    onclose: () => void;
  }

  let { source, onclose }: Props = $props();

  let query = $state("");
  let results = $state<PickerResult[]>([]);
  let total = $state(0);
  let active = $state(0);
  let preview = $state<PickerPreview | null>(null);
  let list = $state<HTMLElement>();
  let input = $state<HTMLInputElement>();
  let previewPane = $state<HTMLElement>();
  /** Telescope's modes: typing in the prompt, or moving with j/k. */
  let mode = $state<"insert" | "normal">("insert");
  /** The marked results' ids (<tab>). */
  const marked = new SvelteSet<string>();
  /** In normal mode, a `g` waiting for its second. */
  let pendingG = false;
  /** Where <c-p>/<c-n> are in the prompt history (-1: what was typed), and what was typed. */
  let historyAt = -1;
  let typed = "";
  const reads = latest();
  const previews = latest();

  $effect(() => {
    const q = query;
    const newest = reads.start();
    void Promise.resolve(source.results(q)).then((r) => {
      if (!newest()) return;
      results = r.results;
      total = r.total;
      active = 0;
    });
  });

  const selected = $derived(results[active]?.item ?? null);

  $effect(() => {
    const item = selected;
    const newest = previews.start();
    if (!item || !source.preview) {
      preview = null;
      return;
    }
    void Promise.resolve(source.preview(item)).then(
      (p) => {
        if (newest()) preview = p;
      },
      () => {
        if (newest()) preview = null;
      },
    );
  });

  $effect(() => {
    void active;
    list?.querySelector("[aria-selected=true]")?.scrollIntoView?.({ block: "nearest" });
  });

  function move(by: number) {
    if (!results.length) return;
    active = (active + by + results.length) % results.length;
  }

  function moveTo(i: number) {
    if (results.length) active = Math.max(0, Math.min(results.length - 1, i));
  }

  function open(how: OpenHow) {
    const item = selected;
    if (!item || item.disabled) return;
    pickerHistory.add(query);
    // Closing may drop the source prop.
    const from = source;
    onclose();
    from.open(item, how);
  }

  /** <tab>/<s-tab>: (un)marks the selected result and moves on. */
  function mark(by: 1 | -1) {
    const item = selected;
    if (!item) return;
    if (marked.has(item.id)) marked.delete(item.id);
    else marked.add(item.id);
    move(by);
  }

  /** <c-q>: the marked results (in the list's order), or all of them, opened as a list. */
  function openList() {
    if (!source.openList) return;
    const items = results.map((r) => r.item).filter((i) => !i.disabled);
    const chosen = marked.size ? items.filter((i) => marked.has(i.id)) : items;
    if (!chosen.length) return;
    pickerHistory.add(query);
    const from = source;
    onclose();
    from.openList?.(chosen);
  }

  function scrollPreview(by: 1 | -1) {
    if (!previewPane) return;
    const step = Math.max(80, previewPane.clientHeight / 2);
    previewPane.scrollTop = Math.max(0, previewPane.scrollTop + by * step);
  }

  /** <c-p> (back) / <c-n> (forward) through the prompt history. */
  function cycleHistory(by: 1 | -1) {
    const entries = pickerHistory.entries;
    if (historyAt === -1) typed = query;
    const next = Math.max(-1, Math.min(entries.length - 1, historyAt + by));
    if (next === historyAt) return;
    historyAt = next;
    query = next === -1 ? typed : entries[entries.length - 1 - next];
  }

  async function insert() {
    mode = "insert";
    await tick();
    input?.focus();
  }

  function normal() {
    mode = "normal";
    pendingG = false;
    dialog?.focus();
  }

  let dialog = $state<HTMLElement>();

  /** The keys both modes share; true if taken. */
  function shared(e: KeyboardEvent): boolean {
    const ctrl = e.ctrlKey && !e.metaKey && !e.altKey;
    if (e.key === "ArrowDown" || (ctrl && e.key === "j")) move(1);
    else if (e.key === "ArrowUp" || (ctrl && e.key === "k")) move(-1);
    else if (e.key === "Enter") open("open");
    else if (ctrl && e.key === "v") open("vsplit");
    else if (ctrl && e.key === "x") open("split");
    else if (ctrl && e.key === "q") openList();
    else if (ctrl && e.key === "d") scrollPreview(1);
    else if (ctrl && e.key === "u") scrollPreview(-1);
    else if (e.key === "Tab") mark(e.shiftKey ? -1 : 1);
    else return false;
    return true;
  }

  function insertKey(e: KeyboardEvent): boolean {
    const ctrl = e.ctrlKey && !e.metaKey && !e.altKey;
    if (ctrl && e.key === "c") onclose();
    else if (e.key === "Escape") normal();
    else if (ctrl && e.key === "p") cycleHistory(1);
    else if (ctrl && e.key === "n") cycleHistory(-1);
    else return shared(e);
    return true;
  }

  function normalKey(e: KeyboardEvent): boolean {
    if (shared(e)) return true;
    // ⌘P and the other shortcuts still reach the app.
    if (e.metaKey || e.ctrlKey || e.altKey) return false;
    const g = pendingG;
    pendingG = false;
    switch (e.key) {
      case "Escape":
        onclose();
        break;
      case "j":
        move(1);
        break;
      case "k":
        move(-1);
        break;
      case "g":
        if (g) moveTo(0);
        else pendingG = true;
        break;
      case "G":
      case "L":
        moveTo(results.length - 1);
        break;
      case "H":
        moveTo(0);
        break;
      case "M":
        moveTo(Math.floor((results.length - 1) / 2));
        break;
      case "i":
      case "a":
        void insert();
        break;
    }
    // Normal mode takes every plain key, so none reaches the app behind it.
    return true;
  }

  function keydown(e: KeyboardEvent) {
    if (mode === "insert" ? insertKey(e) : normalKey(e)) {
      e.preventDefault();
      e.stopPropagation();
    }
  }

  function autofocus(node: HTMLInputElement) {
    node.focus();
  }

  const HINTS = $derived<[string, string][]>([
    ["<c-j>/<c-k>", "move"],
    ["<cr>", "open"],
    ["<c-v>/<c-x>", "open (no splits yet)"],
    ["<tab>", "mark"],
    ...(source.openList ? [["<c-q>", "open marked as Buffers"] as [string, string]] : []),
    ["<c-u>/<c-d>", "scroll preview"],
    ["<c-p>/<c-n>", "history"],
    mode === "insert" ? ["<esc>", "normal"] : ["<esc>", "close"],
  ]);

  const box = "relative rounded-md border border-chrome-border";
  const label = "absolute -top-2.5 left-3 bg-chrome-sidebar px-1 text-xs font-semibold";
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  role="dialog"
  aria-modal="true"
  aria-label={source.title}
  tabindex="-1"
  class="fixed inset-0 z-30 flex items-center justify-center bg-black/40 focus:outline-none"
  onkeydown={keydown}
  bind:this={dialog}
  onclick={(e) => {
    if (e.target === e.currentTarget) onclose();
  }}
>
  <div class="flex h-[78vh] w-[min(92vw,80rem)] flex-col gap-3 rounded-lg border border-chrome-border bg-chrome-sidebar p-4 shadow-2xl">
    <div class="flex min-h-0 flex-1 gap-3">
      <div class="flex min-w-0 flex-[45] flex-col gap-4">
        <div class="{box} mt-2 flex items-center gap-2 px-3 py-2">
          <span class="{label} text-chrome-accent">{source.title}</span>
          <span aria-hidden="true" class="text-chrome-danger">›</span>
          <input
            class="min-w-0 flex-1 bg-transparent outline-none"
            type="text"
            aria-label="Prompt"
            placeholder={source.placeholder ?? ""}
            spellcheck="false"
            autocomplete="off"
            bind:value={query}
            bind:this={input}
            readonly={mode === "normal"}
            onfocus={() => (mode = "insert")}
            {@attach autofocus}
          />
          <span class="text-xs text-chrome-muted" aria-label="Picker mode">{mode === "insert" ? "INSERT" : "NORMAL"}</span>
          <span class="text-xs text-chrome-muted" aria-label="Matches">{results.length} / {total}</span>
        </div>
        <div class="{box} min-h-0 flex-1 pt-3">
          <span class="{label} text-chrome-accent">Results</span>
          <ul role="listbox" aria-label="Results" class="h-full overflow-y-auto pb-1" bind:this={list}>
            {#each results as result, i (result.item.id)}
              <li
                role="option"
                aria-selected={i === active}
                data-marked={marked.has(result.item.id) || undefined}
                aria-disabled={result.item.disabled || undefined}
                class={[
                  "flex cursor-default items-center gap-2 truncate px-2 py-0.5",
                  i === active && "bg-chrome-selected",
                  result.item.disabled && "text-chrome-muted",
                ]}
                onclick={() => {
                  active = i;
                  open("open");
                }}
                onkeydown={() => {}}
                onmousemove={() => (active = i)}
              >
                <span aria-hidden="true" class="w-2 text-chrome-danger">{i === active ? "›" : ""}</span>
                <span aria-hidden="true" class="w-2 text-chrome-accent">{marked.has(result.item.id) ? "+" : ""}</span>
                <span class="truncate" data-testid="result-text"
                  >{#each highlightParts(result.item.text, result.positions) as part, j (j)}{#if part.match}<mark
                        class="bg-transparent font-bold text-chrome-accent">{part.text}</mark
                      >{:else}{part.text}{/if}{/each}</span
                >
                {#if result.item.detail}<span class="ml-auto shrink-0 pl-2 text-xs text-chrome-muted">{result.item.detail}</span>{/if}
              </li>
            {:else}
              <li class="px-3 py-1 text-chrome-muted">{source.empty ?? "Nothing matches."}</li>
            {/each}
          </ul>
        </div>
      </div>
      <section class="{box} mt-2 flex min-w-0 flex-[55] flex-col pt-3" aria-label="Preview of the selected result">
        {#if preview}
          <span class="{label} max-w-[90%] truncate text-chrome-fg">{preview.title}</span>
          <div class="min-h-0 flex-1 overflow-y-auto px-4 pb-3" data-testid="picker-preview-scroll" bind:this={previewPane}>
            {#if "markdown" in preview}
              <div class="preview text-sm" data-testid="picker-preview">{@html renderMarkdown(preview.markdown)}</div>
            {:else}
              <pre class="whitespace-pre-wrap text-sm" data-testid="picker-preview">{preview.text}</pre>
            {/if}
          </div>
        {/if}
      </section>
    </div>
    <p class="flex flex-wrap justify-center gap-x-4 text-xs text-chrome-muted" aria-label="Picker keys">
      {#each HINTS as [keys, what] (keys)}
        <span><kbd class="text-chrome-fg">{keys}</kbd> {what}</span>
      {/each}
    </p>
  </div>
</div>
