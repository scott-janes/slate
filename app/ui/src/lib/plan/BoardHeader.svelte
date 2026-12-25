<script lang="ts">
  // The Board's header: its title and count, the view switch, Recent,
  // Compact, Add and the filters (`BoardFilters.svelte`). Each button
  // presses its Board key (`press`), so a click runs what the key does.
  import type { Board, BoardFilter, Density } from "../api";
  import { VIEWS } from "./board";
  import BoardFilters from "./BoardFilters.svelte";
  import KanbanIcon from "@lucide/svelte/icons/square-kanban";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import RowsIcon from "@lucide/svelte/icons/rows-3";
  import { press } from "../press";

  let {
    filter = $bindable(),
    open = $bindable(),
    space,
    total,
    facets,
    density,
    showRecent,
    unfiledOnly,
    unfiledCount,
    ontoggleunfiled,
    onleave,
  }: {
    filter: BoardFilter;
    /** The Filters popover is open. */
    open: boolean;
    space: string | null;
    /** How many open cards the Board has. */
    total: number;
    facets: Board["facets"] | null;
    density: Density;
    showRecent: boolean;
    unfiledOnly: boolean;
    unfiledCount: number;
    ontoggleunfiled: () => void;
    onleave: () => void;
  } = $props();

  let filters = $state<ReturnType<typeof BoardFilters>>();

  /** `/`: goes to the filters. */
  export function focus() {
    filters?.focus();
  }
</script>

<header class="flex h-11 shrink-0 items-center gap-x-2 border-b border-chrome-border px-4">
  <KanbanIcon size={16} strokeWidth={1.5} class="shrink-0 text-chrome-muted" aria-hidden="true" />
  <span class="pane-title">Board</span>
  <span class="truncate text-xs text-chrome-muted">{space ?? ""} · {total} {total === 1 ? "card" : "cards"}</span>
  <!-- The keys' buttons: each presses its key on the Board, as typed. -->
  <div class="segmented ml-3 shrink-0" role="group" aria-label="Board view" title="v cycles the views">
    {#each VIEWS as v (v.id)}
      <button aria-pressed={filter.view === v.id} data-action="board.view" onclick={() => (filter.view = v.id)}>{v.label}</button>
    {/each}
  </div>
  <button class="btn btn-quiet btn-sm shrink-0" aria-pressed={showRecent} title="Recent: what moved lately (r)" data-action="board.recent" onclick={(e) => press(e.currentTarget, "r")}>
    Recent
  </button>
  <button
    class="btn btn-quiet btn-sm shrink-0"
    aria-label="Compact cards"
    aria-pressed={density === "compact"}
    title="Compact cards (z)"
    data-action="board.density"
    onclick={(e) => press(e.currentTarget, "z")}
  >
    <RowsIcon size={14} strokeWidth={1.5} aria-hidden="true" />Compact
  </button>
  <button class="btn btn-secondary btn-sm shrink-0" title="Add a card (a)" data-action="board.add" onclick={(e) => press(e.currentTarget, "a")}>
    <PlusIcon size={14} strokeWidth={1.5} aria-hidden="true" />Add
  </button>
  <BoardFilters bind:this={filters} bind:filter bind:open {facets} {unfiledOnly} {unfiledCount} {ontoggleunfiled} {onleave} />
</header>
