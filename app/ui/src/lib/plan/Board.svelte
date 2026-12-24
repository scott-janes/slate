<script lang="ts">
  // PLAN's main view: the Board for this window's Space, in three views
  // (`v` cycles them): Agent, agent Cards in Awaiting you (priority order),
  // In progress, Blocked and Done (narrow, titles only; This week / Last
  // week / All, newest first); Personal, the todos (`todo.md` and `status:
  // todo`) in To do, Doing and Done; All, both, To do first. Recently
  // modified shows too (`r` hides it). Each Card shows its Page, agent and
  // age. Filters by project, agent and kind. The keys are the tables in
  // `board.ts` (`BOARD_KEYS`, `CARD_KEYS`, `MENU_ITEMS`), which the hints show
  // too: h/l column, j/k Card, m then h/l moves the Card a column, > next
  // state, p then 1/2/3 priority, x ticks (adding the Done date), <cr>
  // opens the Page at the Card's line in WRITE (<C-o> comes back) or, on a
  // grill round, the answer split below the Board, `.` the Card's menu
  // (also a right-click), a adds a Card to the Inbox (a todo to `todo.md`
  // in Personal), P makes a plan from a todo, G "Grill with Claude" (makes
  // the plan if needed, copies `/sw:grill "<plan path>"`), / filters (<esc>
  // back), d cycles the Done window. A click opens a Card; the keyboard
  // selects. Cards drag between columns too. Every change goes through
  // slate-core (set_card, answer_grill, add_card, the todo store) as a core
  // edit (the open Page saves first, then shows it); the Board reads again
  // on each, and on changes the watcher reports.
  import { onMount, tick, untrack } from "svelte";
  import { api, type Board, type BoardFilter, type Card, type CardEdit } from "../api";
  import { type KeyHandlers, dispatchKey, keyHints } from "../keymap";
  import { agentName, ago } from "../time";
  import type { ModeViewProps } from "../modes";
  import { message } from "../pageSession.svelte";
  import { INBOX_CARDS, TODO_PAGE } from "../todos";
  import {
    BOARD_KEYS,
    type BoardAction,
    CARD_KEYS,
    type ColumnId,
    DONE_WINDOWS,
    MENU_ITEMS,
    type MenuItem,
    VIEWS,
    chipsOf,
    columnsFor,
    moveChange,
    nextChange,
    pageName,
  } from "./board";
  import GrillSplit from "./GrillSplit.svelte";
  import { latest } from "../latest";

  let { ctx }: ModeViewProps = $props();

  let board = $state<Board | null>(null);
  let filter = $state<BoardFilter>({ project: null, agent: null, kind: null, done: "this-week", view: "agent" });
  let showRecent = $state(true);
  /** The Card whose menu is open (`.` or a right-click), and the item under the cursor. */
  let menu = $state<{ card: Card; at: number } | null>(null);
  let menuHost = $state<HTMLElement>();
  /** The selected column and Card in it. */
  let col = $state(0);
  let row = $state(0);
  /** `p` or `m` typed, waiting for its second key. */
  let pending = $state<"p" | "m" | null>(null);
  /** The grill round open in the answer split. */
  let grill = $state<Card | null>(null);
  /** The new Card's title while `a` asks for it. */
  let adding = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let split = $state<ReturnType<typeof GrillSplit>>();
  let filters = $state<HTMLElement>();
  let addInput = $state<HTMLInputElement>();
  let host = $state<HTMLElement>();
  /** The Card being dragged and the column it came from. */
  let dragged: { card: Card; from: ColumnId } | null = null;

  const columns = $derived(columnsFor(filter.view, showRecent));
  const personalView = $derived(filter.view === "personal");
  const cardsIn = (i: number): Card[] => (board && columns[i] ? board[columns[i].field] : []);
  const selected = $derived(cardsIn(col)[row] ?? null);
  const total = $derived(
    board ? board.todo.length + board.awaiting.length + board.in_progress.length + board.blocked.length : 0,
  );

  const reads = latest();

  /** Reads the Board again, keeping the selection on the Card at `follow` if given. */
  async function load(follow?: { path: string; line: number }) {
    const space = ctx.space;
    if (!space) return;
    const keep = follow ?? (selected ? { path: selected.path, line: selected.line } : null);
    const newest = reads.start();
    try {
      const next = await api.board(space, $state.snapshot(filter));
      if (ctx.space !== space || !newest()) return;
      board = next;
    } catch (e) {
      ctx.report(message(e));
      return;
    }
    if (keep) {
      for (let i = 0; i < columns.length; i++) {
        const at = cardsIn(i).findIndex((c) => c.path === keep.path && c.line === keep.line);
        if (at >= 0) {
          col = i;
          row = at;
          return;
        }
      }
    }
    clamp();
  }

  function clamp() {
    col = Math.max(0, Math.min(col, columns.length - 1));
    row = Math.max(0, Math.min(row, cardsIn(col).length - 1));
  }

  // Reads the Board when the Space or the filter changes (and on mount).
  $effect(() => {
    void ctx.space;
    void $state.snapshot(filter);
    untrack(() => void load());
  });

  onMount(() => {
    const unlisten = api.onPageChanges((batch) => {
      if (batch.space === ctx.space) void load();
    });
    return () => {
      // The view is going away: nothing to do if stopping fails.
      unlisten.then((stop) => stop()).catch(() => {});
    };
  });

  async function change(card: Card, edit: CardEdit) {
    const space = ctx.space;
    if (!space) return;
    if (card.round) {
      ctx.report("A grill round changes as its questions are answered: <cr> on it answers them");
      return;
    }
    try {
      const after = await ctx.coreEdit([card.path], () => api.setCard(space, card.id, edit));
      if (!after) return;
      ctx.report(null);
      await load({ path: after.path, line: after.line });
    } catch (e) {
      ctx.report(message(e));
      await load();
    }
  }

  function moveTo(card: Card, from: ColumnId, to: ColumnId) {
    const edit = moveChange(card, from, to);
    if (edit) void change(card, edit);
  }

  function drop(to: ColumnId) {
    const drag = dragged;
    dragged = null;
    if (drag) moveTo(drag.card, drag.from, to);
  }

  async function openCard(card: Card) {
    if (card.round) {
      grill = card;
      await tick();
      return;
    }
    await ctx.openPage(card.path, card.line);
  }

  async function add() {
    const title = adding?.trim() ?? "";
    adding = null;
    const space = ctx.space;
    if (title && space) {
      try {
        const todo = personalView;
        const page = await (todo
          ? ctx.coreEdit([TODO_PAGE], () => api.addTodo(space, title))
          : ctx.coreEdit(INBOX_CARDS, () => api.addCard(space, title)));
        if (!page) return;
        notice = `Added "${title}" to ${page}`;
        ctx.report(null);
        await load();
        const id = todo ? "todo" : "awaiting-you";
        const at = board?.[todo ? "todo" : "awaiting"].findIndex((c) => c.title === title && c.path === page) ?? -1;
        if (at >= 0) {
          col = columns.findIndex((c) => c.id === id);
          row = at;
        }
      } catch (e) {
        ctx.report(message(e));
      }
    }
    host?.focus();
  }

  function addKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      void add();
    } else if (e.key === "Escape") {
      e.preventDefault();
      adding = null;
      host?.focus();
    }
  }

  function closeSplit(why?: string) {
    grill = null;
    notice = why ?? null;
    host?.focus();
  }

  /** The selected Card if it is a todo, else says P and G are for todos. */
  function todoOrSay(card: Card | null): Card | null {
    if (card?.personal && !card.round) return card;
    if (card) ctx.report("Make plan and Grill with Claude work on todos (Personal view, or To do)");
    return null;
  }

  /** P: an Inbox plan from the todo (Plan template); the todo is ticked with a link to it. */
  async function makePlan(card: Card) {
    try {
      const plan = await ctx.todos.makePlan(card);
      if (!plan) return;
      notice = `Made the plan ${plan}`;
      ctx.report(null);
      await load({ path: card.path, line: card.line });
    } catch (e) {
      ctx.report(message(e));
    }
  }

  /** G: makes the todo's plan if it has none, then copies `/sw:grill "<plan path>"`. */
  async function grillWithClaude(card: Card) {
    try {
      const command = await ctx.todos.grill(card);
      if (!command) return;
      notice = `Copied: ${command}`;
      ctx.report(null);
      await load({ path: card.path, line: card.line });
    } catch (e) {
      ctx.report(message(e));
    }
  }

  /** Opens the menu of `card` (selecting it), focused on its first item. */
  async function openMenu(card: Card) {
    if (card.round) {
      ctx.report("A grill round changes as its questions are answered: <cr> on it answers them");
      return;
    }
    menu = { card, at: 0 };
    await tick();
    menuHost?.focus();
  }

  function closeMenu() {
    menu = null;
    host?.focus();
  }

  function pick(item: MenuItem, card: Card) {
    closeMenu();
    if (item.id === "open") void openCard(card);
    else if (item.id === "tick") void change(card, { done: !card.done });
    else if (item.priority) void change(card, { priority: item.priority });
    else if (item.status) void change(card, { status: item.status, ...(card.done ? { done: false } : {}) });
  }

  /** A key while the menu is open: j/k and <cr>, an item's own key, or <esc>. */
  function menuKey(e: KeyboardEvent): boolean {
    if (!menu) return false;
    const { card } = menu;
    if (e.key === "Escape") closeMenu();
    else if (e.key === "j" || e.key === "k")
      menu.at = Math.max(0, Math.min(MENU_ITEMS.length - 1, menu.at + (e.key === "j" ? 1 : -1)));
    else if (e.key === "Enter") pick(MENU_ITEMS[menu.at], card);
    else {
      const item = MENU_ITEMS.find((i) => i.key === e.key);
      if (item) pick(item, card);
    }
    return true;
  }

  function cycleView() {
    const i = VIEWS.findIndex((v) => v.id === filter.view);
    filter.view = VIEWS[(i + 1) % VIEWS.length].id;
  }

  function cycleDone() {
    const i = DONE_WINDOWS.findIndex((w) => w.id === filter.done);
    filter.done = DONE_WINDOWS[(i + 1) % DONE_WINDOWS.length].id;
  }

  /** What each of the Board's keys does (`BOARD_KEYS`, `CARD_KEYS` in `board.ts`). */
  const handlers: KeyHandlers<BoardAction> = {
    column: (e) => {
      col = Math.max(0, Math.min(columns.length - 1, col + (e.key === "l" ? 1 : -1)));
      row = Math.min(row, Math.max(0, cardsIn(col).length - 1));
    },
    card: (e) => {
      row = Math.max(0, Math.min(cardsIn(col).length - 1, row + (e.key === "j" ? 1 : -1)));
    },
    view: cycleView,
    add: () => {
      adding = "";
      void tick().then(() => addInput?.focus());
    },
    filter: () => {
      filters?.querySelector<HTMLElement>("select[aria-label=Project]")?.focus();
    },
    done: cycleDone,
    recent: () => {
      showRecent = !showRecent;
      clamp();
    },
    open: () => {
      if (selected) void openCard(selected);
    },
    menu: () => {
      if (selected) void openMenu(selected);
    },
    next: () => {
      const edit = selected && nextChange(selected);
      if (selected && edit) void change(selected, edit);
    },
    move: (e) => {
      if (selected) pending = e.key as "m";
    },
    priority: (e) => {
      if (selected) pending = e.key as "p";
    },
    tick: () => {
      if (selected) void change(selected, { done: !selected.done });
    },
    plan: () => {
      const todo = todoOrSay(selected);
      if (todo) void makePlan(todo);
    },
    grill: () => {
      const todo = todoOrSay(selected);
      if (todo) void grillWithClaude(todo);
    },
    close: () => {
      if (!grill) return false;
      closeSplit();
    },
  };

  /** Handles a key while the Board (or its split or menu) has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    if (split?.has(document.activeElement)) return split.key(e);
    if (e.ctrlKey || e.metaKey || e.altKey) return false;
    if (menu) return menuKey(e);
    const card = selected;
    const column = columns[col]?.id;
    if (pending) {
      const was = pending;
      pending = null;
      if (was === "p" && card && ["1", "2", "3"].includes(e.key)) {
        void change(card, { priority: Number(e.key) as 1 | 2 | 3 });
      } else if (was === "m" && card && column && (e.key === "h" || e.key === "l")) {
        const to = columns[col + (e.key === "l" ? 1 : -1)]?.id;
        if (to) moveTo(card, column, to);
      }
      return true;
    }
    return dispatchKey([...BOARD_KEYS, ...CARD_KEYS], handlers, e);
  }

  /** The selected Card's hints: a grill round only answers; P and G are for todos. */
  const cardHints = (card: Card): [string, string][] =>
    card.round
      ? [["<cr>", "answer"]]
      : keyHints(CARD_KEYS.filter((b) => card.personal || (b.action !== "plan" && b.action !== "grill")));

  const select = "field py-0 text-xs";
