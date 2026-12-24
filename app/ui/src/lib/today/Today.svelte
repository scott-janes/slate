<script lang="ts">
  // TODAY, the start screen (alpha style): an ASCII slate header, this
  // Space's todos for today (`todo.md` and `status: todo` Cards: open ones
  // in file order, then those done today), Harpoon 1-4 (TICK-011) as an
  // empty state, Today (Awaiting you, In progress and Blocked agent Cards
  // across every Space, grouped by Space) and this Space's recent Pages.
  // j/k move through every item, todos first; <cr> opens the one under the
  // cursor. On a todo: x toggles it (with its Done date), > pushes it to
  // tomorrow, P makes a plan from it, G copies "Grill with Claude"; a (or
  // t) adds a todo. Every Card and Page also has a single-key action shown
  // beside it, and n makes a new Page. A Card in this Space opens at its
  // line in WRITE (<C-o> comes back); one in another Space brings that
  // Space's window forward. Live: it reads again whenever any Space changes.
  import { onMount, tick } from "svelte";
  import { api, type Card, type RecentPage, type SpaceToday, type TodoList } from "../api";
  import type { ModeViewProps } from "../modes";
  import { message } from "../pageSession.svelte";
  import { latest } from "../latest";
  import { chipsOf } from "../plan/board";
  import { TODO_PAGE, grillCommand } from "../todos";

  let { ctx }: ModeViewProps = $props();

  /** How many recent Pages show. */
  const RECENT = 6;
  /** The keys Cards and Pages get, in order (a, j, k, n, x, c, q, t, h, l and / are kept for other things). */
  const KEYS = "sdfgwertyuiopzvbm".split("");

  const ASCII = [
    "     _       _",
    " ___| | __ _| |_ ___",
    "/ __| |/ _` | __/ _ \\",
    "\\__ \\ | (_| | ||  __/",
    "|___/_|\\__,_|\\__\\___|",
  ].join("\n");

  let groups = $state<SpaceToday[]>([]);
  let lists = $state<TodoList[]>([]);
  /** The new todo's title while `a` asks for it. */
  let adding = $state<string | null>(null);
  let addInput = $state<HTMLInputElement>();
  let recent = $state<RecentPage[]>([]);
  let cursor = $state(0);
  let creating = $state<string | null>(null);
  let createInput = $state<HTMLInputElement>();
  let notice = $state<string | null>(null);

  type Item =
    | { kind: "todo"; card: Card; key?: string }
    | { kind: "card"; card: Card; key?: string }
    | { kind: "page"; path: string; modified: number; key?: string };

  const SECTIONS = [
    { field: "awaiting", label: "Awaiting you" },
    { field: "in_progress", label: "In progress" },
    { field: "blocked", label: "Blocked" },
  ] as const;

  /** This Space's todos. */
  const mine = $derived(lists.find((l) => l.space === ctx.space) ?? null);
  const todos = $derived(mine ? [...mine.today, ...mine.done_today] : []);

  /** Every item in cursor order: todos (no key), Today's Cards by Space, then recent Pages (keyed). */
  const items = $derived.by(() => {
    const keyed: Item[] = [];
    for (const g of groups) for (const s of SECTIONS) for (const card of g[s.field]) keyed.push({ kind: "card", card });
    for (const p of recent) keyed.push({ kind: "page", path: p.path, modified: p.modified });
    return [
      ...todos.map((card): Item => ({ kind: "todo", card })),
      ...keyed.map((item, i) => ({ ...item, key: KEYS[i] })),
    ];
  });
  const indexOfCard = (card: Card) => items.findIndex((i) => i.kind !== "page" && i.card.id === card.id);
  const indexOfPage = (path: string) => items.findIndex((i) => i.kind === "page" && i.path === path);
  const waiting = $derived(groups.reduce((n, g) => n + g.awaiting.length, 0));

  const todayReads = latest();
  const recentReads = latest();

  async function loadToday() {
    const newest = todayReads.start();
    try {
      const [g, l] = await Promise.all([api.today(), api.todos()]);
      if (!newest()) return;
      [groups, lists] = [g, l];
    } catch (e) {
      ctx.report(message(e));
    }
    cursor = Math.min(cursor, Math.max(0, items.length - 1));
  }

  /** The todo under the cursor, if the cursor is on one. */
  const todoAtCursor = () => {
    const item = items[cursor];
    return item?.kind === "todo" ? item.card : null;
  };

  /** Runs a todo command on this Space (it may write `paths`), then reads everything again. */
  async function onTodo(paths: string[], run: (space: string) => Promise<string | void>) {
    const space = ctx.space;
    if (!space) return;
    try {
      const said = await ctx.coreEdit(paths, () => run(space));
      notice = said ?? null;
      ctx.report(null);
    } catch (e) {
      ctx.report(message(e));
    }
    await loadToday();
  }

  const toggle = (card: Card) =>
    onTodo([card.path], async (space) => {
      await api.setCard(space, card.id, { done: !card.done });
    });
  const pushToTomorrow = (card: Card) =>
    onTodo([card.path], async (space) => {
      await api.pushTodo(space, card.id);
      return `${card.title}: tomorrow`;
    });
  const makePlan = (card: Card) => onTodo([card.path], async (space) => `Made the plan ${await api.makePlan(space, card.id)}`);
  const grillWithClaude = (card: Card) =>
    onTodo([], async () => {
      const command = grillCommand(card);
      await api.setClipboardText(command);
      return `Copied: ${command}`;
    });

  async function addTodo() {
    const title = adding?.trim() ?? "";
    adding = null;
    if (!title) return;
    await onTodo([TODO_PAGE], async (space) => {
      await api.addTodo(space, title);
    });
    const at = items.findIndex((i) => i.kind === "todo" && !i.card.done && i.card.title === title);
    if (at >= 0) cursor = at;
  }

  function addKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      void addTodo();
    } else if (e.key === "Escape") {
      e.preventDefault();
      adding = null;
    }
  }

  async function loadRecent() {
    const space = ctx.space;
    if (!space) return;
    const newest = recentReads.start();
    try {
      const pages = await api.recentPages(space, RECENT);
      if (ctx.space === space && newest()) recent = pages;
    } catch (e) {
      ctx.report(message(e));
    }
  }

  $effect(() => {
    if (ctx.space) void loadRecent();
  });

  onMount(() => {
    void loadToday();
    const stops = [
      api.onSpaceChanges((batch) => {
        void loadToday();
        if (batch.space === ctx.space) void loadRecent();
      }),
      api.onPageChanges((batch) => {
        if (batch.space === ctx.space) void loadRecent();
      }),
    ];
    return () => {
      // The view is going away: nothing to do if stopping fails.
      for (const stop of stops) stop.then((s) => s()).catch(() => {});
    };
  });

  async function act(item: Item) {
    if (item.kind === "page") {
      await ctx.openPage(item.path);
    } else if (item.kind === "todo") {
      await ctx.openPage(item.card.path, item.card.line);
    } else if (item.card.space === ctx.space) {
      await ctx.openPage(item.card.path, item.card.line);
    } else {
      try {
        await api.openSpace(item.card.space);
        notice = `${item.card.title} is in ${item.card.space}: its window is in front`;
      } catch (e) {
        ctx.report(message(e));
      }
    }
  }

  async function create() {
    const name = creating?.trim() ?? "";
    creating = null;
    if (!name) return;
    const path = name.endsWith(".md") ? name : `${name}.md`;
    if (await ctx.createPage(path)) await ctx.openPage(path);
  }

  function createKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      void create();
    } else if (e.key === "Escape") {
      e.preventDefault();
      creating = null;
    }
  }

  /** Handles a key while TODAY has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    if (e.ctrlKey || e.metaKey || e.altKey) return false;
    switch (e.key) {
      case "j":
      case "k":
        cursor = Math.max(0, Math.min(items.length - 1, cursor + (e.key === "j" ? 1 : -1)));
        return true;
      case "Enter":
        if (items[cursor]) void act(items[cursor]);
        return true;
      case "n":
        creating = "";
        void tick().then(() => createInput?.focus());
        return true;
      case "a":
      case "t":
        adding = "";
        void tick().then(() => addInput?.focus());
        return true;
      case "x":
      case ">":
      case "P":
      case "G": {
        const card = todoAtCursor();
        if (!card) return true;
        if (e.key === "x") void toggle(card);
        else if (e.key === ">") {
          if (!card.done) void pushToTomorrow(card);
        } else if (e.key === "P") void makePlan(card);
        else void grillWithClaude(card);
        return true;
      }
    }
    const item = items.find((i) => i.key === e.key);
    if (!item) return false;
    cursor = items.indexOf(item);
    void act(item);
    return true;
  }

  const ago = (seconds: number) => {
    const mins = Math.max(0, Math.round((Date.now() / 1000 - seconds) / 60));
    if (mins < 60) return `${mins}m`;
    if (mins < 60 * 24) return `${Math.round(mins / 60)}h`;
    return `${Math.round(mins / (60 * 24))}d`;
  };

  const today = new Date().toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long" });
  const panel = "rounded border border-chrome-border p-3";
  const row = "flex w-full items-center gap-2 rounded px-2 py-0.5 text-left text-sm hover:bg-chrome-hover";
</script>

{#snippet keycap(key: string | undefined)}
  <kbd class="w-5 shrink-0 rounded border border-chrome-border text-center text-xs text-chrome-accent">{key ?? ""}</kbd>
{/snippet}

<div class="min-h-0 flex-1 overflow-y-auto">
  <div class="mx-auto max-w-5xl space-y-4 p-6">
    <header class="text-center">
      <pre role="img" aria-label="slate" class="inline-block text-left leading-tight" style:color="var(--modes-today)">{ASCII}</pre>
      <p class="mt-2 text-sm">
        {today} ·
        <span class="text-chrome-muted">
          {ctx.space ?? ""} · {mine?.done_today.length ?? 0} of {todos.length} done · {waiting} awaiting you
        </span>
      </p>
      <p class="mt-1 flex justify-center gap-4 text-xs text-chrome-muted" aria-label="Start keys">
        <span><kbd class="text-chrome-fg">n</kbd> new Page</span>
        <span><kbd class="text-chrome-fg">a</kbd> add todo</span>
        <span><kbd class="text-chrome-fg">j/k</kbd> move</span>
        <span><kbd class="text-chrome-fg">&lt;cr&gt;</kbd> open</span>
        <span><kbd class="text-chrome-fg">SPC 2</kbd> board</span>
        <span><kbd class="text-chrome-fg">SPC 1</kbd> write</span>
      </p>
      {#if creating !== null}
        <label class="mx-auto mt-2 flex max-w-sm items-center gap-2 text-sm">
          <span class="text-chrome-muted">New Page</span>
          <input class="field min-w-0 flex-1" aria-label="New Page" bind:this={createInput} bind:value={creating} onkeydown={createKey} />
        </label>
      {/if}
      {#if notice}<p role="status" class="mt-1 text-sm text-chrome-muted">{notice}</p>{/if}
    </header>

    <div class="grid gap-4 md:grid-cols-2">
      <section aria-label="Todos" class={panel}>
        <h2 class="mb-1 flex items-baseline gap-2 text-sm font-semibold">
          Today
          <span class="ml-auto text-xs font-normal text-chrome-muted">
            <kbd class="text-chrome-fg">a</kbd> add · <kbd class="text-chrome-fg">x</kbd> toggle ·
            <kbd class="text-chrome-fg">&gt;</kbd> tomorrow · <kbd class="text-chrome-fg">P</kbd> plan ·
            <kbd class="text-chrome-fg">G</kbd> grill
          </span>
        </h2>
        {#if adding !== null}
          <label class="mb-1 flex items-center gap-2 text-sm">
            <span class="text-chrome-muted">New todo</span>
            <input class="field min-w-0 flex-1" aria-label="New todo" bind:this={addInput} bind:value={adding} onkeydown={addKey} />
          </label>
        {/if}
        <ul role="list" aria-label="Today's todos">
          {#each todos as card (card.id)}
            <li>
              <button
                class={[row, indexOfCard(card) === cursor && "bg-chrome-selected"]}
                aria-current={indexOfCard(card) === cursor ? "true" : undefined}
                data-card={card.id}
                onclick={() => (cursor = indexOfCard(card))}
                ondblclick={() => void act(items[indexOfCard(card)])}
              >
                <span data-box class={card.done ? "text-chrome-accent" : "text-chrome-muted"}>{card.done ? "[x]" : "[ ]"}</span>
                <span data-title class={["truncate", card.done && "text-chrome-muted line-through"]}>{card.title}</span>
                {#each chipsOf(card).filter((c) => c.key !== "status") as c (c.key)}
                  <span class="chip chip-{c.shape}" data-key={c.key} style="--chip-color: {c.color}">{c.label}</span>
                {/each}
              </button>
            </li>
          {:else}
            <li class="px-2 text-sm text-chrome-muted">Nothing for today: a adds a todo to todo.md.</li>
          {/each}
        </ul>
        {#if mine?.upcoming.length}
          <p class="mt-1 px-2 text-xs text-chrome-muted">{mine.upcoming.length} upcoming</p>
        {/if}
      </section>
      <section aria-label="Harpoon" class={panel}>
        <h2 class="mb-1 text-sm font-semibold">Harpoon</h2>
        <p class="text-sm text-chrome-muted">Harpoon pins 1–4 come with TICK-011.</p>
      </section>
    </div>

    <section aria-label="Today" class={panel}>
      <h2 class="mb-1 text-sm font-semibold" style:color="var(--chips-awaiting-you)">Today</h2>
      {#each groups as group (group.space)}
        <section aria-label={group.space} class="mt-2">
          <h3 class="text-xs font-semibold uppercase tracking-wide text-chrome-muted">
            {group.space}{group.space === ctx.space ? " (this Space)" : ""}
          </h3>
          {#if !group.awaiting.length && !group.in_progress.length && !group.blocked.length}
            <p class="px-2 text-sm text-chrome-muted">Nothing waiting.</p>
          {/if}
          {#each SECTIONS as s (s.field)}
            {#if group[s.field].length}
              <ul role="list" aria-label={s.label} class="mt-1">
                <li class="px-2 text-xs text-chrome-muted" aria-hidden="true">{s.label}</li>
                {#each group[s.field] as card (card.id)}
                  <li>
                    <button
                      class={[row, indexOfCard(card) === cursor && "bg-chrome-selected"]}
                      aria-current={indexOfCard(card) === cursor ? "true" : undefined}
                      data-card={card.id}
                      onclick={() => {
                        cursor = indexOfCard(card);
                        void act(items[cursor]);
                      }}
                    >
                      {@render keycap(items[indexOfCard(card)]?.key)}
                      <span class="truncate">{card.title}</span>
                      {#each chipsOf(card).filter((c) => c.key !== "status") as c (c.key)}
                        <span class="chip chip-{c.shape}" data-key={c.key} style="--chip-color: {c.color}">{c.label}</span>
                      {/each}
                    </button>
                  </li>
                {/each}
              </ul>
            {/if}
          {/each}
        </section>
      {/each}
    </section>

    <section aria-label="Recent Pages" class={panel}>
      <h2 class="mb-1 text-sm font-semibold">Recent Pages</h2>
      <ul role="list" class="grid gap-x-6 md:grid-cols-2">
        {#each recent as page (page.path)}
          <li>
            <button
              class={[row, indexOfPage(page.path) === cursor && "bg-chrome-selected"]}
              aria-current={indexOfPage(page.path) === cursor ? "true" : undefined}
              data-path={page.path}
              onclick={() => {
                cursor = indexOfPage(page.path);
                void act(items[cursor]);
              }}
            >
              {@render keycap(items[indexOfPage(page.path)]?.key)}
              <span class="truncate">{page.path}</span>
              <span class="ml-auto text-xs text-chrome-muted">{ago(page.modified)}</span>
            </button>
          </li>
        {:else}
          <li class="px-2 text-sm text-chrome-muted">No Pages yet: n makes one.</li>
        {/each}
      </ul>
    </section>
  </div>
</div>
