<script lang="ts">
  // The Board's header, quiet by default: the title and count, a chip for
  // each filter that is set ("slate ×", "This week ×": × takes it off),
  // then Add, Compact and Filters (the popover, `BoardFilters.svelte`). Add
  // and Compact press their Board keys (`a`, `z`), so a click runs what the
  // key does.
  import type { Board, BoardFilter, Density } from "../api";
  import { type FilterChip } from "./board";
  import BoardFilters from "./BoardFilters.svelte";
  import KanbanIcon from "@lucide/svelte/icons/square-kanban";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import RowsIcon from "@lucide/svelte/icons/rows-3";
  import { press } from "../press";

  let {
    filter = $bindable(),
    open = $bindable(),
    total,
    done,
    facets,
    density,
    chips,
    showRecent,
    unfiledOnly,
    unfiledCount,
    onremove,
    ontogglerecent,
    ontoggleunfiled,
    onleave,
  }: {
    filter: BoardFilter;
    /** The Filters popover is open. */
    open: boolean;
    /** How many open cards the Board has. */
    total: number;
    /** How many cards its Done column holds (in its Done window). */
    done: number;
    facets: Board["facets"] | null;
    density: Density;
    /** The filters that are set, as chips. */
    chips: FilterChip[];
    showRecent: boolean;
    unfiledOnly: boolean;
    unfiledCount: number;
    /** × on a chip: takes that filter off. */
    onremove: (chip: FilterChip) => void;
    ontogglerecent: () => void;
    ontoggleunfiled: () => void;
    onleave: () => void;
  } = $props();

  let filters = $state<ReturnType<typeof BoardFilters>>();

  /** `/`: opens the filters on the project. */
  export function focus() {
    void filters?.focus();
  }
</script>

<header class="flex h-11 shrink-0 items-center gap-x-2 border-b border-chrome-border px-4" data-testid="board-header">
  <KanbanIcon size={16} strokeWidth={1.5} class="shrink-0 text-chrome-muted" aria-hidden="true" />
  <span class="pane-title">Board</span>
  <span class="shrink-0 text-xs text-chrome-muted" data-testid="board-count" title="Open cards, and cards done in the Done window">{total} open · {done} done</span>
  {#if chips.length}
    <div class="ml-1 flex min-w-0 items-center gap-1.5 overflow-hidden" role="group" aria-label="Filters set">
      {#each chips as c (c.id)}
        <span class="pill filter-chip shrink-0">
          <button aria-label="Filter: {c.label} (change it)" title="Change the filter {c.label}" data-action={c.action} onclick={() => void filters?.focus(c.id)}
            >{c.label}</button
          >
          <button aria-label="Remove filter: {c.label}" title="Remove the filter {c.label}" onclick={() => onremove(c)}>×</button>
        </span>
      {/each}
    </div>
  {/if}
  <div class="ml-auto flex shrink-0 items-center gap-2">
    <button class="btn btn-secondary btn-sm" title="Add a card (a)" data-action="board.add" onclick={(e) => press(e.currentTarget, "a")}>
      <PlusIcon size={14} strokeWidth={1.5} aria-hidden="true" />Add
    </button>
    <button
      class="btn btn-quiet btn-sm"
      aria-label="Compact cards"
      aria-pressed={density === "compact"}
      title="Compact cards (z)"
      data-action="board.density"
      onclick={(e) => press(e.currentTarget, "z")}
    >
      <RowsIcon size={14} strokeWidth={1.5} aria-hidden="true" />Compact
    </button>
    <BoardFilters
      bind:this={filters}
      bind:filter
      bind:open
      {facets}
      set={chips.length}
      {showRecent}
      {unfiledOnly}
      {unfiledCount}
      {ontogglerecent}
      {ontoggleunfiled}
      {onleave}
    />
  </div>
</header>
