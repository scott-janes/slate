<script lang="ts" module>
  import type { KeyBinding } from "../keymap";

  export type TodayAction = "move" | "open" | "add" | "delete" | "toggle" | "tomorrow";

  /** TODAY's sidebar keys; the footer shows them too. */
  export const TODAY_SIDEBAR_KEYS: KeyBinding<TodayAction>[] = [
    { keys: ["j", "k"], action: "move", label: "move", hidden: true },
    { keys: ["Enter"], action: "open", label: "open" },
    { keys: ["a"], action: "add", label: "add" },
    { keys: ["d"], action: "delete", label: "delete" },
    { keys: ["x"], action: "toggle", label: "toggle" },
    { keys: [">"], action: "tomorrow", label: "tomorrow" },
  ];
</script>

<script lang="ts">
  // TODAY's sidebar: the todo lists. Lists (each Space's `todo.md` with
  // today's done count, then this Space's upcoming todos with their due
  // dates) or Done (every Space's todos ticked today); sources switched with
  // < >. While it has focus (keys in `TODAY_SIDEBAR_KEYS`): j/k move, <cr>
  // (or a click) opens: a list in this Space opens `todo.md` in WRITE, one
  // in another Space brings that Space's window forward, a todo opens at
  // its line; `a` adds a todo to this Space's `todo.md`; on a todo of this
  // Space, x toggles it, `>` pushes it to tomorrow (elsewhere `>` switches
  // the source) and `d` deletes its line (after y). The lists and commands
  // are the window's todo store (`ctx.todos`), read again whenever any
  // Space changes.
  import { onMount, tick } from "svelte";
  import { api, type Card, type TodoList } from "../api";
  import { type KeyHandlers, dispatchKey } from "../keymap";
  import { message } from "../pageSession.svelte";
  import { rowNav } from "./rowNav";
  import type { SidebarProps } from "./types";

  let { ctx, source }: SidebarProps = $props();

  let host = $state<HTMLElement>();
  /** The new todo's title while `a` asks for it. */
  let adding = $state<string | null>(null);
  let addInput = $state<HTMLInputElement>();
  /** The todo waiting for y/n before it is deleted. */
  let confirming = $state<Card | null>(null);

  const here = $derived(ctx.space?.name ?? null);
  const lists = $derived(ctx.todos.lists);
  const mine = $derived(ctx.todos.of(here));
  const doneToday = $derived(lists.flatMap((l) => l.done_today));
  /** Today's todos in a list, open and done. */
  const totalOf = (list: TodoList) => list.today.length + list.done_today.length;

  onMount(() => ctx.todos.use());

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

  /** Runs a todo command on a todo of this Space (others say where to go); reports a refusal. */
  async function onTodo(card: Card, verb: string, run: () => Promise<unknown>) {
    if (card.space !== here) {
      ctx.report(`${card.title} is in ${card.space}: ${verb} it from that Space's window`);
      return;
    }
    try {
      await run();
      ctx.report(null);
    } catch (e) {
      ctx.report(message(e));
    }
  }

  const nav = rowNav(() => host);

  export function focus() {
    (nav.rows()[0] ?? host)?.focus();
  }

  /** The todo a focused row shows, if it shows one. */
  function todoOf(row: HTMLElement | null): Card | null {
    const id = row?.dataset.card;
    if (!id) return null;
    const all = [...(mine?.upcoming ?? []), ...doneToday];
    return all.find((c) => c.id === id && c.space === row?.dataset.space) ?? null;
  }

  async function addTodo() {
    const title = adding?.trim() ?? "";
    adding = null;
    const space = here;
    if (title && space) {
      try {
        await ctx.todos.add(space, title);
        ctx.report(null);
      } catch (e) {
        ctx.report(message(e));
      }
    }
    await tick();
    focus();
  }

  function addKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      void addTodo();
    } else if (e.key === "Escape") {
      e.preventDefault();
      adding = null;
      void tick().then(focus);
    }
  }

  async function remove(yes: boolean) {
    const card = confirming;
    confirming = null;
    if (card && yes) await onTodo(card, "delete", () => ctx.todos.remove(card));
    await tick();
    if (!card || !nav.focusWhere((r) => r.dataset.card === card.id)) focus();
  }

  const handlers: KeyHandlers<TodayAction> = {
    move: (e) => nav.step(e.key === "j" ? 1 : -1),
    // A focused row's button takes <cr> itself.
    open: () => false,
    add: () => {
      adding = "";
      void tick().then(() => addInput?.focus());
    },
    delete: () => {
      const card = todoOf(nav.focused());
      if (card) confirming = card;
    },
    toggle: () => {
      const card = todoOf(nav.focused());
      if (card) void onTodo(card, "tick", () => ctx.todos.toggle(card));
    },
    tomorrow: () => {
      const card = todoOf(nav.focused());
      if (!card || card.done) return false;
      void onTodo(card, "push", () => ctx.todos.push(card));
    },
  };

  /** Handles a key while the sidebar has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    if (e.metaKey || e.ctrlKey || e.altKey || adding !== null) return false;
    if (confirming) {
      if (e.key === "y" || e.key === "n" || e.key === "Escape") void remove(e.key === "y");
      return true;
    }
    return dispatchKey(TODAY_SIDEBAR_KEYS, handlers, e);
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
  {#if adding !== null}
    <label class="mx-1 mt-2 flex flex-col gap-0.5 text-xs text-chrome-muted">
      New todo
      <input class="field text-sm" aria-label="New todo" bind:this={addInput} bind:value={adding} onkeydown={addKey} />
    </label>
  {/if}
  {#if confirming}
    <div role="alertdialog" aria-label="Delete todo" class="mx-1 mt-2 rounded border border-chrome-danger p-2 text-sm">
      <p>Delete {confirming.title}? <span class="text-chrome-muted">y / n</span></p>
      <div class="mt-1 flex gap-2">
        <button class="rounded px-2 text-chrome-danger hover:bg-chrome-hover" onclick={() => void remove(true)}>Delete</button>
        <button class="rounded px-2 text-chrome-muted hover:bg-chrome-hover" onclick={() => void remove(false)}>Cancel</button>
      </div>
    </div>
  {/if}
</div>