</script>

<div class="relative flex min-h-0 flex-1 flex-col focus:outline-none" tabindex="-1" bind:this={host}>
  <header class="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-chrome-border px-4 py-1 text-sm">
    <span class="font-semibold">Board</span>
    <span class="text-chrome-muted">{ctx.space ?? ""} · {total} Cards</span>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      role="group"
      aria-label="Filters"
      class="flex items-center gap-2 text-xs"
      bind:this={filters}
      onkeydown={(e) => {
        // <esc> leaves the filters for the Board (the select keeps every other key).
        if (e.key === "Escape") {
          e.preventDefault();
          host?.focus();
        }
      }}
    >
      <select class={select} aria-label="View" value={filter.view} onchange={(e) => (filter.view = e.currentTarget.value as BoardFilter["view"])}>
        {#each VIEWS as v (v.id)}<option value={v.id}>{v.label}</option>{/each}
      </select>
      <select class={select} aria-label="Project" value={filter.project ?? ""} onchange={(e) => (filter.project = e.currentTarget.value || null)}>
        <option value="">all projects</option>
        {#each board?.facets.projects ?? [] as p (p)}<option value={p}>{p}</option>{/each}
      </select>
      <select class={select} aria-label="Agent" value={filter.agent ?? ""} onchange={(e) => (filter.agent = e.currentTarget.value || null)}>
        <option value="">all agents</option>
        {#each board?.facets.agents ?? [] as a (a)}<option value={a}>{a}</option>{/each}
      </select>
      <select class={select} aria-label="Kind" value={filter.kind ?? ""} onchange={(e) => (filter.kind = e.currentTarget.value || null)}>
        <option value="">all kinds</option>
        {#each board?.facets.kinds ?? [] as k (k)}<option value={k}>{k}</option>{/each}
      </select>
      <select class={select} aria-label="Done" value={filter.done} onchange={(e) => (filter.done = e.currentTarget.value as BoardFilter["done"])}>
        {#each DONE_WINDOWS as w (w.id)}<option value={w.id}>{w.label}</option>{/each}
      </select>
    </div>
    <p class="ml-auto flex gap-3 text-xs text-chrome-muted" aria-label="Board keys">
      {#if pending === "p"}
        <span><kbd class="text-chrome-fg">p</kbd> priority: 1 2 3</span>
      {:else if pending === "m"}
        <span><kbd class="text-chrome-fg">m</kbd> move: h l</span>
      {:else}
        {#each keyHints(BOARD_KEYS) as [k, label] (k)}
          <span><kbd class="text-chrome-fg">{k}</kbd> {label}</span>
        {/each}
      {/if}
    </p>
  </header>
  {#if notice}
    <p role="status" class="border-b border-chrome-border px-4 py-1 text-sm text-chrome-muted">{notice}</p>
  {/if}
  {#if adding !== null}
    <label class="flex items-center gap-2 border-b border-chrome-border px-4 py-1 text-sm">
      <span class="text-chrome-muted">{personalView ? "New todo (todo.md)" : "New Card (Inbox)"}</span>
      <input
        class="field min-w-0 flex-1"
        aria-label={personalView ? "New todo" : "New Card"}
        bind:this={addInput}
        bind:value={adding}
        onkeydown={addKey}
      />
    </label>
  {/if}

  <div class="flex min-h-0 flex-1 gap-3 overflow-x-auto p-3">
    {#each columns as column, ci (column.id)}
      <section
        aria-label={column.id === "done" ? `Done ${DONE_WINDOWS.find((w) => w.id === filter.done)?.label.toLowerCase()}` : column.label}
        data-column={column.id}
        class={["flex min-h-0 flex-col", column.id === "done" ? "w-52 shrink-0" : "min-w-56 flex-1"]}
        ondragover={(e) => e.preventDefault()}
        ondrop={(e) => {
          e.preventDefault();
          drop(column.id);
        }}
      >
        <h2 class="mb-2 flex items-center gap-2 text-sm font-semibold">
          <span class="h-2 w-2 rounded-full" style:background={`var(--chips-${column.token})`} aria-hidden="true"></span>
          {column.id === "done" ? `Done ${DONE_WINDOWS.find((w) => w.id === filter.done)?.label.toLowerCase()}` : column.label}
          <span class="font-normal text-chrome-muted">{cardsIn(ci).length}</span>
        </h2>
        <ul role="list" aria-label={column.label} class="min-h-8 space-y-2 overflow-y-auto">
          {#each cardsIn(ci) as card, ri (card.id)}
            <li aria-current={ci === col && ri === row ? "true" : undefined}>
              <button
                type="button"
                tabindex="-1"
                draggable="true"
                data-card={card.id}
                class={[
                  "block w-full cursor-default rounded border px-3 py-2 text-left text-sm",
                  ci === col && ri === row ? "border-chrome-accent bg-chrome-selected" : "border-chrome-border bg-chrome-sidebar",
                  column.id === "done" && "py-1",
                ]}
                ondragstart={() => (dragged = { card, from: column.id })}
                onclick={() => {
                  col = ci;
                  row = ri;
                  void openCard(card);
                }}
                oncontextmenu={(e) => {
                  e.preventDefault();
                  col = ci;
                  row = ri;
                  void openMenu(card);
                }}
              >
                {#if column.id === "done"}
                  <span class="block truncate" title={card.title}>{card.title}</span>
                {:else}
                  <span class="block font-medium">{card.title}</span>
                  <span class="block text-xs text-chrome-muted">
                    {card.personal ? (card.group ?? pageName(card.path)) : pageName(card.path)} · {agentName(card.agent)}
                    {board?.modified[card.path] !== undefined ? ago(board.modified[card.path]) : ""}
                  </span>
                  {#if chipsOf(card).length}
                    <span class="mt-1 flex flex-wrap gap-1">
                      {#each chipsOf(card) as c (c.key)}
                        <span class="chip chip-{c.shape}" data-key={c.key} style="--chip-color: {c.color}">{c.label}</span>
                      {/each}
                    </span>
                  {/if}
                  {#if ci === col && ri === row}
                    <span class="mt-1 block text-xs text-chrome-muted" aria-label="Card keys">
                      {#each cardHints(card) as [k, label], i (k)}
                        {#if i}·{/if} <kbd class="text-chrome-fg">{k}</kbd> {label}
                      {/each}
                    </span>
                  {/if}
                {/if}
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>

  {#if menu}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      role="menu"
      tabindex="0"
      aria-label="Card menu: {menu.card.title}"
      class="absolute right-4 top-20 z-10 w-56 rounded border border-chrome-accent bg-chrome-sidebar p-1 text-sm shadow-lg focus:outline-none"
      bind:this={menuHost}
    >
      {#each MENU_ITEMS as item, i (item.id)}
        <button
          type="button"
          role="menuitem"
          tabindex="-1"
          class={["flex w-full items-center gap-2 rounded px-2 py-0.5 text-left hover:bg-chrome-hover", i === menu.at && "bg-chrome-selected"]}
          onclick={() => menu && pick(item, menu.card)}
        >
          <kbd class="w-8 text-chrome-fg">{item.key === "Enter" ? "<cr>" : item.key}</kbd>
          {item.label}
        </button>
      {/each}
    </div>
  {/if}

  {#if grill && ctx.space}
    {#key grill.path}
      <GrillSplit
        bind:this={split}
        space={ctx.space}
        root={ctx.root}
        pages={ctx.pages}
        card={grill}
        onclose={closeSplit}
        onanswered={() => void load()}
        report={ctx.report}
        coreEdit={ctx.coreEdit}
      />
    {/key}
  {/if}
</div>
