<script lang="ts">
  // INSIGHTS (SPC 4): six numbered tiles over every Space (or one), for
  // the last 7, 14, 30 or 90 days: Cards done per day, cycle time, grill
  // rounds, Claude vs you, stale Cards and per project. Every number is
  // slate-core's (`insights`); this only draws them, each chart with a
  // text equivalent. 1-6 picks a tile, <cr> (or a click) drills into it:
  // the tile with the Cards or Pages behind it, j/k and <cr> (or a click)
  // to open one in WRITE, gp for PLAN, <esc> back. [ ] (or the range
  // buttons) change the range, R (or Refresh) reads again, W (or Weekly
  // review, as SPC t w) writes this week's review page.
  import KeyHints from "../KeyHints.svelte";
  import { onMount } from "svelte";
  import LayoutGridIcon from "@lucide/svelte/icons/layout-grid";
  import RefreshIcon from "@lucide/svelte/icons/refresh-cw";
  import CalendarIcon from "@lucide/svelte/icons/calendar-check";
  import ArrowLeftIcon from "@lucide/svelte/icons/arrow-left";
  import type { InsightItem } from "../api";
  import { type KeyHandlers, dispatchKey, keyHints } from "../keymap";
  import type { ModeViewProps } from "../modes";
  import Bars from "./Bars.svelte";
  import { barLabel, count, days, pct, rangeLabel, splitText, throughputText, weekdayLabel, weeksText } from "./format";
  import { DASHBOARDS, RANGES, TILES, TILE_TITLES, type TileId } from "./insightsStore.svelte";
  import { DRILL_KEYS, type InsightsAction, OVERVIEW_KEYS } from "./keys";

  let { ctx }: ModeViewProps = $props();
  const store = $derived(ctx.insights);
  const data = $derived(store.data);

  let host = $state<HTMLElement>();
  /** `g` pressed in a drilled tile: `p` goes to PLAN. */
  let pendingG = false;

  onMount(() => {
    void store.load();
  });

  const spacesLabel = $derived(
    !data ? "" : store.space ? store.space : data.spaces.length === 1 ? data.spaces[0] : `all ${data.spaces.length} Spaces`,
  );
  const title = $derived(DASHBOARDS.find((d) => d.id === store.dashboard)?.label ?? "Overview");

  const handlers: KeyHandlers<InsightsAction> = {
    tile: (e) => store.selectTile(Number(e.key)),
    drill: () => store.drill(),
    range: (e) => store.stepRange(e.key === "]" ? 1 : -1),
    refresh: () => void store.load(),
    weekly: () => store.weeklyReview(),
    item: (e) => store.moveItem(e.key === "j" ? 1 : -1),
    open: () => store.openItem(),
    plan: () => void (pendingG = true),
    back: () => store.back(),
  };

  export function key(e: KeyboardEvent): boolean {
    if (pendingG) {
      pendingG = false;
      if (e.key === "p") {
        store.toPlan();
        return true;
      }
    }
    return dispatchKey(store.drilled ? DRILL_KEYS : OVERVIEW_KEYS, handlers, e);
  }

  const hints = $derived(keyHints(store.drilled ? DRILL_KEYS : OVERVIEW_KEYS));

  function drillFromClick(n: number) {
    store.drill(n);
    host?.focus();
  }

  function onTileKey(e: KeyboardEvent, n: number) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      e.stopPropagation();
      drillFromClick(n);
    }
  }

  function openFromClick(e: MouseEvent, item: InsightItem) {
    e.stopPropagation();
    store.openItem(item);
  }

  const staleTone = (detail: string) => (parseInt(detail, 10) >= 14 ? "var(--chips-blocked)" : "var(--chips-awaiting-you)");
</script>

