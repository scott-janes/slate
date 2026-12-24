<script lang="ts">
  // The expanding sidebar (neo-tree style), replacing the old tree pane.
  // Collapsed it is a ~44px rail: the mode's sources as icons, Settings,
  // and the SPC e hint. Expanded (~300px) it shows the Space, the mode's
  // sources as tabs switched with < and >, the mode's sidebar component
  // (`registry.ts`), and the inline keys as footer hints. A mode with no
  // sidebar registered names the ticket that builds it.
  import { tick } from "svelte";
  import { SvelteMap } from "svelte/reactivity";
  import type { AppMode } from "../api";
  import { modeOf } from "../modes";
  import RailIcon from "./RailIcon.svelte";
  import { SIDEBARS } from "./registry";
  import type { SidebarContext, SidebarExports } from "./types";

  interface Props {
    mode: AppMode;
    expanded: boolean;
    ctx: SidebarContext;
    settingsOpen: boolean;
    /** Expand (true) or collapse it. */
    onexpand: (expanded: boolean) => void;
    onswitchspace: () => void;
    onsettings: () => void;
  }

  let { mode, expanded, ctx, settingsOpen, onexpand, onswitchspace, onsettings }: Props = $props();

  const spec = $derived(SIDEBARS[mode]);
  /** The source shown, per mode. */
  const chosen = new SvelteMap<AppMode, string>();
  const source = $derived(chosen.get(mode) ?? spec?.sources[0]?.id ?? "");
  let inner = $state<SidebarExports>();
  let host = $state<HTMLElement>();

  /** Handles a key pressed while the sidebar has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    if (!expanded || !spec) return false;
    // The sidebar's own keys first: TODAY's takes > on a todo (tomorrow).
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
</script>

<aside
  aria-label="Sidebar"
  data-expanded={expanded}
  data-pane={expanded ? "tree" : undefined}
  tabindex="-1"
  class={[
    "flex shrink-0 flex-col border-r border-chrome-border bg-chrome-sidebar focus:outline-none",
    expanded ? "w-[300px]" : "w-11 items-center",
  ]}
  bind:this={host}
>
  {#if expanded}
    <header class="px-1 pt-1">
      <button
        class="w-full rounded px-2 py-1 text-left text-xs font-semibold uppercase tracking-wide text-chrome-muted hover:bg-chrome-hover"
        aria-label="Switch Space (⌘⇧O): {ctx.space?.name ?? ''}"
        title="Switch Space (⌘⇧O)"
        onclick={onswitchspace}
      >
        {ctx.space?.name ?? "…"}
      </button>
    </header>
    {#if spec}
      <div class="flex items-center gap-1 px-2 py-1 text-xs">
        <span class="text-chrome-muted" aria-hidden="true">&lt;</span>
        <div role="tablist" aria-label="Sources" class="flex gap-1">
          {#each spec.sources as s (s.id)}
            <button
              role="tab"
              aria-selected={s.id === source}
              tabindex="-1"
              class="rounded px-1.5 py-0.5 text-chrome-muted hover:bg-chrome-hover aria-selected:bg-chrome-selected aria-selected:text-chrome-fg"
              onclick={() => show(s.id)}
            >
              {s.label}
            </button>
          {/each}
        </div>
        <span class="text-chrome-muted" aria-hidden="true">&gt;</span>
        <span class="ml-auto text-chrome-muted">SPC e</span>
      </div>
      <spec.component bind:this={inner} {ctx} {source} />
      <footer class="border-t border-chrome-border px-2 py-1 text-xs">
        <div role="note" aria-label="Sidebar keys" class="space-y-0.5">
          {#each spec.hints as line, i (i)}
            <p class="flex flex-wrap gap-x-3">
              {#each line as [k, what] (k)}
                <span><kbd class="text-chrome-fg">{k}</kbd> <span class="text-chrome-muted">{what}</span></span>
              {/each}
            </p>
          {/each}
        </div>
        <button
          class="mt-1 w-full rounded px-1 py-0.5 text-left text-chrome-muted hover:bg-chrome-hover"
          aria-pressed={settingsOpen}
          onclick={onsettings}
        >
          Settings
        </button>
      </footer>
    {:else}
      <p class="m-3 text-sm text-chrome-muted">
        The {modeOf(mode).label} sidebar comes with {modeOf(mode).sidebarTicket ?? modeOf(mode).ticket}.
      </p>
      <footer class="mt-auto border-t border-chrome-border p-1">
        <button
          class="w-full rounded px-2 py-1 text-left text-sm text-chrome-muted hover:bg-chrome-hover"
          aria-pressed={settingsOpen}
          onclick={onsettings}
        >
          Settings
        </button>
      </footer>
    {/if}
  {:else}
    <div role="toolbar" aria-label="Sidebar rail" aria-orientation="vertical" class="flex h-full flex-col items-center gap-1 py-2">
      {#each spec?.sources ?? [] as s (s.id)}
        <button
          class={[
            "flex h-8 w-8 items-center justify-center rounded hover:bg-chrome-hover",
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
      <button
        class="mt-auto flex h-8 w-8 items-center justify-center rounded text-chrome-muted hover:bg-chrome-hover"
        aria-label="Settings"
        aria-pressed={settingsOpen}
        title="Settings (⌘,)"
        onclick={onsettings}
      >
        <RailIcon name="settings" />
      </button>
      <span class="text-center text-[10px] leading-tight text-chrome-muted">SPC<br />e</span>
    </div>
  {/if}
</aside>
