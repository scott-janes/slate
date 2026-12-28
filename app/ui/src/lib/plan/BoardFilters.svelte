<script lang="ts">
  // The Board's Filters button and its popover: the view (Agent, Personal,
  // All), project, Done window, kind, agent, the Recently modified column
  // and No project only. `/` opens it on the project (`focus`); <esc> in it
  // closes it and goes back to the Board (`onleave`), as a click outside
  // closes it.
  import { tick } from "svelte";
  import type { Board, BoardFilter } from "../api";
  import { DONE_WINDOWS, type FilterChip, UNFILED_TIP, VIEWS } from "./board";
  import FilterIcon from "@lucide/svelte/icons/list-filter";

  let {
    filter = $bindable(),
    open = $bindable(),
    facets,
    set,
    showRecent,
    unfiledOnly,
    unfiledCount,
    ontogglerecent,
    ontoggleunfiled,
    onleave,
  }: {
    filter: BoardFilter;
    /** The popover is open. */
    open: boolean;
    facets: Board["facets"] | null;
    /** How many filters are set (shown on the button). */
    set: number;
    showRecent: boolean;
    unfiledOnly: boolean;
    /** How many cards aren't in a project. */
    unfiledCount: number;
    ontogglerecent: () => void;
    ontoggleunfiled: () => void;
    onleave: () => void;
  } = $props();

  let host = $state<HTMLElement>();

  /** Each filter's control in the popover, by its chip's id. */
  const CONTROLS: Record<FilterChip["id"], string> = {
    project: "select[aria-label=Project]",
    done: "select[aria-label=Done]",
    kind: "select[aria-label=Kind]",
    agent: "select[aria-label=Agent]",
    view: "[aria-label='Board view'] button[aria-pressed=true]",
    recent: "input[aria-label='Recently modified']",
    unfiled: "input[aria-label='Only Pages with no project']",
  };

  /** Opens the popover on filter `id` (a chip's; `/` opens it on the project). */
  export async function focus(id: FilterChip["id"] = "project") {
    open = true;
    await tick();
    host?.querySelector<HTMLElement>(CONTROLS[id])?.focus();
  }
</script>

<svelte:window
  onpointerdown={(e) => {
    if (open && host && !host.contains(e.target as Node)) open = false;
  }}
/>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="relative shrink-0"
  bind:this={host}
  onkeydown={(e) => {
    // <esc> leaves the filters for the Board (the selects keep every other key).
    if (e.key === "Escape") {
      e.preventDefault();
      open = false;
      onleave();
    }
  }}
>
  <button
    class="btn btn-secondary btn-sm"
    aria-expanded={open}
    aria-controls="board-filters"
    title="Filters (/ opens them; esc closes them)"
    data-action="board.filter board.close"
    onclick={() => (open = !open)}
  >
    <FilterIcon size={14} strokeWidth={1.5} aria-hidden="true" />Filters{#if set}<span class="count" title="{set} {set === 1 ? 'filter' : 'filters'} set">{set}</span>{/if}
  </button>
  <div id="board-filters" role="dialog" aria-label="Board filters" class="dialog absolute top-9 right-0 z-20 w-72 space-y-3 p-3" hidden={!open}>
    {#snippet row(label: string)}<span class="text-xs text-chrome-muted">{label}</span>{/snippet}
    <div class="grid grid-cols-[76px_1fr] items-center gap-2">
      {@render row("View")}
      <div class="segmented" role="group" aria-label="Board view" title="v cycles the views">
        {#each VIEWS as v (v.id)}
          <button aria-pressed={filter.view === v.id} data-action="board.view" onclick={() => (filter.view = v.id)}>{v.label}</button>
        {/each}
      </div>
    </div>
    <label class="grid grid-cols-[76px_1fr] items-center gap-2">
      {@render row("Project")}
      <select class="field" aria-label="Project" value={filter.project ?? ""} onchange={(e) => (filter.project = e.currentTarget.value || null)}>
        <option value="">All projects</option>
        {#each facets?.projects ?? [] as p (p)}<option value={p}>{p}</option>{/each}
      </select>
    </label>
    <label class="grid grid-cols-[76px_1fr] items-center gap-2" title="Which Done cards show, by their done: date: This week is since Monday, Last week the week before it, All every one (D cycles them). BOARD's sidebar lists the plans done outside it under Older plans">
      {@render row("Done")}
      <select class="field" aria-label="Done" data-action="board.done" value={filter.done} onchange={(e) => (filter.done = e.currentTarget.value as BoardFilter["done"])}>
        {#each DONE_WINDOWS as w (w.id)}<option value={w.id}>{w.label}</option>{/each}
      </select>
    </label>
    <label class="grid grid-cols-[76px_1fr] items-center gap-2">
      {@render row("Kind")}
      <select class="field" aria-label="Kind" value={filter.kind ?? ""} onchange={(e) => (filter.kind = e.currentTarget.value || null)}>
        <option value="">All kinds</option>
        {#each facets?.kinds ?? [] as k (k)}<option value={k}>{k}</option>{/each}
      </select>
    </label>
    <label class="grid grid-cols-[76px_1fr] items-center gap-2">
      {@render row("Agent")}
      <select class="field" aria-label="Agent" value={filter.agent ?? ""} onchange={(e) => (filter.agent = e.currentTarget.value || null)}>
        <option value="">All agents</option>
        {#each facets?.agents ?? [] as a (a)}<option value={a}>{a}</option>{/each}
      </select>
    </label>
    <label class="grid grid-cols-[76px_1fr] items-center gap-2" title="A column of the cards whose Pages changed last (r toggles it)">
      {@render row("Column")}
      <span class="flex items-center gap-2 text-xs">
        <input type="checkbox" class="toggle" aria-label="Recently modified" data-action="board.recent" checked={showRecent} onchange={ontogglerecent} />
        Recently modified
      </span>
    </label>
    <label class="grid grid-cols-[76px_1fr] items-center gap-2" title={UNFILED_TIP}>
      {@render row("No project")}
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
