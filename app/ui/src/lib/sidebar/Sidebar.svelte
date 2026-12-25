<script lang="ts">
  // The expanding sidebar (neo-tree style), replacing the old tree pane.
  // Collapsed it is a 44px rail: the mode's sources as icons. Expanded
  // (280px) it shows the mode's sources as tabs switched with < and >, the
  // mode's sidebar component (`registry.ts`), and its keys in a 28px hint
  // footer. The Space and Settings are in the title bar. A mode with no
  // sidebar registered names the ticket that builds it. On macOS the
  // window's vibrancy shows through it.
  import { tick } from "svelte";
  import { SvelteMap } from "svelte/reactivity";
  import type { AppMode } from "../api";
  import { modeOf } from "../modes";
  import RailIcon from "./RailIcon.svelte";
  import KeyHints from "../KeyHints.svelte";
  import ContextMenu from "../ContextMenu.svelte";
  import { type MenuItem, scopedItem } from "../actions";
  import { press } from "../press";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import FilterIcon from "@lucide/svelte/icons/list-filter";
  import CollapseIcon from "@lucide/svelte/icons/panel-left-close";
  import { SIDEBARS } from "./registry";
  import type { SidebarContext, SidebarExports } from "./types";

  interface Props {
    mode: AppMode;
    expanded: boolean;
    ctx: SidebarContext;
    /** Expand (true) or collapse it. */
    onexpand: (expanded: boolean) => void;
  }

  let { mode, expanded, ctx, onexpand }: Props = $props();

  const spec = $derived(SIDEBARS[mode]);
  /** The source shown, per mode. */
  const chosen = new SvelteMap<AppMode, string>();
  const source = $derived(chosen.get(mode) ?? spec?.sources[0]?.id ?? "");
  let inner = $state<SidebarExports>();
  let host = $state<HTMLElement>();
  let tabs = $state<HTMLElement>();

  $effect(() => {
    void source;
    tabs?.querySelector("[aria-selected=true]")?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  });

  /** Handles a key pressed while the sidebar has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    if (!expanded || !spec) return false;
    // The sidebar's own keys first.
    if (inner?.key(e)) return true;
    if ((e.key === "<" || e.key === ">") && !e.metaKey && !e.ctrlKey && !e.altKey) {
      cycle(e.key === ">" ? 1 : -1);
      return true;
    }
    return false;
  }

  /** Focuses the sidebar's selected row (or the sidebar). */
  export function focus() {
    if (inner) inner.focus();
    else host?.focus();
  }

  /** Shows source `id` of this mode's sidebar (the picker's <c-q>: Buffers). */
  export function showSource(id: string) {
    if (spec?.sources.some((s) => s.id === id)) chosen.set(mode, id);
  }

  function cycle(by: 1 | -1) {
    if (!spec) return;
    const ids = spec.sources.map((s) => s.id);
    const next = ids[(ids.indexOf(source) + by + ids.length) % ids.length];
    show(next);
  }

  function show(id: string) {
    chosen.set(mode, id);
    void tick().then(focus);
  }

  /** A menu open on the sidebar (a row's, or the + menu), the row it acts on, and where. */
  let menu = $state<{ label: string; items: MenuItem[]; x: number; y: number; row: HTMLElement | null } | null>(null);

  /** The focused row, if one of the sidebar's has focus. */
  const focusedRow = () => {
    const a = document.activeElement;
    return a instanceof HTMLElement && host?.contains(a) && a.matches(ROW) ? a : null;
  };
  const ROW = "[data-path], [data-row], [data-commit]";

  /**
   * One item: a sidebar action is pressed on `row` (focused first, as its
   * key needs); a leader action runs, on the row's Page where it has one
   * (Pin, Copy link).
   */
  function itemFor(id: string, row: HTMLElement | null): MenuItem | null {
    const path = row?.dataset.path && row.dataset.kind !== "folder" ? row.dataset.path : null;
    // <cr> on a row: the sidebar's key, else (as the keyboard's would) the row's own click.
    if (id.endsWith(".open") && row)
      return scopedItem(id, () => row, {
        label: "Open",
        run: () => {
          if (!press(row, "<cr>")) row.click();
        },
      });
    if (id.includes(".")) return scopedItem(id, () => row ?? host ?? null);
    if (id === "harpoon-add")
      return path ? (ctx.leaderItem?.(id, { label: "Pin", run: () => void ctx.harpoon.add(path) }) ?? null) : null;
    if (id === "copy-link") return path ? (ctx.leaderItem?.(id, { run: () => void ctx.copyLink?.(path) }) ?? null) : null;
    return ctx.leaderItem?.(id) ?? null;
  }

  /** A right-click on a row: it is focused, and its menu opens at the pointer. */
  function rowMenu(e: MouseEvent) {
    const row = (e.target as HTMLElement | null)?.closest<HTMLElement>(ROW);
    const ids = spec?.rowMenu?.[source] ?? spec?.rowMenu?.["*"];
    if (!row || !ids?.length || !host?.contains(row)) return;
    e.preventDefault();
    row.focus();
    const items: MenuItem[] = [];
    // A row that is a button opens with <cr> (a click), unless the sidebar's keys open it.
    if (!ids.some((id) => id.endsWith(".open")) && row.tagName === "BUTTON")
      items.push({ action: "open-row", label: "Open", keys: "<cr>", run: () => row.click() });
    for (const id of ids) {
      const item = itemFor(id, row);
      if (item) items.push({ ...item, separator: id === "harpoon-add" || id === "copy-link" ? !items.some((i) => i.separator) : false });
    }
    menu = { label: `Row menu: ${row.dataset.path ?? row.textContent?.trim() ?? ""}`, items, x: e.clientX, y: e.clientY, row };
  }

  function addMenu(button: HTMLElement) {
    const row = focusedRow();
    const r = button.getBoundingClientRect();
    const items = (spec?.add ?? []).map((id) => itemFor(id, row)).filter((i): i is MenuItem => !!i);
    menu = { label: "Add", items, x: r.left, y: r.bottom + 4, row };
  }

  function closeMenu() {
    const row = menu?.row;
    menu = null;
    if (row?.isConnected) row.focus();
    else focus();
  }
