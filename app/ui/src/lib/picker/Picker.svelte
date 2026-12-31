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
  // <esc> closes. What it lists is a `PickerSource`; one with a `memory`
  // (full-text search) opens again where it was left (SPC f r). A result
  // with a snippet (a search hit) shows it on a second line with its words
  // marked, and its preview is scrolled to the hit's line, marked too. A
  // source with `modes` (search: Text / Semantic) shows them as a toggle in
  // the prompt; <c-s> moves to the next, a click picks one.
  import KeyHints from "../KeyHints.svelte";
  import { tick } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { highlightParts } from "../fuzzy";
  import { pickerHistory } from "./history";
  import { latest } from "../latest";
  import Preview from "../Preview.svelte";
  import type { ThemeId } from "../api";
  import { THEMES } from "../themes";
  import { clearMarks, markLine, markWords } from "./highlight";
  import type { OpenHow, PickerPreview, PickerResult, PickerSource } from "./source";
  import { rangeParts } from "./sources";
  import SearchIcon from "@lucide/svelte/icons/search";
  import KindIcon, { kindOf } from "../KindIcon.svelte";
  import { keysHere } from "../platform";

  interface Props {
    source: PickerSource;
    onclose: () => void;
    /** The theme and font the preview draws with (WRITE's). */
    look?: { theme: ThemeId; font: string };
    /** The window's Space, for the preview's images. */
    space?: string | null;
  }

  let { source, onclose, look = { theme: THEMES[0].id, font: "" }, space = null }: Props = $props();

  // svelte-ignore state_referenced_locally
  let query = $state(source.memory?.query ?? "");
  /** The selection to go back to when the first results come (a resumed picker). */
  // svelte-ignore state_referenced_locally
  let resumeAt: number | null = source.memory?.active ?? null;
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
  // svelte-ignore state_referenced_locally
  /** The source's mode (`modes.current`), mirrored so a switch re-reads. */
  let modeAt = $state(source.modes?.current ?? 0);

  /** Uses mode `i` (the toggle's click, and <c-s>). */
  function chooseMode(i: number) {
    if (!source.modes) return;
    source.modes.set(i);
    modeAt = i;
    if (mode === "insert") input?.focus();
  }

  /** What the list says while the source's results for the query run (see `PickerSource.pending`), if anything. */
  let waiting = $state<string | null>(null);

  $effect(() => {
    const q = query;
    void modeAt;
    const newest = reads.start();
    const pending = source.pending && q.trim() ? source.pending : null;
    waiting = pending ? "Searching…" : null;
    if (pending) {
      void Promise.resolve(pending(q)).then(
        (note) => {
          if (newest() && waiting !== null && note) waiting = note;
        },
        () => {},
      );
    }
    void Promise.resolve(source.results(q)).then(
      (r) => {
        if (!newest()) return;
        waiting = null;
        results = r.results;
        total = r.total;
        active = resumeAt !== null ? Math.max(0, Math.min(r.results.length - 1, resumeAt)) : 0;
        resumeAt = null;
      },
      () => {
        if (!newest()) return;
        waiting = null;
        results = [];
        total = 0;
      },
    );
  });

  $effect(() => {
    if (!source.memory) return;
    source.memory.query = query;
    source.memory.active = active;
  });

  const emptyText = $derived(
    (void modeAt, void results, waiting ?? (typeof source.empty === "function" ? source.empty(query) : (source.empty ?? "Nothing matches."))),
  );
  const placeholder = $derived(source.modes?.placeholders?.[modeAt] ?? source.placeholder ?? source.title);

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

  /** Marks a search hit's line and words in the preview; `scroll` brings the line into view. */
  function markHit(p: PickerPreview, scroll: boolean) {
    if (!("markdown" in p) || (!p.line && !p.words?.length)) return;
    const root = previewPane?.querySelector<HTMLElement>("[data-testid=picker-preview]");
    if (!root || preview !== p) return;
    clearMarks(root);
    markWords(root, p.words ?? []);
    const block = p.line ? markLine(root, p.line) : null;
    if (scroll) block?.scrollIntoView?.({ block: "center" });
  }

  /** A search hit's preview: its line marked and in view, its words marked. */
  $effect(() => {
    const p = preview;
    if (p) void tick().then(() => markHit(p, true));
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
    else if (ctrl && e.key === "s" && source.modes) chooseMode((modeAt + 1) % source.modes.names.length);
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

  const HINTS = $derived<[string, string][]>(!source.preview ? [
    ["<c-j>/<c-k>", "move"],
    ["<cr>", "run"],
    mode === "insert" ? ["<esc>", "normal"] : ["<esc>", "close"],
  ] : [
    ["<c-j>/<c-k>", "move"],
    ["<cr>", "open"],
    ["<c-v>/<c-x>", "open (no splits yet)"],
    ["<tab>", "mark"],
    ...(source.openList ? [["<c-q>", "open marked as Buffers"] as [string, string]] : [["<c-u>/<c-d>", "scroll preview"] as [string, string]]),
    ...(source.modes
      ? [["<c-s>", `${source.modes.names[(modeAt + 1) % source.modes.names.length].toLowerCase()} search`] as [string, string]]
      : []),
    mode === "insert" ? ["<esc>", "normal"] : ["<esc>", "close"],
  ]);

  /** The picker with a preview (Pages, templates) is 1040 x 560; without (the palette) 640 x 440. */
  const withPreview = $derived(!!source.preview);

  /** A result's text split at its last `/`: the directory, then the name, with the matched letters of each. */
  function segments(result: PickerResult) {
    const text = result.item.text;
    const cut = text.lastIndexOf("/") + 1;
    const part = (from: number, to: number) =>
      highlightParts(
        text.slice(from, to),
        result.positions.filter((p) => p >= from && p < to).map((p) => p - from),
      );
    return { dir: cut ? part(0, cut) : [], name: part(cut, text.length) };
  }
</script>

{#snippet parts(list: { text: string; match: boolean }[])}{#each list as part, j (j)}{#if part.match}<mark class="match bg-transparent">{part.text}</mark>{:else}{part.text}{/if}{/each}{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  role="dialog"
  aria-modal="true"
  aria-label={source.title}
  tabindex="-1"
  class="scrim z-30 focus:outline-none"
  data-key-scope
  onkeydown={keydown}
  bind:this={dialog}
  onclick={(e) => {
    if (e.target === e.currentTarget) onclose();
  }}
>
  <div
    class="dialog absolute top-[18vh] left-1/2 flex -translate-x-1/2 flex-col overflow-hidden"
    style:width={withPreview ? "min(1040px, 94vw)" : "min(640px, 94vw)"}
    style:height={withPreview ? "min(560px, 76vh)" : "min(440px, 76vh)"}
  >
    <div class="flex h-12 shrink-0 items-center gap-3 border-b border-chrome-border px-4">
      <SearchIcon size={16} strokeWidth={1.5} class="shrink-0 text-chrome-muted" aria-hidden="true" />
      <input
        class="min-w-0 flex-1 bg-transparent text-[15px] outline-none placeholder:text-chrome-muted"
        type="text"
        aria-label="Prompt"
        {placeholder}
        spellcheck="false"
        autocomplete="off"
        bind:value={query}
        bind:this={input}
        readonly={mode === "normal"}
        onfocus={() => (mode = "insert")}
        {@attach autofocus}
      />
      {#if source.modes}
        <span class="segmented shrink-0" role="group" aria-label="Search mode">
          {#each source.modes.names as name, i (name)}
            <button type="button" aria-pressed={i === modeAt} title="<c-s>" onmousedown={(e) => e.preventDefault()} onclick={() => chooseMode(i)}>{name}</button>
          {/each}
        </span>
      {/if}
      <span class="font-mono text-[11px] text-chrome-muted" aria-label="Picker mode">{mode === "insert" ? "INSERT" : "NORMAL"}</span>
      <span class="font-mono text-[11px] text-chrome-muted tabular-nums" aria-label="Matches">{results.length} / {total}</span>
    </div>
    <div class="flex min-h-0 flex-1">
      <ul
        role="listbox"
        aria-label="Results"
        class={["min-h-0 overflow-y-auto p-1.5", withPreview ? "w-[440px] shrink-0 border-r border-chrome-border" : "flex-1"]}
        bind:this={list}
      >
        {#each results as result, i (result.item.id)}
          <li
            role="option"
            aria-selected={i === active}
            data-marked={marked.has(result.item.id) || undefined}
            aria-disabled={result.item.disabled || undefined}
            class={[
              "row cursor-default",
              result.item.snippet ? "h-auto flex-wrap gap-y-0.5 py-1.5" : "h-8",
              result.item.disabled && "text-chrome-muted",
            ]}
            onclick={() => {
              active = i;
              open("open");
            }}
            onkeydown={() => {}}
            onmousemove={() => (active = i)}
          >
            <span aria-hidden="true" class="w-2 shrink-0 text-center font-semibold text-chrome-accent">{marked.has(result.item.id) ? "+" : ""}</span>
            {#if result.item.text.endsWith(".md")}<KindIcon kind={kindOf(result.item.text)} />{/if}
            <!-- The directory comes first in the text (it reads as the path) but shows after the name. -->
            <!-- On a row with a snippet (which wraps), the text shrinks so its line stays whole. -->
            {#if result.item.title}
              <!-- A search hit: the Page's title, then its path. -->
              <span class={["flex min-w-0 items-baseline gap-2", result.item.snippet && "flex-1 basis-0"]}
                ><span class="shrink-0" data-testid="result-title">{result.item.title}</span
                ><span class="truncate text-xs text-chrome-muted" data-testid="result-text">{result.item.text}</span></span
              >
            {:else}
              <span class={["flex min-w-0 items-baseline gap-2", result.item.snippet && "flex-1 basis-0"]} data-testid="result-text"
                ><span class="order-2 truncate text-xs text-chrome-muted">{@render parts(segments(result).dir)}</span
                ><span class="order-1 shrink-0">{@render parts(segments(result).name)}</span></span
              >
            {/if}
            {#if result.item.detail}<span class="row-meta">{result.item.detail}</span>{/if}
            {#if result.item.keys?.length}
              <span class="ml-auto flex shrink-0 gap-1 pl-2">
                {#each result.item.keys as k (k)}<kbd>{keysHere(k)}</kbd>{" "}{/each}
              </span>
            {/if}
            {#if result.item.snippet}
              <span class="basis-full truncate pl-[30px] font-mono text-[11px] text-chrome-muted" data-testid="result-snippet"
                >{@render parts(rangeParts(result.item.snippet.text, result.item.snippet.ranges))}</span
              >
            {/if}
          </li>
        {:else}
          <li class="px-3 py-2 text-chrome-muted">{emptyText}</li>
        {/each}
      </ul>
      {#if withPreview}
        <section class="flex min-w-0 flex-1 flex-col" aria-label="Preview of the selected result">
          {#if preview}
            <header class="flex h-9 shrink-0 items-center border-b border-chrome-border px-5 font-mono text-[11px] text-chrome-muted">
              <span class="truncate">{preview.title}</span>
            </header>
            <div class="min-h-0 flex-1 overflow-y-auto" data-testid="picker-preview-scroll" bind:this={previewPane}>
              {#if "markdown" in preview}
                <!-- WRITE's preview, so mermaid is drawn and code highlighted as there. -->
                <div class="picker-preview" data-testid="picker-preview">
                  <!-- Read-only: links and task boxes do nothing here. A highlighted block or drawn diagram is marked again. -->
                  <Preview
                    text={preview.markdown}
                    theme={look.theme}
                    font={look.font}
                    ontoggle={() => {}}
                    path={selected?.id ?? null}
                    {space}
                    embedded
                    onredraw={() => preview && markHit(preview, false)}
                  />
                </div>
              {:else}
                <pre class="px-5 py-4 font-mono text-xs whitespace-pre-wrap" data-testid="picker-preview">{preview.text}</pre>
              {/if}
            </div>
          {/if}
        </section>
      {/if}
    </div>
    <p class="hint-footer justify-center" aria-label="Picker keys">
      <KeyHints hints={HINTS} />
    </p>
  </div>
</div>
