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
  class={["sidebar flex shrink-0 flex-col border-r border-chrome-border focus:outline-none", expanded ? "w-[280px]" : "w-11 items-center"]}
  bind:this={host}
>
  {#if expanded}
    {#if spec}
      <div class="flex h-9 shrink-0 items-stretch gap-1 border-b border-chrome-border pr-2 pl-3">
        <!-- More sources than fit scroll sideways; the selected one is kept in view. -->
        <div role="tablist" aria-label="Sources" class="source-tabs flex min-w-0 items-stretch overflow-x-auto" bind:this={tabs}>
          {#each spec.sources as s (s.id)}
            <button role="tab" aria-selected={s.id === source} tabindex="-1" class="source-tab" data-source={s.id} onclick={() => show(s.id)}>
              {s.label}
            </button>
          {/each}
        </div>
        <kbd class="my-auto ml-auto" title="SPC e hides the sidebar">SPC e</kbd>
      </div>
      <div class="flex min-h-0 flex-1 flex-col">
        <spec.component bind:this={inner} {ctx} {source} />
      </div>
      <footer role="note" aria-label="Sidebar keys" class="hint-footer">
        {#each spec.hints.flat() as [k, what] (k)}
          <span><kbd>{k}</kbd> {what}</span>
        {/each}
      </footer>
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
