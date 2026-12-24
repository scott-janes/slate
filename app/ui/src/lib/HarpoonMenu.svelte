<script lang="ts" module>
  import type { KeyBinding } from "./keymap";

  export type HarpoonAction = "move" | "down" | "up" | "remove" | "open" | "jump" | "close";

  /** The pin menu's keys; its hints show them too. */
  export const HARPOON_KEYS: KeyBinding<HarpoonAction>[] = [
    { keys: ["j", "k", "ArrowDown", "ArrowUp"], action: "move", label: "move", show: "j/k" },
    { keys: ["J"], action: "down", label: "move down" },
    { keys: ["K"], action: "up", label: "move up" },
    { keys: ["d"], action: "remove", label: "remove" },
    { keys: ["Enter"], action: "open", label: "open" },
    { keys: ["1", "2", "3", "4"], action: "jump", label: "open pin", show: "1-4" },
    { keys: ["Escape", "q"], action: "close", label: "close", show: "<esc>" },
  ];
</script>

<script lang="ts">
  // The Harpoon pin menu (SPC h h): the Space's pins in order. j/k move, J/K
  // move the pin down or up, d removes it (saved at once), <cr> or 1-4 open
  // one, <esc> closes.
  import type { Harpoon } from "./harpoon.svelte";
  import { type KeyHandlers, dispatchKey, keyHints } from "./keymap";

  interface Props {
    harpoon: Harpoon;
    onopen: (path: string) => void;
    onclose: () => void;
  }

  let { harpoon, onopen, onclose }: Props = $props();
  let active = $state(0);

  $effect(() => {
    if (active >= harpoon.pins.length) active = Math.max(0, harpoon.pins.length - 1);
  });

  function swap(by: 1 | -1) {
    const pins = [...harpoon.pins];
    const to = active + by;
    if (to < 0 || to >= pins.length) return;
    [pins[active], pins[to]] = [pins[to], pins[active]];
    active = to;
    void harpoon.set(pins);
  }

  const handlers: KeyHandlers<HarpoonAction> = {
    move: (e) => {
      const n = harpoon.pins.length;
      if (n) active = (active + (e.key === "j" || e.key === "ArrowDown" ? 1 : -1) + n) % n;
    },
    down: () => swap(1),
    up: () => swap(-1),
    remove: () => {
      if (harpoon.pins.length) void harpoon.set(harpoon.pins.filter((_, i) => i !== active));
    },
    open: () => {
      const path = harpoon.pins[active];
      if (path) onopen(path);
    },
    jump: (e) => {
      const path = harpoon.at(Number(e.key));
      if (path) onopen(path);
    },
    close: () => onclose(),
  };

  function keydown(e: KeyboardEvent) {
    if (dispatchKey(HARPOON_KEYS, handlers, e)) {
      e.preventDefault();
      e.stopPropagation();
    }
  }

  function autofocus(node: HTMLElement) {
    node.focus();
  }
</script>

<div
  role="dialog"
  aria-modal="true"
  aria-label="Harpoon"
  tabindex="-1"
  class="fixed inset-0 z-30 flex items-start justify-center bg-black/40 pt-32 outline-none"
  onkeydown={keydown}
  {@attach autofocus}
>
  <div class="relative w-[32rem] rounded-md border border-chrome-border bg-chrome-sidebar px-2 pb-2 pt-4 shadow-2xl">
    <span class="absolute -top-2.5 left-3 bg-chrome-sidebar px-1 text-xs font-semibold text-chrome-accent">Harpoon</span>
    <ol role="listbox" aria-label="Pins" class="text-sm">
      {#each harpoon.pins as path, i (path)}
        <li
          role="option"
          aria-selected={i === active}
          class={["flex cursor-default items-center gap-2 rounded px-2 py-0.5", i === active && "bg-chrome-selected"]}
          onclick={() => onopen(path)}
          onkeydown={() => {}}
          onmousemove={() => (active = i)}
        >
          <span class="w-4 text-chrome-accent">{i + 1}</span>
          <span class="truncate">{path}</span>
        </li>
      {:else}
        <li class="px-2 py-1 text-chrome-muted">No pins yet: SPC h a pins the open Page.</li>
      {/each}
    </ol>
    <p class="mt-2 flex flex-wrap gap-x-3 px-2 text-xs text-chrome-muted" aria-label="Harpoon keys">
      {#each keyHints(HARPOON_KEYS) as [keys, what] (keys)}
        <span><kbd class="text-chrome-fg">{keys}</kbd> {what}</span>
      {/each}
    </p>
  </div>
</div>
