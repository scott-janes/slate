<script lang="ts">
  // The Board's filters in its header: the project and Done window, and the
  // Filters popover (view, agent, kind, Unfiled only). `/` focuses the
  // project (`focus`); <esc> in them goes back to the Board (`onleave`).
  import type { Board, BoardFilter } from "../api";
  import { DONE_WINDOWS, UNFILED_TIP, VIEWS } from "./board";
  import FilterIcon from "@lucide/svelte/icons/list-filter";

  let {
    filter = $bindable(),
    open = $bindable(),
    facets,
    unfiledOnly,
    unfiledCount,
    ontoggleunfiled,
    onleave,
  }: {
    filter: BoardFilter;
    /** The Filters popover is open. */
    open: boolean;
    facets: Board["facets"] | null;
    unfiledOnly: boolean;
    /** How many cards aren't in a project. */
    unfiledCount: number;
    ontoggleunfiled: () => void;
    onleave: () => void;
  } = $props();

  let host = $state<HTMLElement>();

  /** How many of the popover's filters are set (shown on its button). */
  const setFilters = $derived([filter.view !== "agent", filter.agent, filter.kind, unfiledOnly].filter(Boolean).length);

  /** Focuses the project filter (`/`). */
  export function focus() {
    host?.querySelector<HTMLElement>("select[aria-label=Project]")?.focus();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  role="group"
  aria-label="Filters"
  class="relative ml-auto flex shrink-0 items-center gap-2"
  bind:this={host}
  onkeydown={(e) => {
    // <esc> leaves the filters for the Board (the select keeps every other key).
    if (e.key === "Escape") {
      e.preventDefault();
      open = false;
      onleave();
    }
  }}
>
  <select class="field w-44" aria-label="Project" value={filter.project ?? ""} onchange={(e) => (filter.project = e.currentTarget.value || null)}>
    <option value="">All projects</option>
    {#each facets?.projects ?? [] as p (p)}<option value={p}>{p}</option>{/each}
  </select>
  <select class="field w-32" aria-label="Done" data-action="board.done" title="Which Done cards show: This week is each until 7 days after its done: date" value={filter.done} onchange={(e) => (filter.done = e.currentTarget.value as BoardFilter["done"])}>
    {#each DONE_WINDOWS as w (w.id)}<option value={w.id}>{w.label}</option>{/each}
  </select>
  <button class="btn btn-secondary" aria-expanded={open} aria-controls="board-filters" title="Filters (/ goes to them; esc closes them)" data-action="board.filter board.close" onclick={() => (open = !open)}>
    <FilterIcon size={14} strokeWidth={1.5} aria-hidden="true" />Filters{#if setFilters}<span class="count">{setFilters}</span>{/if}
  </button>
  <div id="board-filters" role="dialog" aria-label="More filters" class="dialog absolute top-9 right-0 z-20 w-64 space-y-3 p-3" hidden={!open}>
    {#snippet row(label: string)}<span class="text-xs text-chrome-muted">{label}</span>{/snippet}
    <label class="grid grid-cols-[64px_1fr] items-center gap-2">
      {@render row("View")}
      <select class="field" aria-label="View" value={filter.view} onchange={(e) => (filter.view = e.currentTarget.value as BoardFilter["view"])}>
        {#each VIEWS as v (v.id)}<option value={v.id}>{v.label}</option>{/each}
      </select>
    </label>
    <label class="grid grid-cols-[64px_1fr] items-center gap-2">
      {@render row("Agent")}
      <select class="field" aria-label="Agent" value={filter.agent ?? ""} onchange={(e) => (filter.agent = e.currentTarget.value || null)}>
        <option value="">all agents</option>
        {#each facets?.agents ?? [] as a (a)}<option value={a}>{a}</option>{/each}
      </select>
    </label>
    <label class="grid grid-cols-[64px_1fr] items-center gap-2">
      {@render row("Kind")}
      <select class="field" aria-label="Kind" value={filter.kind ?? ""} onchange={(e) => (filter.kind = e.currentTarget.value || null)}>
        <option value="">all kinds</option>
        {#each facets?.kinds ?? [] as k (k)}<option value={k}>{k}</option>{/each}
      </select>
    </label>
    <label class="grid grid-cols-[64px_1fr] items-center gap-2" title={UNFILED_TIP}>
      {@render row("Project")}
      <span class="flex items-center gap-2 text-xs">
        <input
          type="checkbox"
          class="toggle"
          aria-label="Only Pages with no project"
          data-action="board.unfiled"
          checked={unfiledOnly}
          onchange={ontoggleunfiled}
        />
        Only Pages with no project <span class="text-chrome-muted">{unfiledCount}</span>
      </span>
    </label>
    <p class="text-[11px] leading-4 text-chrome-muted">{UNFILED_TIP} <kbd>u</kbd> toggles it.</p>
  </div>
</div>
