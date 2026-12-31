<script lang="ts">
  // The right-click menu, one for every place that has one (Board cards,
  // sidebar rows, the editor, REVIEW hunks, grill questions) and for the
  // title and status bars' menus: the actions for the thing under the
  // pointer, each with its key. It opens at the pointer (kept on screen),
  // takes focus, and is keyboard-navigable: j/k or the arrows move, <cr>
  // runs, an item's own key runs it (a Board key shows as a key; a key only
  // the menu has, its accelerator, shows muted and underlined), <esc> or q closes. A click outside
  // closes it. Items are the registry's (`MenuItem` in `actions.ts`), so an
  // item runs what its key runs.
  import { onMount, tick } from "svelte";
  import type { MenuItem } from "./actions";
  import { keyEvents } from "./press";
  import { keysHere } from "./platform";

  interface Props {
    /** What the menu is for, e.g. "Card menu: Plan — v1". */
    label: string;
    items: MenuItem[];
    /** Where it opens (the pointer, or under the thing for a keyboard open). */
    x: number;
    y: number;
    /** Closed: by <esc>, a click outside, or before an item runs. */
    onclose: () => void;
  }

  let { label, items, x, y, onclose }: Props = $props();

  let at = $state(0);
  onMount(() => (at = Math.max(0, items.findIndex((i) => !i.disabled))));
  let menu = $state<HTMLElement>();
  /** Where it shows, kept inside the window once measured. */
  let left = $state(0);
  let top = $state(0);

  onMount(() => {
    left = x;
    top = y;
    void tick().then(() => {
      const r = menu?.getBoundingClientRect();
      if (r && r.width) {
        left = Math.max(4, Math.min(x, window.innerWidth - r.width - 4));
        top = Math.max(4, Math.min(y, window.innerHeight - r.height - 4));
      }
      menu?.focus();
    });
  });

  /** The one key `keys` is (`1`, `x`, `<cr>`), if it is one key. */
  function oneKey(keys: string | undefined): KeyboardEventInit | null {
    if (!keys) return null;
    const events = keyEvents(keys);
    return events.length === 1 ? events[0] : null;
  }

  function choose(item: MenuItem | undefined) {
    if (!item || item.disabled) return;
    onclose();
    item.run();
  }

  function step(by: 1 | -1) {
    if (!items.some((i) => !i.disabled)) return;
    let next = at;
    do next = (next + by + items.length) % items.length;
    while (items[next].disabled);
    at = next;
  }

  function keydown(e: KeyboardEvent) {
    // The menu is modal: no key reaches the window behind it.
    e.stopPropagation();
    key(e);
  }

  /** A key for the menu (its own, or passed on by its owner before it has focus); true if taken. */
  export function key(e: KeyboardEvent): boolean {
    if (e.metaKey || e.altKey) return false;
    e.preventDefault();
    if (e.key === "Escape" || e.key === "q") onclose();
    else if (e.key === "j" || e.key === "ArrowDown") step(1);
    else if (e.key === "k" || e.key === "ArrowUp") step(-1);
    else if (e.key === "Enter" && !e.ctrlKey) choose(items[at]);
    else {
      // A menu accelerator first, then an item's own one-key key.
      const is = (k: KeyboardEventInit | null) => !!k && k.key === e.key && !!k.ctrlKey === e.ctrlKey;
      choose(items.find((i) => is(oneKey(i.accel))) ?? items.find((i) => is(oneKey(i.keys))));
    }
    return true;
  }
</script>

<!-- A click (or right-click) anywhere else closes it. -->
<div
  class="fixed inset-0 z-40"
  role="presentation"
  data-testid="menu-backdrop"
  onmousedown={(e) => {
    e.preventDefault();
    onclose();
  }}
  oncontextmenu={(e) => {
    e.preventDefault();
    onclose();
  }}
></div>
<div
  role="menu"
  tabindex="-1"
  aria-label={label}
  class="dialog fixed z-50 w-64 p-1 text-sm focus:outline-none"
  style:left="{left}px"
  style:top="{top}px"
  bind:this={menu}
  onkeydown={keydown}
>
  {#each items as item, i (item.action + i)}
    {#if item.separator}<hr class="my-1 border-chrome-border" />{/if}
    <button
      type="button"
      role="menuitem"
      tabindex="-1"
      class={["row", i === at && "selected", item.disabled && "text-chrome-muted"]}
      data-action={item.action}
      aria-disabled={item.disabled || undefined}
      onmousemove={() => {
        if (!item.disabled) at = i;
      }}
      onclick={() => choose(item)}
    >
      <span class="min-w-0 flex-1 truncate">{item.label}</span>
      {#if item.accel}<span class="menu-accel" data-accel title="In this menu">{item.accel}</span>{/if}
      {#if item.keys}<kbd class={item.accel ? "" : "ml-auto"}>{keysHere(item.keys)}</kbd>{/if}
    </button>
  {/each}
</div>

<style>
  /* A key only this menu has: not a key of the view, so not drawn as one. */
  .menu-accel {
    margin-left: auto;
    min-width: 1ch;
    font-size: 11px;
    color: var(--chrome-muted);
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .menu-accel + kbd {
    margin-left: 0.5rem;
  }
</style>
