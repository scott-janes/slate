<script lang="ts">
  // The ⌘⇧O Space switcher: the configured Spaces, filtered as you type.
  // Enter or a click opens the chosen Space (`onchoose(name, false)`: the
  // app opens it in its own window); ⌘Enter asks for this window
  // (`onchoose(name, true)`). "Add space…" picks a folder and a name and
  // saves them through the core.
  import { api, type SpaceInfo } from "./api";
  import { isCmd, keysHere } from "./platform";

  interface Props {
    spaces: SpaceInfo[];
    /** This window's Space. */
    current: string | null;
    onchoose: (name: string, here: boolean) => void;
    /** A Space was added; `spaces` is the new list. */
    onadded: (spaces: SpaceInfo[], name: string) => void;
    onclose: () => void;
  }

  let { spaces, current, onchoose, onadded, onclose }: Props = $props();

  let filter = $state("");
  let active = $state(0);
  /** The folder being added, once picked. */
  let adding = $state<{ path: string; name: string } | null>(null);
  let error = $state<string | null>(null);

  const shown = $derived(spaces.filter((s) => s.name.includes(filter.trim().toLowerCase())));

  $effect(() => {
    if (active >= shown.length) active = Math.max(0, shown.length - 1);
  });

  const message = (e: unknown) => (typeof e === "string" ? e : e instanceof Error ? e.message : String(e));

  /** A valid Space name from a folder's name: lowercase, `-` for anything else. */
  function suggestName(path: string): string {
    const base = path.replace(/\/+$/, "").split("/").pop() ?? "";
    return base
      .toLowerCase()
      .replace(/[^a-z0-9-]+/g, "-")
      .replace(/^-+|-+$/g, "");
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      if (adding) adding = null;
      else onclose();
    } else if (adding) {
      return;
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      active = Math.min(shown.length - 1, active + 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      active = Math.max(0, active - 1);
    } else if (e.key === "Enter" && shown[active]) {
      e.preventDefault();
      onchoose(shown[active].name, isCmd(e));
    }
  }

  async function pick() {
    error = null;
    try {
      const path = await api.pickFolder("Add a folder as a Space");
      if (path) adding = { path, name: suggestName(path) };
    } catch (e) {
      error = message(e);
    }
  }

  async function add(e: SubmitEvent) {
    e.preventDefault();
    if (!adding) return;
    const { name, path } = adding;
    try {
      const list = await api.addSpace(name, path);
      adding = null;
      error = null;
      onadded(list, name);
    } catch (e) {
      error = message(e);
    }
  }

  function autofocus(node: HTMLElement) {
    node.focus();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  role="dialog"
  aria-modal="true"
  aria-label="Switch Space"
  tabindex="-1"
  class="scrim z-20 flex items-start justify-center pt-[18vh]"
  onkeydown={keydown}
>
  <div class="dialog w-[480px] overflow-hidden">
    {#if adding}
      <form class="space-y-3 p-4" onsubmit={add}>
        <p class="text-xs text-chrome-muted">Add as a Space</p>
        <p class="truncate text-sm" title={adding.path}>{adding.path}</p>
        <label class="flex items-center gap-3">
          <span class="text-sm">Name</span>
          <input class="field flex-1" type="text" bind:value={adding.name} {@attach autofocus} />
        </label>
        <p class="text-xs text-chrome-muted">Lowercase letters, digits and -; not page or open.</p>
        {#if error}
          <p role="alert" class="text-sm text-chrome-danger">{error}</p>
        {/if}
        <div class="flex justify-end gap-2">
          <button type="button" class="btn btn-quiet" onclick={() => (adding = null)}>Cancel</button>
          <button type="submit" class="btn btn-primary">Add</button>
        </div>
      </form>
    {:else}
      <input
        class="h-12 w-full border-b border-chrome-border bg-transparent px-4 text-[15px] outline-none placeholder:text-chrome-muted"
        type="text"
        aria-label="Filter Spaces"
        placeholder="Open a Space…"
        bind:value={filter}
        oninput={() => (active = 0)}
        {@attach autofocus}
      />
      <ul role="listbox" aria-label="Spaces" class="max-h-80 overflow-y-auto p-1.5">
        {#each shown as space, i (space.name)}
          <li
            role="option"
            aria-selected={i === active}
            class="row h-8 cursor-default"
            onclick={(e) => onchoose(space.name, isCmd(e))}
            onkeydown={() => {}}
            onmousemove={() => (active = i)}
          >
            <span>{space.name}</span>
            <span class="truncate font-mono text-[11px] text-chrome-muted">{space.path}</span>
            {#if space.name === current}
              <span class="row-meta">this window</span>
            {:else if !space.exists}
              <span class="row-meta !text-chrome-danger">missing</span>
            {/if}
          </li>
        {/each}
      </ul>
      {#if error}
        <p role="alert" class="px-3 py-1 text-sm text-chrome-danger">{error}</p>
      {/if}
      <footer class="flex items-center gap-4 border-t border-chrome-border px-3 py-2 text-[11px] text-chrome-muted">
        <button class="btn btn-secondary btn-sm" onclick={pick}>Add space…</button>
        <span class="ml-auto inline-flex items-center gap-1.5"><kbd>↵</kbd> own window</span>
        <span class="inline-flex items-center gap-1.5"><kbd>{keysHere("⌘↵")}</kbd> this window</span>
      </footer>
    {/if}
  </div>
</div>
