<script lang="ts">
  // INSIGHTS' sidebar: the dashboards (Overview, one per tile, and Weekly
  // review), the range and the Spaces. Every row is a button: <cr> or a
  // click opens a dashboard (Weekly review writes this week's page, as
  // SPC t w) or picks the Spaces; the range buttons or [ ] change the
  // range, R reads again. It reads and drives the window's `InsightsStore`
  // (`ctx.insights`), shared with the view.
  import CheckIcon from "@lucide/svelte/icons/check";
  import LayoutGridIcon from "@lucide/svelte/icons/layout-grid";
  import ChartIcon from "@lucide/svelte/icons/chart-column";
  import ClockIcon from "@lucide/svelte/icons/clock";
  import FlameIcon from "@lucide/svelte/icons/flame";
  import SparklesIcon from "@lucide/svelte/icons/sparkles";
  import ColumnsIcon from "@lucide/svelte/icons/columns-3";
  import FolderIcon from "@lucide/svelte/icons/folder";
  import CalendarIcon from "@lucide/svelte/icons/calendar-check";
  import { type KeyHandlers, dispatchKey } from "../keymap";
  import { DASHBOARDS, type DashboardId, RANGES } from "../insights/insightsStore.svelte";
  import { type InsightsAction, SIDEBAR_KEYS } from "../insights/keys";
  import { rowNav } from "./rowNav";
  import type { SidebarProps } from "./types";

  let { ctx }: SidebarProps = $props();
  const store = $derived(ctx.insights);

  let host = $state<HTMLElement>();
  const nav = rowNav(() => host);

  const ICONS: Record<DashboardId, typeof LayoutGridIcon> = {
    overview: LayoutGridIcon,
    throughput: ChartIcon,
    cycle: ClockIcon,
    grill: FlameIcon,
    edits: SparklesIcon,
    stale: ColumnsIcon,
    projects: FolderIcon,
    weekly: CalendarIcon,
  };

  export function focus() {
    if (!nav.focusWhere((r) => r.dataset.dashboard === store.dashboard)) (nav.rows()[0] ?? host)?.focus();
  }

  const handlers: KeyHandlers<InsightsAction> = {
    tile: () => false,
    drill: () => false,
    item: () => false,
    plan: () => false,
    back: () => false,
    open: () => false, // The row's button takes <cr>.
    range: (e) => store.stepRange(e.key === "]" ? 1 : -1),
    refresh: () => void store.load(),
    weekly: () => store.weeklyReview(),
  };

  export function key(e: KeyboardEvent): boolean {
    if (!e.metaKey && !e.ctrlKey && !e.altKey && (e.key === "j" || e.key === "k")) {
      nav.step(e.key === "j" ? 1 : -1);
      return true;
    }
    return dispatchKey(SIDEBAR_KEYS, handlers, e);
  }

  const heading = "section-label px-2 pt-3 pb-1";
</script>

<div class="flex min-h-0 flex-1 flex-col overflow-y-auto px-1 pb-2 text-sm" bind:this={host}>
  <ul aria-label="Dashboards" class="pt-1">
    {#each DASHBOARDS as d (d.id)}
      {const Icon = $derived(ICONS[d.id])}
      <li>
        <button
          class={["row font-mono text-xs", d.id === store.dashboard && "selected"]}
          data-row
          data-dashboard={d.id}
          aria-current={d.id === store.dashboard}
          onclick={() => store.open(d.id)}
        >
          <Icon size={13} />
          <span class="min-w-0 flex-1 truncate">{d.label}</span>
          {#if d.id === "weekly"}<span class="row-meta">SPC t w</span>{/if}
        </button>
      </li>
    {/each}
  </ul>

  <p class={heading}>Range</p>
  <div class="segmented mx-2 self-start" role="group" aria-label="Sidebar range">
    {#each RANGES as r (r)}
      <button aria-pressed={store.days === r} onclick={() => store.setRange(r)}>{r}d</button>
    {/each}
  </div>

  <p class={heading}>Spaces</p>
  <ul aria-label="Spaces">
    {#each [null, ...store.spaces.filter((s) => s.exists).map((s) => s.name)] as name (name ?? "")}
      <li>
        <button
          class={["row font-mono text-xs", store.space === name && "selected"]}
          data-row
          data-space={name ?? ""}
          aria-current={store.space === name}
          onclick={() => store.setSpace(name)}
        >
          <span class="w-3.5">{#if store.space === name}<CheckIcon size={13} strokeWidth={2} />{/if}</span>
          <span class="min-w-0 flex-1 truncate">{name ?? "all Spaces"}</span>
        </button>
      </li>
    {/each}
  </ul>
</div>