{#snippet tileHead(n: number, id: TileId, extra?: string)}
  <header class="mb-3 flex items-baseline gap-2">
    <h3 class="text-[13px] font-semibold">{TILE_TITLES[id]}{#if extra}<span class="font-normal text-chrome-muted">&nbsp;· {extra}</span>{/if}</h3>
    <span class="ml-auto font-mono text-[11px] text-chrome-muted" aria-label="tile {n}">{n}</span>
  </header>
{/snippet}

{#snippet throughput(big: boolean)}
  {const t = $derived(data!.throughput)}
  {#if t.total === 0}
    <p class="empty-state">No cards or tasks done in these {data!.days} days.</p>
  {:else}
    <Bars
      height={big ? 220 : 150}
      label={throughputText(t.days)}
      bars={t.days.map((d) => ({ label: barLabel(d.date, data!.days), value: d.count, highlight: d.date === data!.to }))}
    />
  {/if}
  <p class="mt-3 flex flex-wrap gap-x-5 text-[12px] text-chrome-muted">
    <span><b class="text-chrome-fg">{t.total}</b> done</span>
    <span><b class="text-chrome-fg">{t.per_day.toFixed(1)}</b> / day</span>
    {#if t.best}<span>best {weekdayLabel(t.best.date)} · {t.best.count}</span>{/if}
    <span>{rangeLabel(data!.from, data!.to)}</span>
  </p>
{/snippet}

{#snippet cycle()}
  {const c = $derived(data!.cycle)}
  {#if c.median === null}
    <p class="empty-state">No card went from Doing to Done in these {data!.days} days.</p>
  {:else}
    <p class="flex items-baseline gap-3">
      <span class="text-[32px] leading-none font-semibold" data-testid="cycle-median">{days(c.median)}</span>
      <span class="text-[12px] text-chrome-muted">median · p90 {c.p90 === null ? "–" : days(c.p90)} · {c.count} cards</span>
    </p>
    {#if c.change_pct !== null && c.earlier !== null}
      <p class="mt-2 text-[12px]" style:color={c.change_pct <= 0 ? "var(--chips-done)" : "var(--chips-awaiting-you)"}>
        {c.change_pct <= 0 ? "down" : "up"} {Math.abs(c.change_pct)}% from {days(c.earlier)} six weeks ago
      </p>
    {/if}
  {/if}
  <div class="mt-3">
    <Bars
      dim
      height={90}
      label={weeksText(c.weeks)}
      bars={c.weeks.map((w, i) => ({ label: w.label, value: w.median, text: w.median === null ? "" : days(w.median), highlight: i === c.weeks.length - 1 && w.median !== null }))}
    />
  </div>
{/snippet}

{#snippet grill()}
  {const g = $derived(data!.grill)}
  {#if g.rounds === 0}
    <p class="empty-state">No grill rounds open or answered in these {data!.days} days.</p>
  {:else}
    <p class="flex items-baseline gap-3">
      <span class="text-[32px] leading-none font-semibold">{g.closed} / {g.rounds}</span>
      <span class="text-[12px] text-chrome-muted">rounds closed</span>
    </p>
    <p class="mt-4 flex text-[12px]">
      <span>questions answered {g.answered} / {g.questions}</span>
      <span class="ml-auto text-chrome-muted">{pct(g.answered, g.questions)}</span>
    </p>
    <div
      class="bar mt-1"
      role="img"
      aria-label="{g.answered} of {g.questions} questions answered ({pct(g.answered, g.questions)}), {g.accepted} suggestions accepted"
    >
      <i style:width={pct(g.answered, g.questions)} style:background="var(--chips-awaiting-you)"></i>
    </div>
    <p class="mt-3 text-[12px] text-chrome-muted">
      {g.accepted} suggestions accepted{#if g.avg_hours !== null}&nbsp;· avg {g.avg_hours.toFixed(1)}h to answer{/if} · {g.open_rounds}
      {g.open_rounds === 1 ? "round" : "rounds"} open
    </p>
  {/if}
{/snippet}

{#snippet edits()}
  {const e = $derived(data!.edits)}
  {#if e.claude + e.you === 0}
    <p class="empty-state">No changes by you or Claude in History in these {data!.days} days.</p>
  {:else}
    <p class="mb-3 text-[12px]">
      <b style:color="var(--syntax-link)">Claude</b> <span class="text-chrome-muted">{count(e.claude)} lines</span>
      <b class="ml-3" style:color="var(--diff-add)">you</b> <span class="text-chrome-muted">{count(e.you)} lines</span>
    </p>
    <ul class="space-y-2.5">
      {#each e.groups as g (g.label)}
        <li>
          <p class="flex text-[12px]">
            <span>{g.label}</span>
            <span class="ml-auto text-chrome-muted">{pct(g.claude, g.claude + g.you)} / {pct(g.you, g.claude + g.you)}</span>
          </p>
          <div class="bar mt-1 flex" role="img" aria-label={splitText(g)}>
            <i style:width={pct(g.claude, g.claude + g.you)} style:background="var(--syntax-link)"></i>
            <i style:width={pct(g.you, g.claude + g.you)} style:background="var(--diff-add)"></i>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

{#snippet stale(limit: number)}
  {const s = $derived(data!.stale)}
  {#if s.items.length === 0}
    <p class="empty-state">Nothing stale: every open card and task changed in the last {s.days} days.</p>
  {:else}
    <ul aria-label="Stale work">
      {#each s.items.slice(0, limit) as item (item.space + item.path + item.line)}
        <li>
          <button class="row -mx-2 w-[calc(100%+16px)]" onclick={(e) => openFromClick(e, item)} title={item.path}>
            <span class="min-w-0 flex-1 truncate">{item.title}</span>
            <span class="font-mono text-[12px]" style:color={staleTone(item.detail)}>{item.detail}</span>
          </button>
        </li>
      {/each}
    </ul>
    {#if s.items.length > limit}<p class="mt-1 text-[11px] text-chrome-muted">and {s.items.length - limit} more</p>{/if}
  {/if}
{/snippet}

{#snippet projects()}
  {const p = $derived(data!.projects)}
  {#if p.rows.length === 0}
    <p class="empty-state">No cards or tasks open or done in these {data!.days} days.</p>
  {:else}
    <table class="w-full font-mono text-[12px]">
      <thead class="text-chrome-muted">
        <tr><th class="w-2/5 font-normal">project</th><th>open</th><th>in progress</th><th>blocked</th><th>done {data!.days}d</th></tr>
      </thead>
      <tbody>
        {#each [...p.rows, p.total] as r (r.project)}
          <tr class={r === p.total ? "total" : ""}>
            <td class="text-left">{r.project}</td>
            <td>{r.open}</td>
            <td style:color="var(--chips-in-progress)">{r.in_progress}</td>
            <td style:color={r.blocked ? "var(--chips-blocked)" : undefined}>{r.blocked}</td>
            <td style:color="var(--chips-done)">{r.done}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
{/snippet}

{#snippet body(id: TileId, big: boolean)}
  {#if id === "throughput"}{@render throughput(big)}
  {:else if id === "cycle"}{@render cycle()}
  {:else if id === "grill"}{@render grill()}
  {:else if id === "edits"}{@render edits()}
  {:else if id === "stale"}{@render stale(big ? 8 : 4)}
  {:else}{@render projects()}{/if}
{/snippet}

{#snippet tile(n: number, span: string)}
  {const id = $derived(TILES[n - 1])}
  <div
    class={["panel tile p-4", span, store.tile === n && "selected"]}
    data-tile={n}
    role="button"
    tabindex="-1"
    aria-label="{TILE_TITLES[id]}: drill in"
    aria-current={store.tile === n}
    onclick={() => drillFromClick(n)}
    onkeydown={(e) => onTileKey(e, n)}
  >
    {@render tileHead(n, id, id === "stale" ? `no change ${data!.stale.days}d+` : undefined)}
    {@render body(id, false)}
  </div>
{/snippet}

<div class="flex min-h-0 flex-1 flex-col outline-none" tabindex="-1" bind:this={host} data-testid="insights">
  <header class="flex h-12 shrink-0 items-center gap-3 border-b border-chrome-border px-5">
    {#if store.drilled}
      <button class="btn btn-quiet btn-sm" onclick={() => store.back()} title="Back to every tile (<esc>)">
        <ArrowLeftIcon size={14} /> Overview
      </button>
    {:else}
      <LayoutGridIcon size={16} class="text-[var(--modes-insights)]" aria-hidden="true" />
    {/if}
    <h2 class="pane-title">{title}</h2>
    {#if data}<span class="text-[13px] text-chrome-muted">{rangeLabel(data.from, data.to)} · {spacesLabel}</span>{/if}
    <div class="ml-auto flex items-center gap-2">
      <div class="segmented" role="group" aria-label="Range">
        {#each RANGES as r (r)}
          <button aria-pressed={store.days === r} onclick={() => store.setRange(r)}>{r}d</button>
        {/each}
      </div>
      <button class="btn btn-quiet btn-sm" onclick={() => void store.load()} title="Read again (R)" aria-label="Refresh">
        <RefreshIcon size={13} class={store.loading ? "animate-spin" : ""} />
      </button>
      <button class="btn btn-secondary btn-sm" onclick={() => store.weeklyReview()} title="Write this week's review page (SPC t w)">
        <CalendarIcon size={13} /> Weekly review
      </button>
    </div>
  </header>

  <div class="min-h-0 flex-1 overflow-y-auto p-5">
    {#if !data}
      <p class="text-chrome-muted">{store.loading ? "Reading the Spaces and their History…" : "No numbers yet."}</p>
    {:else if store.drilled}
      {const id = $derived(store.drilled)}
      {const items = $derived(store.items(id))}
      {const n = $derived(TILES.indexOf(id) + 1)}
      <div class="panel tile selected p-4" data-tile={n} data-drilled>
        {@render tileHead(n, id, id === "stale" ? `no change ${data.stale.days}d+` : undefined)}
        {@render body(id, true)}
      </div>
      <section class="panel mt-4 p-2" aria-label="Behind {TILE_TITLES[id]}">
        <header class="flex items-center px-2 pt-1 pb-2">
          <h3 class="section-label">{items.length} {items.length === 1 ? "item" : "items"} behind it</h3>
          <button class="btn btn-quiet btn-sm ml-auto" onclick={() => store.toPlan()} title="The Board (gp)">to PLAN <kbd class="kbd">gp</kbd></button>
        </header>
        {#if items.length === 0}
          <p class="px-2 pb-2 text-[12px] text-chrome-muted">Nothing behind this tile for the range.</p>
        {:else}
          <ul>
            {#each items as item, i (item.space + item.path + item.line + i)}
              <li>
                <button
                  class={["row", i === store.item && "selected"]}
                  data-item={i}
                  title="{item.space}: {item.path}{item.line ? `:${item.line}` : ''}"
                  onclick={(e) => openFromClick(e, item)}
                >
                  <span class="min-w-0 flex-1 truncate">{item.title}</span>
                  <span class="min-w-0 max-w-[45%] truncate font-mono text-[11px] text-chrome-muted"
                    >{data.spaces.length > 1 ? `${item.space} · ` : ""}{item.path}</span
                  >
                  <span class="row-meta font-mono">{item.detail}</span>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {:else}
      <div class="grid grid-cols-3 gap-4">
        {@render tile(1, "col-span-2")}
        {@render tile(2, "")}
        {@render tile(3, "")}
        {@render tile(4, "")}
        {@render tile(5, "")}
        {@render tile(6, "col-span-3")}
      </div>
    {/if}
  </div>

  <footer class="hint-footer">
    <KeyHints {hints} />
  </footer>
</div>

<style>
  .tile {
    cursor: pointer;
    min-width: 0;
  }
  .tile.selected {
    box-shadow:
      0 0 0 1px var(--modes-insights),
      var(--shadow-card);
  }
  .tile[data-drilled] {
    cursor: default;
  }
  .bar {
    height: 6px;
    border-radius: 3px;
    background: var(--chrome-border);
    overflow: hidden;
  }
  .bar > i {
    display: block;
    height: 100%;
  }
  th,
  td {
    /* Tight rows, so the table and its total fit a 1440×900 window under the tiles. */
    padding: 2px 0;
    line-height: 18px;
    text-align: right;
    font-weight: normal;
  }
  th:first-child,
  td:first-child {
    text-align: left;
  }
  tr.total td {
    border-top: var(--line);
    font-weight: 600;
  }
</style>