</script>

<aside
  aria-label="Sidebar"
  data-expanded={expanded}
  data-pane={expanded ? "tree" : undefined}
  data-key-scope
  oncontextmenu={rowMenu}
  tabindex="-1"
  class={["sidebar flex shrink-0 flex-col border-r border-chrome-border focus:outline-none", expanded ? "w-[280px]" : "w-11 items-center"]}
  bind:this={host}
>
  {#if expanded}
    {#if spec}
      <div class="flex h-9 shrink-0 items-stretch gap-1 border-b border-chrome-border pr-1.5 pl-2">
        <!-- Every source is in reach: icons (with tooltips) when there are more than two, so none scroll away. -->
        <div role="tablist" aria-label="Sources" class="source-tabs flex min-w-0 items-stretch" bind:this={tabs}>
          {#each spec.sources as s (s.id)}
            <button
              role="tab"
              aria-selected={s.id === source}
              aria-label={s.label}
              title="{s.label} (< >)"
              tabindex="-1"
              class={["source-tab", spec.sources.length > 2 && "source-tab-icon"]}
              data-source={s.id}
              data-action="sidebar.source"
              onclick={() => show(s.id)}
            >
              {#if spec.sources.length > 2}<RailIcon name={s.icon} />{:else}{s.label}{/if}
            </button>
          {/each}
        </div>
        <span class="ml-auto flex items-center gap-0.5">
          {#if spec.filter}
            <button
              class="titlebar-icon"
              aria-label="Filter"
              title="Filter (/)"
              data-action={spec.filter}
              onclick={(e) => press(focusedRow() ?? e.currentTarget, "/")}
            >
              <FilterIcon size={14} strokeWidth={1.5} />
            </button>
          {/if}
          {#if spec.add?.length}
            <button class="titlebar-icon" aria-label="Add" aria-haspopup="menu" title="Add" onclick={(e) => addMenu(e.currentTarget)}>
              <PlusIcon size={14} strokeWidth={1.5} />
            </button>
          {/if}
          <button class="titlebar-icon" aria-label="Hide the sidebar" title="Hide the sidebar (SPC e)" data-action="toggle-tree" onclick={() => onexpand(false)}>
            <CollapseIcon size={14} strokeWidth={1.5} />
          </button>
        </span>
      </div>
      <div class="flex min-h-0 flex-1 flex-col">
        <spec.component bind:this={inner} {ctx} {source} />
      </div>
      {#if menu}
        <ContextMenu label={menu.label} items={menu.items} x={menu.x} y={menu.y} onclose={closeMenu} />
      {/if}
      {#if spec.hints.flat().length}
        <footer role="note" aria-label="Sidebar keys" class="hint-footer">
          <KeyHints hints={spec.hints.flat()} />
        </footer>
      {/if}
    {:else}
      <p class="m-3 text-sm text-chrome-muted">
        The {modeOf(mode).label} sidebar comes with {modeOf(mode).sidebarTicket ?? modeOf(mode).ticket}.
      </p>
    {/if}
  {:else}
    <div role="toolbar" aria-label="Sidebar rail" aria-orientation="vertical" class="flex h-full flex-col items-center gap-1 py-2">
      {#each spec?.sources ?? [] as s (s.id)}
        <button
          class={[
            "flex h-8 w-8 items-center justify-center rounded-md hover:bg-[var(--hover)]",
            s.id === source ? "bg-chrome-selected text-chrome-fg" : "text-chrome-muted",
          ]}
          aria-label={s.label}
          title="{s.label} (SPC e)"
          onclick={() => {
            chosen.set(mode, s.id);
            onexpand(true);
          }}
        >
          <RailIcon name={s.icon} />
        </button>
      {/each}
    </div>
  {/if}
</aside>
