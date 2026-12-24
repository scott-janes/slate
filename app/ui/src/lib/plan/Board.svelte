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
  import { type KeyHandlers, dispatchKey, footerHints, keyHints } from "../keymap";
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
  import KanbanIcon from "@lucide/svelte/icons/square-kanban";
  import FilterIcon from "@lucide/svelte/icons/list-filter";
  import KindIcon, { KIND_LABELS, kindOf } from "../KindIcon.svelte";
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
  /** The Filters popover (view, agent, kind, Done window) is open. */
  let moreFilters = $state(false);
  let columnsHost = $state<HTMLElement>();
  /** The columns scroll sideways (some are out of view): their edge fades. */
  let overflowing = $state(false);
  /** How many of the popover's filters are set (shown on its button). */
  const setFilters = $derived(
    [filter.view !== "agent", filter.agent, filter.kind, filter.done !== "this-week"].filter(Boolean).length,
  );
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

  type Pill = { unfiled?: true; chip?: ReturnType<typeof chipsOf>[number]; tinted?: boolean };

  /** A column's name: Done says its window. */
  const columnName = (column: (typeof columns)[number]) =>
    column.id === "done" ? `Done ${DONE_WINDOWS.find((w) => w.id === filter.done)?.label.toLowerCase()}` : column.label;
  const kindFor = (card: Card) => (card.page ? kindOf(card.path, card.kind) : "todo");
  /** How much of a Page card's progress is done, in percent. */
  const doneShare = (card: Card) => {
    const p = card.page?.progress;
    return p && p.total ? ((p.total - p.open) / p.total) * 100 : 0;
  };

  /** The Board's own keys in the footer: the moves, then `?` for the rest. */
  const boardHints = footerHints(keyHints(BOARD_KEYS), 4);

  /**
   * A card's one pill: Unfiled, else its priority (P1 tinted, P2 outlined,
   * P3 plain), else a line Card's status (only blocked tinted).
   */
  function pillOf(card: Card): Pill | null {
    if (isUnfiled(card)) return { unfiled: true };
    const chips = chipsOf(card).filter((c) => c.key !== "kind");
    const chip = chips.find((c) => c.key === "priority") ?? chips[0];
    if (!chip) return null;
    return { chip, tinted: (chip.key === "priority" && card.priority === 1) || (chip.key === "status" && card.status === "blocked") };
  }

  /** Whether the columns scroll sideways, for the edge fade. */
  function measure() {
    const el = columnsHost;
    if (el) overflowing = el.scrollLeft + el.clientWidth < el.scrollWidth - 1;
  }

  $effect(() => {
    void columns;
    void board;
    const el = columnsHost;
    if (!el) return;
    measure();
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    observer?.observe(el);
    return () => observer?.disconnect();
  });
</script>

