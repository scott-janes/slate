<script lang="ts">
  // The Telescope-style float (the canvas artboard "Picker"): a prompt on
  // top with the match count, the results under it with the matched
  // letters highlighted, and a preview of the selected one on the right,
  // each in a titled border. <c-j>/<c-k> (or the arrows) move, <cr> opens,
  // <c-v>/<c-x> open too (slate has no splits yet, so in place), <tab> puts
  // the selected result in the prompt, <esc> closes. What it lists is a
  // `PickerSource`.
  import { highlightParts } from "../fuzzy";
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

  function open(how: OpenHow) {
    const item = selected;
    if (!item || item.disabled) return;
    // Closing may drop the source prop.
    const from = source;
    onclose();
    from.open(item, how);
  }

  function keydown(e: KeyboardEvent) {
    const ctrl = e.ctrlKey && !e.metaKey && !e.altKey;
    let handled = true;
    if (e.key === "Escape" || (ctrl && e.key === "c")) onclose();
    else if (e.key === "ArrowDown" || (ctrl && (e.key === "j" || e.key === "n"))) move(1);
    else if (e.key === "ArrowUp" || (ctrl && (e.key === "k" || e.key === "p"))) move(-1);
    else if (e.key === "Enter") open("open");
    else if (ctrl && e.key === "v") open("vsplit");
    else if (ctrl && e.key === "x") open("split");
    else if (e.key === "Tab" && !e.shiftKey && selected) query = selected.text;
    else handled = false;
    if (handled) {
      e.preventDefault();
      e.stopPropagation();
    }
  }

  function autofocus(node: HTMLInputElement) {
    node.focus();
  }

  const HINTS: [string, string][] = [
    ["<c-j>/<c-k>", "move"],
    ["<cr>", "open"],
    ["<c-v>/<c-x>", "open (no splits yet)"],
    ["<tab>", "complete"],
    ["<esc>", "close"],
  ];

  const box = "relative rounded-md border border-chrome-border";
  const label = "absolute -top-2.5 left-3 bg-chrome-sidebar px-1 text-xs font-semibold";
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  role="dialog"
  aria-modal="true"
  aria-label={source.title}
  tabindex="-1"
  class="fixed inset-0 z-30 flex items-center justify-center bg-black/40"
  onkeydown={keydown}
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
            {@attach autofocus}
          />
          <span class="text-xs text-chrome-muted" aria-label="Matches">{results.length} / {total}</span>
        </div>
        <div class="{box} min-h-0 flex-1 pt-3">
          <span class="{label} text-chrome-accent">Results</span>
          <ul role="listbox" aria-label="Results" class="h-full overflow-y-auto pb-1" bind:this={list}>
            {#each results as result, i (result.item.id)}
              <li
                role="option"
                aria-selected={i === active}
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
          <div class="min-h-0 flex-1 overflow-y-auto px-4 pb-3">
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
