<script lang="ts">
  // Open or recent Pages (leader f b): the Pages opened this session, most
  // recent first, then the rest; filtered as you type, Enter or a click
  // opens one, Escape closes.
  interface Props {
    /** Space-relative paths, in the order to show them. */
    pages: string[];
    onopen: (path: string) => void;
    onclose: () => void;
  }

  let { pages, onopen, onclose }: Props = $props();

  let filter = $state("");
  let active = $state(0);

  const shown = $derived(pages.filter((p) => p.toLowerCase().includes(filter.trim().toLowerCase())));

  $effect(() => {
    if (active >= shown.length) active = Math.max(0, shown.length - 1);
  });

  function keydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      onclose();
    } else if (e.key === "ArrowDown" || (e.ctrlKey && e.key === "n")) {
      e.preventDefault();
      active = Math.min(shown.length - 1, active + 1);
    } else if (e.key === "ArrowUp" || (e.ctrlKey && e.key === "p")) {
      e.preventDefault();
      active = Math.max(0, active - 1);
    } else if (e.key === "Enter" && shown[active]) {
      e.preventDefault();
      onopen(shown[active]);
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
  aria-label="Open Page"
  tabindex="-1"
  class="fixed inset-0 z-20 flex items-start justify-center bg-black/30 pt-24"
  onkeydown={keydown}
>
  <div class="w-[32rem] overflow-hidden rounded-lg border border-chrome-border bg-chrome-sidebar shadow-xl">
    <input
      class="w-full border-b border-chrome-border bg-transparent px-3 py-2 outline-none"
      type="text"
      aria-label="Filter Pages"
      placeholder="Open a Page…"
      bind:value={filter}
      oninput={() => (active = 0)}
      {@attach autofocus}
    />
    <ul role="listbox" aria-label="Pages" class="max-h-80 overflow-y-auto py-1">
      {#each shown as path, i (path)}
        <li
          role="option"
          aria-selected={i === active}
          class="cursor-default truncate px-3 py-1 aria-selected:bg-chrome-selected"
          onclick={() => onopen(path)}
          onkeydown={() => {}}
          onmousemove={() => (active = i)}
        >
          {path}
        </li>
      {:else}
        <li class="px-3 py-1 text-chrome-muted">No Pages match.</li>
      {/each}
    </ul>
  </div>
</div>