{#snippet pillTag(pill: Pill)}
  <span class="mt-2 flex">
    {#if pill.unfiled}
      <span class="pill" data-testid="unfiled"><span class="dot" aria-hidden="true"></span>Unfiled</span>
    {:else if pill.chip}
      <span
        class={["pill", `chip-${pill.chip.shape}`, pill.tinted && "pill-tinted"]}
        data-key={pill.chip.key}
        style:--pill={pill.chip.color}>{pill.chip.label}</span
      >
    {/if}
  </span>
{/snippet}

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
  <header class="flex h-11 shrink-0 items-center gap-x-2 border-b border-chrome-border px-4">
    <KanbanIcon size={16} strokeWidth={1.5} class="shrink-0 text-chrome-muted" aria-hidden="true" />
    <span class="pane-title">Board</span>
    <span class="truncate text-xs text-chrome-muted">{ctx.space ?? ""} · {total} {total === 1 ? "card" : "cards"}</span>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      role="group"
      aria-label="Filters"
      class="relative ml-auto flex shrink-0 items-center gap-2"
      bind:this={filters}
      onkeydown={(e) => {
        // <esc> leaves the filters for the Board (the select keeps every other key).
        if (e.key === "Escape") {
          e.preventDefault();
          moreFilters = false;
          host?.focus();
        }
      }}
    >
      <select class="field w-44" aria-label="Project" value={filter.project ?? ""} onchange={(e) => (filter.project = e.currentTarget.value || null)}>
        <option value="">All projects</option>
        {#each board?.facets.projects ?? [] as p (p)}<option value={p}>{p}</option>{/each}
      </select>
      <button
        class="btn btn-secondary"
        aria-pressed={unfiledOnly}
        title="Only Inbox Pages no project holds yet (u)"
        onclick={() => {
          unfiledOnly = !unfiledOnly;
          clamp();
        }}
      >
        <span class="badge-dot" aria-hidden="true"></span>Unfiled <span class="text-chrome-muted">{unfiledCount}</span>
      </button>
      <button class="btn btn-secondary" aria-expanded={moreFilters} aria-controls="board-filters" onclick={() => (moreFilters = !moreFilters)}>
        <FilterIcon size={14} strokeWidth={1.5} aria-hidden="true" />Filters{#if setFilters}<span class="count">{setFilters}</span>{/if}
      </button>
      <div id="board-filters" role="dialog" aria-label="More filters" class="dialog absolute top-9 right-0 z-20 w-64 space-y-3 p-3" hidden={!moreFilters}>
        {#snippet row(label: string)}<span class="text-xs text-chrome-muted">{label}</span>{/snippet}
        <label class="grid grid-cols-[64px_1fr] items-center gap-2">
          {@render row("View")}
          <select class="field" aria-label="View" value={filter.view} onchange={(e) => (filter.view = e.currentTarget.value as BoardFilter["view"])}>
            {#each VIEWS as v (v.id)}<option value={v.id}>{v.label}</option>{/each}
          </select>
        </label>
        <label class="grid grid-cols-[64px_1fr] items-center gap-2">
          {@render row("Agent")}
          <select class="field" aria-label="Agent" value={filter.agent ?? ""} onchange={(e) => (filter.agent = e.currentTarget.value || null)}>
            <option value="">all agents</option>
            {#each board?.facets.agents ?? [] as a (a)}<option value={a}>{a}</option>{/each}
          </select>
        </label>
        <label class="grid grid-cols-[64px_1fr] items-center gap-2">
          {@render row("Kind")}
          <select class="field" aria-label="Kind" value={filter.kind ?? ""} onchange={(e) => (filter.kind = e.currentTarget.value || null)}>
            <option value="">all kinds</option>
            {#each board?.facets.kinds ?? [] as k (k)}<option value={k}>{k}</option>{/each}
          </select>
        </label>
        <label class="grid grid-cols-[64px_1fr] items-center gap-2">
          {@render row("Done")}
          <select class="field" aria-label="Done" value={filter.done} onchange={(e) => (filter.done = e.currentTarget.value as BoardFilter["done"])}>
            {#each DONE_WINDOWS as w (w.id)}<option value={w.id}>{w.label}</option>{/each}
          </select>
        </label>
      </div>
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

  <div
    class="board-columns flex min-h-0 flex-1 gap-3 overflow-x-auto px-4 pt-3"
    data-overflowing={overflowing ? "true" : undefined}
    bind:this={columnsHost}
    onscroll={measure}
  >
    {#each columns as column, ci (column.id)}
      <section
        aria-label={columnName(column)}
        data-column={column.id}
        data-focused={ci === col ? "true" : undefined}
        class="flex min-h-0 w-[260px] shrink-0 flex-col"
        ondragover={(e) => e.preventDefault()}
        ondrop={(e) => {
          e.preventDefault();
          drop(column.id);
        }}
      >
        <h2 class="column-head">
          <span class="dot" style:--dot={`var(--chips-${column.token})`} aria-hidden="true"></span>
          <span>{column.id === "done" ? "Done" : column.label}</span>
          <span class="font-normal text-chrome-muted">{cardsIn(ci).length}</span>
        </h2>
        <ul role="list" aria-label={column.label} class="min-h-8 space-y-2 overflow-y-auto pt-2 pb-3">
          {#each cardsIn(ci) as card, ri (card.id)}
            <li aria-current={ci === col && ri === row ? "true" : undefined}>
              <button
                type="button"
                tabindex="-1"
                draggable="true"
                data-card={card.id}
                class="card board-card"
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
                <span class="flex h-4 items-center gap-1.5 text-[11px] text-chrome-muted" data-testid="kind">
                  <KindIcon kind={kindFor(card)} />
                  {card.page ? KIND_LABELS[kindFor(card)] : card.personal ? (card.group ?? pageName(card.path)) : pageName(card.path)}
                  {#if card.page?.progress.total}
                    <span
                      class="ml-auto flex items-center gap-2 font-mono tabular-nums"
                      data-testid="progress"
                      title={progressOf(card)}
                      aria-label={progressOf(card)}
                    >
                      <span class="meter" aria-hidden="true"><i style:width="{doneShare(card)}%"></i></span>
                      {card.page.progress.total - card.page.progress.open}/{card.page.progress.total}
                    </span>
                  {/if}
                </span>
                <span class="mt-1.5 block text-[13px] leading-[18px] font-semibold" data-card-title>{card.title}</span>
                <span class="mt-1 block truncate font-mono text-[11px] text-chrome-muted">
                  {[card.project, agentName(card.agent), board?.modified[card.path] !== undefined ? ago(board.modified[card.path]) : ""]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
                {#if pillOf(card)}
                  {@render pillTag(pillOf(card)!)}
                {/if}
              </button>
            </li>
          {:else}
            <li aria-current={ci === col ? "true" : undefined} class="empty-state">
              {column.id === "blocked" ? "Nothing blocked" : column.id === "awaiting-you" ? "Nothing awaits you" : "Empty"}
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>

  <!-- The hint footer is always there, one line high: the keys change, nothing moves. -->
  <div class="hint-footer gap-6 px-4">
    <p role="note" aria-label="Card keys" class="flex min-w-0 items-center gap-4 overflow-hidden">
      {#each hints as [k, label] (k)}
        <span class="inline-flex items-center gap-1.5"><kbd>{k}</kbd> {label}</span>
      {/each}
    </p>
    <p class="ml-auto flex shrink-0 items-center gap-4" aria-label="Board keys">
      {#each boardHints as [k, label] (k)}
        <span class="inline-flex items-center gap-1.5"><kbd>{k}</kbd> {label}</span>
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
          class={["row", i === menu.at && "selected"]}
          onclick={() => menu && pick(item, menu.card)}
        >
          {item.label}
          <kbd class="ml-auto">{item.key === "Enter" ? "<cr>" : item.key}</kbd>
        </button>
      {/each}
    </div>
  {/if}
  {/if}
</div>
