<script lang="ts">
  // PLAN's main view: the Board for this window's Space, in three views
  // (`v` cycles them): Agent, one Page card per Page (plans, specs,
  // tickets, grill rounds, any Page with a `status:`; see "Page cards" in
  // the format doc) in Awaiting you (priority order), To do, In progress,
  // Blocked and Done (narrow, titles only; This week / Last week / All,
  // newest first); Personal, the todos (`todo.md` and `status: todo`, one
  // line Card each) in To do, Doing and Done; All, both. Recently modified
  // shows too (`r` hides it). A Page card shows its type, project, agent,
  // age and progress (open task lines, a round's open questions). Filters
  // by project, agent and kind. The keys are the tables in `board.ts`
  // (`BOARD_KEYS`, `CARD_KEYS`, `MENU_ITEMS`), whose hints show in a hint
  // line that is always there (so nothing shifts): h/l column (an empty
  // column's placeholder takes the selection), j/k card (kept scrolled into
  // view), m then h/l moves the card a column, > next state, p then 1/2/3
  // priority, x ticks, <cr> opens a Page card's Page at its top in WRITE,
  // a todo at its line (<C-o> comes back) or a grill round full screen
  // (`<esc>` back), `.` the card's menu (also a right-click), a adds a
  // Page card to the Inbox (a todo to `todo.md` in Personal), P makes a
  // plan from a todo, G "Grill with Claude" (makes the plan if needed,
  // copies `/sw:grill "<plan path>"`), / filters (<esc> back), d cycles the
  // Done window. A click opens a card; the keyboard selects. Cards drag
  // between columns too. Every change goes through slate-core (a Page
  // card's frontmatter through set_page, a todo's line through set_card,
  // answer_grill, add_page_card, the todo store) as a core edit (the open
  // Page saves first, then shows it); the Board reads again on each, and on
  // changes the watcher reports.
  import { onMount, tick, untrack } from "svelte";
  import { api, type Board, type BoardFilter, type Card, type CardEdit } from "../api";
  import { type KeyHandlers, dispatchKey, keyHints } from "../keymap";
  import { agentName, ago } from "../time";
  import type { ModeViewProps } from "../modes";
  import { message } from "../pageSession.svelte";
  import { TODO_PAGE } from "../todos";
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
    isUnfiled,
    moveChange,
    nextChange,
    pageEdit,
    pageName,
    progressOf,
  } from "./board";
  import GrillSplit from "./GrillSplit.svelte";
  import { latest } from "../latest";

  let { ctx }: ModeViewProps = $props();

  let board = $state<Board | null>(null);
  let filter = $state<BoardFilter>({ project: null, agent: null, kind: null, done: "this-week", view: "agent" });
  let showRecent = $state(true);
  /** Only Unfiled cards (Inbox Pages no project holds yet): `u`, or the Unfiled button. */
  let unfiledOnly = $state(false);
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
  const cardsIn = (i: number): Card[] => {
    const all = board && columns[i] ? board[columns[i].field] : [];
    return unfiledOnly ? all.filter(isUnfiled) : all;
  };
  /** How many Unfiled cards the Board has (open ones). */
  const unfiledCount = $derived(
    board ? [...board.todo, ...board.awaiting, ...board.in_progress, ...board.blocked].filter(isUnfiled).length : 0,
  );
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

  // Reads the Board when the Space or the filter changes, after a filing (and on mount).
  $effect(() => {
    void ctx.space;
    void ctx.filed;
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

  const ROUND_REFUSED = "A grill round moves to Done once its questions are answered: <cr> on it answers them";

  /** Changes a card: a Page card's frontmatter, or a todo's line. */
  async function change(card: Card, edit: CardEdit) {
    const space = ctx.space;
    if (!space) return;
    if (card.round) {
      ctx.report(ROUND_REFUSED);
      return;
    }
    try {
      const after = await ctx.coreEdit([card.path], () =>
        card.page ? api.setPage(space, card.path, pageEdit(edit)) : api.setCard(space, card.id, edit),
      );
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

  /** A grill round full screen; a Page card's Page at its top; a todo at its line. */
  async function openCard(card: Card) {
    if (card.round) {
      grill = card;
      await tick();
      return;
    }
    await ctx.openPage(card.path, card.page ? 1 : card.line);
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
          : ctx.coreEdit([], () => api.addPageCard(space, title)));
        if (!page) return;
        notice = todo ? `Added "${title}" to ${page}` : `Added "${title}" as ${page}`;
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
      ctx.report(ROUND_REFUSED);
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
    file: () => {
      if (selected && isUnfiled(selected)) ctx.fileToProject(selected.path);
      else if (selected) ctx.report("f files an Unfiled plan (an Inbox Page) to a project");
    },
    unfiled: () => {
      unfiledOnly = !unfiledOnly;
      clamp();
    },
    close: () => {
      if (!grill) return false;
      closeSplit();
    },
  };

  /** Handles a key while the Board (or its split or menu) has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    // A grill round fills the view: its keys only.
    if (grill) return split?.key(e) ?? false;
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

  /** The selected card's hints: a grill round only answers; P and G are for todos. */
  const cardHints = (card: Card): [string, string][] =>
    card.round
      ? [["<cr>", "answer"]]
      : keyHints(
          CARD_KEYS.filter(
            (b) => (card.personal || (b.action !== "plan" && b.action !== "grill")) && (b.action !== "file" || isUnfiled(card)),
          ),
        );

  /** What the hint line shows: the key typed waiting for its second, the selected card's keys, or an empty column. */
  const hints = $derived.by((): [string, string][] => {
    if (pending === "p") return [["p", "priority: 1 2 3"]];
    if (pending === "m") return [["m", "move: h l"]];
    if (selected) return cardHints(selected);
    return [["h/l", unfiledOnly ? "no Unfiled cards here: another column, or u shows all" : "empty column: another column"]];
  });

  // Keeps the selected card (or an empty column's placeholder) in view as j/k/h/l move.
  $effect(() => {
    void col;
    void row;
    void board;
    void tick().then(() =>
      host?.querySelector("[data-column] [aria-current=true]")?.scrollIntoView?.({ block: "nearest", inline: "nearest" }),
    );
  });

  const select = "field py-0 text-xs";
</script>

<div class="relative flex min-h-0 flex-1 flex-col focus:outline-none" tabindex="-1" bind:this={host}>
  {#if grill && ctx.space}
    <!-- A grill round fills the main area; <esc> goes back to the Board. -->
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
  {:else}
  <header class="flex h-12 shrink-0 items-center gap-x-3 border-b border-chrome-border px-4">
    <svg viewBox="0 0 16 16" class="h-4 w-4 text-chrome-muted" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><rect x="2" y="3" width="12" height="10" rx="1.5" /><path d="M6 3v10M10 3v10" /></svg>
    <span class="font-semibold">Board</span>
    <span class="whitespace-nowrap text-chrome-muted">{ctx.space ?? ""} · {total} cards</span>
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
      <button
        class="btn btn-secondary btn-sm"
        aria-pressed={unfiledOnly}
        title="Only Inbox Pages no project holds yet (u)"
        onclick={() => {
          unfiledOnly = !unfiledOnly;
          clamp();
        }}
      >
        <span class="badge-dot" aria-hidden="true"></span>Unfiled {unfiledCount}
      </button>
    </div>
  </header>
  {#if notice}
    <!-- A toast: it floats, so the columns don't move. -->
    <p role="status" class="toast absolute right-4 bottom-10 z-20 max-w-[min(560px,80%)]">
      <span class="h-2 w-2 shrink-0 rounded-full bg-chrome-accent" aria-hidden="true"></span>{notice}
    </p>
  {/if}
  {#if adding !== null}
    <label class="flex items-center gap-2 border-b border-chrome-border px-4 py-1 text-sm">
      <span class="text-chrome-muted">{personalView ? "New todo (todo.md)" : "New Page card (Inbox)"}</span>
      <input
        class="field min-w-0 flex-1"
        aria-label={personalView ? "New todo" : "New Page card"}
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
        data-focused={ci === col ? "true" : undefined}
        class={[
          "flex min-h-0 flex-col rounded-md border p-2",
          column.id === "done" ? "w-52 shrink-0" : "min-w-56 flex-1",
          ci === col ? "border-chrome-accent bg-chrome-selected/30" : "border-transparent",
        ]}
        ondragover={(e) => e.preventDefault()}
        ondrop={(e) => {
          e.preventDefault();
          drop(column.id);
        }}
      >
        <h2 class="mb-2 flex items-center gap-2 border-b border-chrome-border px-1 pb-2 text-sm font-semibold text-chrome-muted">
          <span class="h-2 w-2 rounded-full" style:background={`var(--chips-${column.token})`} aria-hidden="true"></span>
          <span class="text-chrome-fg">{column.id === "done" ? `Done ${DONE_WINDOWS.find((w) => w.id === filter.done)?.label.toLowerCase()}` : column.label}</span>
          <span class="font-normal">{cardsIn(ci).length}</span>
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
                  "block w-full cursor-default rounded-md border px-3 py-2.5 text-left text-sm",
                  ci === col && ri === row
                    ? "border-chrome-accent bg-chrome-selected ring-1 ring-chrome-accent"
                    : "border-chrome-border bg-chrome-sidebar hover:bg-chrome-hover",
                  column.id === "done" && "py-1.5",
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
                  <span class="block font-semibold">{card.title}</span>
                  <span class="block text-xs text-chrome-muted">
                    {#if card.page}
                      {[card.kind, card.project, agentName(card.agent)].filter(Boolean).join(" · ")}
                    {:else}
                      {card.personal ? (card.group ?? pageName(card.path)) : pageName(card.path)} · {agentName(card.agent)}
                    {/if}
                    {board?.modified[card.path] !== undefined ? ago(board.modified[card.path]) : ""}
                  </span>
                  {#if chipsOf(card).length || progressOf(card) || isUnfiled(card)}
                    <span class="mt-2 flex flex-wrap items-center gap-1">
                      {#if isUnfiled(card)}
                        <span class="badge" data-testid="unfiled"><span class="badge-dot" aria-hidden="true"></span>Unfiled</span>
                      {/if}
                      {#each chipsOf(card) as c (c.key)}
                        <span class="chip chip-{c.shape}" data-key={c.key} style="--chip-color: {c.color}">{c.label}</span>
                      {/each}
                      {#if progressOf(card)}
                        <span class="ml-auto text-xs tabular-nums text-chrome-muted" data-testid="progress">{progressOf(card)}</span>
                      {/if}
                    </span>
                  {/if}
                {/if}
              </button>
            </li>
          {:else}
            <li
              aria-current={ci === col ? "true" : undefined}
              class={[
                "empty-state",
                ci === col && "border-chrome-accent text-chrome-fg",
              ]}
            >
              Empty
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>

  <!-- The hint line is always there, one line high: the keys change, nothing moves. -->
  <div class="flex h-9 shrink-0 items-center gap-6 overflow-hidden border-t border-chrome-border px-4">
    <p role="note" aria-label="Card keys" class="flex min-w-0 items-center gap-3 overflow-hidden whitespace-nowrap text-xs text-chrome-muted">
      {#each hints as [k, label] (k)}
        <span><kbd>{k}</kbd> {label}</span>
      {/each}
    </p>
    <p class="ml-auto flex shrink-0 items-center gap-3 whitespace-nowrap text-xs text-chrome-muted" aria-label="Board keys">
      {#each keyHints(BOARD_KEYS) as [k, label] (k)}
        <span><kbd>{k}</kbd> {label}</span>
      {/each}
    </p>
  </div>

  {#if menu}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      role="menu"
      tabindex="0"
      aria-label="Card menu: {menu.card.title}"
      class="dialog absolute right-4 top-20 z-10 w-56 p-1 text-sm focus:outline-none"
      bind:this={menuHost}
    >
      {#each MENU_ITEMS as item, i (item.id)}
        <button
          type="button"
          role="menuitem"
          tabindex="-1"
          class={["flex w-full items-center gap-2 rounded-md px-2 py-1 text-left hover:bg-chrome-hover", i === menu.at && "bg-chrome-selected"]}
          onclick={() => menu && pick(item, menu.card)}
        >
          <kbd class="w-8 text-chrome-fg">{item.key === "Enter" ? "<cr>" : item.key}</kbd>
          {item.label}
        </button>
      {/each}
    </div>
  {/if}
  {/if}
</div>
