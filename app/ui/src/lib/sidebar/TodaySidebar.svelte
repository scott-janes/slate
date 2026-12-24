<script lang="ts">
  // TODAY's sidebar: the todo lists. Lists (each Space's `todo.md` with
  // today's done count, then this Space's upcoming todos with their due
  // dates) or Done (every Space's todos ticked today); sources switched with
  // < >. While it has focus: j/k move, <cr> (or a click) opens: a list in
  // this Space opens `todo.md` in WRITE, one in another Space brings that
  // Space's window forward, a todo opens at its line; x toggles a todo of
  // this Space. Reads the lists again whenever any Space changes.
  import { onMount } from "svelte";
  import { api, type Card, type TodoList } from "../api";
  import { message } from "../pageSession.svelte";
  import { latest } from "../latest";
  import type { SidebarProps } from "./types";

  let { ctx, source }: SidebarProps = $props();

  let lists = $state<TodoList[]>([]);
  let host = $state<HTMLElement>();

  const here = $derived(ctx.space?.name ?? null);
  const mine = $derived(lists.find((l) => l.space === here) ?? null);
  const doneToday = $derived(lists.flatMap((l) => l.done_today));
  /** Today's todos in a list, open and done. */
  const totalOf = (list: TodoList) => list.today.length + list.done_today.length;

  const reads = latest();

  async function load() {
    const newest = reads.start();
    try {
      const next = await api.todos();
      if (newest()) lists = next;
    } catch (e) {
      ctx.report(message(e));
    }
  }

  onMount(() => {
    void load();
    const unlisten = api.onSpaceChanges(() => void load());
    return () => {
      // The sidebar is going away: nothing to do if stopping fails.
      unlisten.then((stop) => stop()).catch(() => {});
    };
  });

  async function openList(list: TodoList) {
    if (list.space === here) {
      await ctx.open(list.path);
      return;
    }
    try {
      await api.openSpace(list.space);
    } catch (e) {
      ctx.report(message(e));
    }
  }

  async function openTodo(card: Card) {
    if (card.space === here) await ctx.open(card.path);
    else await api.openSpace(card.space).catch((e) => ctx.report(message(e)));
  }

  async function toggle(card: Card) {
    if (card.space !== here) {
      ctx.report(`${card.title} is in ${card.space}: tick it from that Space's window`);
      return;
    }
    try {
      await ctx.coreEdit([card.path], () => api.setCard(card.space, card.id, { done: !card.done }));
      ctx.report(null);
    } catch (e) {
      ctx.report(message(e));
    }
    await load();
  }

  const buttons = () => Array.from(host?.querySelectorAll<HTMLElement>("[data-row]") ?? []);

  function focusedRow(): HTMLElement | null {
    const row = (document.activeElement as HTMLElement | null)?.closest?.<HTMLElement>("[data-row]");
    return row && host?.contains(row) ? row : null;
  }

  export function focus() {
    (buttons()[0] ?? host)?.focus();
  }

  function step(by: 1 | -1) {
    const all = buttons();
    const at = all.indexOf(focusedRow() as HTMLElement);
    all[Math.max(0, Math.min(all.length - 1, at + by))]?.focus();
  }

  /** The todo a focused row shows, if it shows one. */
  function todoOf(row: HTMLElement | null): Card | null {
    const id = row?.dataset.card;
    if (!id) return null;
    const all = [...(mine?.upcoming ?? []), ...doneToday];
    return all.find((c) => c.id === id && c.space === row?.dataset.space) ?? null;
  }

  /** Handles a key while the sidebar has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    if (e.metaKey || e.ctrlKey || e.altKey) return false;
    switch (e.key) {
      case "j":
      case "k":
        step(e.key === "j" ? 1 : -1);
        return true;
      case "x": {
        const card = todoOf(focusedRow());
        if (card) void toggle(card);
        return true;
      }
    }
    return false;
  }

  const rowClass =
    "flex w-full items-center gap-2 truncate rounded px-2 py-0.5 text-left hover:bg-chrome-hover focus:bg-chrome-hover focus:outline-none";
  const heading = "px-2 pt-2 text-xs font-semibold uppercase tracking-wide text-chrome-muted";
</script>

<div class="flex min-h-0 flex-1 flex-col overflow-y-auto px-1 pb-2 text-sm" bind:this={host}>
  {#if source === "done"}
    <p class={heading} aria-hidden="true">Done today</p>
    <ul aria-label="Done today">
      {#each doneToday as card (`${card.space}:${card.id}`)}
        <li>
          <button class={rowClass} data-row data-card={card.id} data-space={card.space} onclick={() => void openTodo(card)}>
            <span aria-hidden="true" style:color="var(--chips-done)">✓</span>
            <span class="truncate text-chrome-muted">{card.title}</span>
            <span class="ml-auto shrink-0 text-xs text-chrome-muted">{card.space}</span>
          </button>
        </li>
      {:else}
        <li class="px-3 py-2 text-chrome-muted">Nothing ticked yet today.</li>
      {/each}
    </ul>
  {:else}
    <p class={heading} aria-hidden="true">By Space</p>
    <ul aria-label="Todo lists">
      {#each lists as list (list.space)}
        <li>
          <button
            class={[rowClass, list.space === here && "bg-chrome-selected"]}
            data-row
            data-space={list.space}
            onclick={() => void openList(list)}
          >
            <span class="truncate">{list.space}/{list.path}</span>
            <span class="ml-auto shrink-0 text-xs" style:color={totalOf(list) && list.done_today.length === totalOf(list) ? "var(--chips-done)" : undefined}
            >
              {list.done_today.length}/{totalOf(list)}
            </span>
          </button>
        </li>
      {/each}
    </ul>
    <p class={heading} aria-hidden="true">Upcoming</p>
    <ul aria-label="Upcoming">
      {#each mine?.upcoming ?? [] as card (card.id)}
        <li>
          <button class={rowClass} data-row data-card={card.id} data-space={card.space} onclick={() => void openTodo(card)}>
            <span class="truncate">{card.title}</span>
            <span class="ml-auto shrink-0 text-xs text-chrome-muted">{card.due?.slice(5)}</span>
          </button>
        </li>
      {:else}
        <li class="px-3 py-1 text-chrome-muted">Nothing pushed to later.</li>
      {/each}
    </ul>
  {/if}
</div>
