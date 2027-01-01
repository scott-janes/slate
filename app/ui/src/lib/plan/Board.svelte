<script lang="ts">
  // BOARD's main view: the Board for this window's Space, in three views
  // (`v` cycles them): Agent, one Page card per Page (plans, specs,
  // tickets, grill rounds, any Page with a `status:`; see "Page cards" in
  // the format doc) in Awaiting you (priority order), To do, Doing,
  // Blocked and Done (narrow, titles only; This week, Last week or All,
  // newest first); Personal, the todos (`todo.md` and `status: todo`, one
  // line Card each) in To do, Doing and Done; All, both. Recently modified
  // shows when `r` turns it on. A Page card shows its type, project, agent,
  // age and progress (open task lines, a round's open questions). Filters
  // (the header's popover) by project, agent and kind; each one set is a
  // chip in the header. The keys are the tables in `board.ts`
  // (`BOARD_KEYS`, `CARD_KEYS`, `MENU_ITEMS`), whose hints show in a hint
  // line that is always there (so nothing shifts): h/l column (an empty
  // column's placeholder takes the selection), j/k card (kept scrolled into
  // view), m then h/l moves the card a column, > next state, p then 1/2/3
  // priority, x ticks, <cr> opens a Page card's Page at its top in WRITE,
  // a todo at its line (<C-o> comes back) or a grill round full screen
  // (`<esc>` back), `.` the card's menu (also a right-click), a adds a
  // Page card to the Inbox (a todo to `todo.md` in Personal), P makes a
  // plan from a todo, G "Grill with Claude" (makes the plan if needed,
  // copies `/sw:grill "<plan path>"`), / filters (<esc> back), D cycles the
  // Done window. A click opens a card; the keyboard selects. Cards drag
  // between columns too. Every change goes through slate-core (a Page
  // card's frontmatter through set_page, a todo's line through set_card,
  // answer_grill, add_page_card, the todo store) as a core edit (the open
  // Page saves first, then shows it); the Board reads again on each, and on
  // changes the watcher reports. `z` (or the header's toggle) switches the
  // cards between comfortable and compact (one line each), remembered per
  // window in the session. Its parts: `BoardColumn.svelte` (a column),
  // `BoardCard.svelte` (what a card shows), `BoardHeader.svelte` (the
  // header and its filters).
  import { onMount, tick, untrack } from "svelte";
  import { api, type AgentKind, type Board, type BoardFilter, type Card, type CardEdit, type Density, type RepoStatus } from "../api";
  import { type KeyHandlers, dispatchKey, footerHints, keyHints } from "../keymap";
  import type { BoardViewState, ModeViewProps } from "../modes";
  import { message } from "../pageSession.svelte";
  import { TODO_PAGE, planMade } from "../todos";
  import {
    BOARD_KEYS,
    type BoardAction,
    CARD_KEYS,
    type ColumnId,
    DEFAULT_FILTER,
    DONE_WINDOWS,
    type FilterChip,
    filterChips,
    menuItems,
    type MenuItem as BoardMenuItem,
    VIEWS,
    columnsFor,
    doneCount,
    hasTickets,
    isUnfiled,
    moveChange,
    nextChange,
    pageEdit,
    UNFILED_TIP,
    PLAN_ONLY_KEYS,
  } from "./board";
  import GrillSplit from "./GrillSplit.svelte";
  import PlanViews, { type PlanView } from "./PlanViews.svelte";
  import BoardColumn from "./BoardColumn.svelte";
  import BoardHeader from "./BoardHeader.svelte";
  import { isTicket, planOf } from "./repo";
  import { PLAN_ROW_KEYS, type PlanRow, buildable, planRows, rowGuard, rowHints, worktreeable } from "./planTickets";
  import { heldReason } from "./guard";
  import { NOT_CONNECTED } from "../agent/agents.svelte";
  import SpecApprove from "./SpecApprove.svelte";
  import { latest } from "../latest";
  import KeyHints from "../KeyHints.svelte";
  import ContextMenu from "../ContextMenu.svelte";
  import { type MenuItem, scopedItem } from "../actions";
  import { press } from "../press";

  let { ctx }: ModeViewProps = $props();

  let board = $state<Board | null>(null);
  // Opens on the window's Done window (kept across leaving BOARD): read once, then the Board owns it.
  // svelte-ignore state_referenced_locally
  let filter = $state<BoardFilter>({ ...DEFAULT_FILTER, done: ctx.boardView?.done ?? DEFAULT_FILTER.done });
  /** Comfortable or compact cards (`z`): this window's, from the session. */
  let density = $state<Density>("comfortable");
  /** Recently modified: hidden until `r` (the Board is work, not files). */
  let showRecent = $state(false);
  /** Done shows its count until `l` into it, or Enter or a click on it. */
  let doneOpen = $state(false);
  /** The plan cards expanded to list their tickets, by path. */
  let expanded = $state<string[]>([]);
  /** On an expanded plan card: the row of its list selected (`planRows`), or null for the card. */
  let sub = $state<number | null>(null);
  /** The plan cards whose done tickets show, by path. */
  // Kept by the window (`ctx.boardView`) so it lasts until the app quits; else its own.
  const ownView = $state<BoardViewState>({ doneShown: [], done: DEFAULT_FILTER.done });
  // svelte-ignore state_referenced_locally
  const view = ctx.boardView ?? ownView;
  // The Done window is the window's, so BOARD's sidebar lists what the Board shows.
  $effect(() => {
    view.done = filter.done;
  });
  /** The spec open for approval. */
  let approving = $state<Card | null>(null);
  let approveView = $state<ReturnType<typeof SpecApprove>>();
  /** Only Unfiled cards (Inbox Pages no project holds yet): `u`, or the Unfiled button. */
  let unfiledOnly = $state(false);
  /** The Card whose menu is open (`.` or a right-click), and where it opened. */
  let menu = $state<{ card: Card; x: number; y: number } | null>(null);
  let menuView = $state<ReturnType<typeof ContextMenu>>();
  /** The selected column and Card in it. */
  let col = $state(0);
  let row = $state(0);
  /** `p` or `m` typed, waiting for its second key. */
  let pending = $state<"p" | "m" | null>(null);
  /** The grill round open in the answer split. */
  let grill = $state<Card | null>(null);
  /** A plan's pipeline or stack filling the view (`i`, `s`). */
  let planView = $state<{ plan: string; view: PlanView } | null>(null);
  let planViews = $state<ReturnType<typeof PlanViews>>();
  /** Ticket cards' repo status as it arrives (null: no repo, or it couldn't be read), by path. */
  let repoStatus = $state<Record<string, RepoStatus | null>>({});
  /** The new Card's title while `a` asks for it. */
  let adding = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let split = $state<ReturnType<typeof GrillSplit>>();
  let headerView = $state<ReturnType<typeof BoardHeader>>();
  /** The Filters popover (view, agent, kind, Unfiled) is open. */
  let moreFilters = $state(false);
  let columnsHost = $state<HTMLElement>();
  /** The columns scroll sideways (some are out of view): their edge fades. */
  let overflowing = $state(false);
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
  const isExpanded = (card: Card | null) => !!card && hasTickets(card) && expanded.includes(card.path);
  /** An expanded plan card's rows; none on any other card. */
  const rowsOf = (card: Card | null): PlanRow[] =>
    card && isExpanded(card) ? planRows(card.page!.tickets!, view.doneShown.includes(card.path)) : [];
  /** The row selected on an expanded plan card. */
  const selectedRow = $derived(sub !== null ? (rowsOf(selected)[sub] ?? null) : null);
  const isCollapsed = (id: ColumnId) => id === "done" && !doneOpen;
  const doneColumn = $derived(columns.findIndex((c) => c.id === "done"));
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
      readRepoStatus(space, next);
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

  /**
   * Asks the core for each ticket card's repo status (git, and gh for its
   * PR) in the background: the Board never waits for it, and a ticket whose
   * repo can't be read just shows none.
   */
  function readRepoStatus(space: string, b: Board) {
    const tickets = [...b.awaiting, ...b.todo, ...b.in_progress, ...b.blocked, ...b.done].filter(isTicket);
    for (const t of tickets) {
      api
        .repoStatus(space, t.path)
        .then((s) => {
          if (ctx.space === space) repoStatus[t.path] = s;
        })
        .catch(() => {
          if (ctx.space === space) repoStatus[t.path] = null;
        });
    }
  }

  /** Opens the pipeline or stack of the selected card's plan (an expanded plan's ticket: that plan). */
  function showPlan(view: PlanView) {
    const card = selected;
    const plan = card ? planOf(card) : null;
    if (!plan) {
      if (card) ctx.report("i and s show a plan's pipeline and stack: this card isn't in a plan");
      return;
    }
    planView = { plan, view };
  }

  function clamp() {
    col = Math.max(0, Math.min(col, columns.length - 1));
    row = Math.max(0, Math.min(row, cardsIn(col).length - 1));
    if (!isExpanded(selected)) sub = null;
    else if (sub !== null) sub = Math.min(sub, rowsOf(selected).length - 1);
  }

  /** Shows or folds a plan card's done tickets, keeping its "N done" row selected. */
  function toggleDone(card: Card, open = !view.doneShown.includes(card.path)) {
    const rest = view.doneShown.filter((p) => p !== card.path);
    view.doneShown = open ? [...rest, card.path] : rest;
    const at = rowsOf(card).findIndex((r) => r.kind === "done");
    if (at >= 0) sub = at;
  }

  /** Selects the listed ticket `id` on the selected plan card (what a blocked row waits on). */
  function goToTicket(id: string) {
    const at = rowsOf(selected).findIndex((r) => r.kind === "ticket" && r.ticket.id === id);
    if (at >= 0) sub = at;
    else ctx.report(`${id} isn't in the first rows: the Pipeline (i) lists every ticket`);
  }

  /** The keys on a selected row of an expanded plan card; false lets the Board's own have it. */
  const rowHandlers: KeyHandlers<"build" | "worktree" | "open" | "done"> = {
    build: () => {
      // A row it can't build takes R too, so R never falls through to the plan.
      if (!buildable(selectedRow)) {
        const held = heldReason(rowGuard(selectedRow));
        if (held) ctx.report(held);
        return;
      }
      runPath(selected!.space, selectedRow.ticket.path);
    },
    worktree: () => {
      const row = selectedRow;
      if (worktreeable(row) && row?.kind === "ticket") void ctx.agents?.runWorktree(selected!.space, row.ticket.path);
      else ctx.report("W builds a ready ticket in its own worktree while another of its plan is building");
    },
    open: () => {
      const row = selectedRow;
      if (row?.kind === "more") showPlan("pipeline");
      else if (row?.kind === "done") toggleDone(selected!);
      else if (row && row.ticket.group !== "done" && row.ticket.blocked_by.length) goToTicket(row.ticket.blocked_by[0]);
      else if (row) void ctx.openPage(row.ticket.path, 1);
    },
    done: (e) => {
      const card = selected!;
      const row = selectedRow;
      const shown = view.doneShown.includes(card.path);
      if (row?.kind === "done" && e.key === "l" && !shown) return toggleDone(card, true);
      if (row?.kind === "ticket" && row.ticket.group === "done" && e.key === "h") return toggleDone(card, false);
      if (row?.kind === "done" && e.key === "h" && shown) return toggleDone(card, false);
      return false;
    },
  };

  function expand(card: Card, open: boolean) {
    expanded = open ? [...expanded.filter((p) => p !== card.path), card.path] : expanded.filter((p) => p !== card.path);
    sub = null;
  }

  /** Moves to column `to`: Done opens as it is entered and closes as it is left. */
  function toColumn(to: number) {
    col = Math.max(0, Math.min(columns.length - 1, to));
    doneOpen = col === doneColumn;
    row = Math.min(row, Math.max(0, cardsIn(col).length - 1));
    sub = null;
  }

  // What agents are doing, as a key: a change can move the in-progress guard.
  const activityKey = $derived((ctx.agents?.activity ?? []).map((a) => `${a.space}/${a.page}:${a.state}`).join());

  // Reads the Board when the Space, the filter or agent activity changes, after a filing (and on mount).
  $effect(() => {
    void ctx.space;
    void ctx.filed;
    void activityKey;
    void $state.snapshot(filter);
    untrack(() => void load());
  });

  // The status bar's counts were clicked: the Agent view, that column selected.
  $effect(() => {
    const want = ctx.boardColumn;
    if (!want) return;
    untrack(() => {
      ctx.clearBoardColumn?.();
      filter.view = "agent";
      unfiledOnly = false;
      const at = columnsFor("agent", showRecent).findIndex((c) => c.id === want);
      if (at < 0) return;
      col = at;
      row = 0;
      sub = null;
    });
  });

  onMount(() => {
    api.boardDensity().then(
      (d) => (density = d),
      (e) => ctx.report(message(e)),
    );
    const unlisten = api.onPageChanges((batch) => {
      if (batch.space === ctx.space) void load();
    });
    // A sync may bring only what was reviewed elsewhere, which no Page
    // shows: cards that waited for it don't now.
    const unlistenHistory = api.onHistory((space) => {
      if (space === ctx.space) void load();
    });
    return () => {
      // The view is going away: nothing to do if stopping fails.
      unlisten.then((stop) => stop()).catch(() => {});
      unlistenHistory.then((stop) => stop()).catch(() => {});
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
        card.page ? api.setPage(space, card.path, pageEdit(edit)) : api.setTask(space, card.id, edit),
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

  /**
   * Enter or a click on a card: its action when it has one (a grill round
   * full screen, a spec to approve, a ticket or its code to review in REVIEW),
   * else a plan with tickets expands or collapses, else its Page opens at
   * its top in WRITE (a todo at its line).
   */
  async function openCard(card: Card) {
    const action = card.page?.action?.kind;
    if (card.round) {
      grill = card;
      await tick();
      return;
    }
    if (action === "approve") {
      approving = card;
      await tick();
      return;
    }
    if (action === "review") {
      ctx.reviewPage(card.path);
      return;
    }
    if (action === "code-review") {
      ctx.reviewCode(card.path);
      return;
    }
    if (!action && hasTickets(card)) {
      expand(card, !isExpanded(card));
      return;
    }
    await ctx.openPage(card.path, card.page ? 1 : card.line);
  }

  /** A card the review gate holds (its Review first, or R): REVIEW on what holds it. */
  function reviewFirst(card: Card) {
    if (card.page?.type === "plan") ctx.reviewPlan(card.path);
    else ctx.reviewPage(card.path);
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
          : ctx.coreEdit([], () => api.addCard(space, title)));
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
    approving = null;
    if (why) void load();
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
      planMade(ctx, plan);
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

  /** Opens the menu of `card` (selecting it) at the pointer, else under the card; it takes focus. */
  function openMenu(card: Card, at?: { x: number; y: number }) {
    if (card.round) {
      ctx.report(ROUND_REFUSED);
      return;
    }
    const el = host?.querySelector(`[data-card="${CSS.escape(card.id)}"]`)?.getBoundingClientRect();
    menu = { card, ...(at ?? { x: (el?.left ?? 0) + 24, y: (el?.bottom ?? 80) - 8 }) };
  }

  /** The card's menu: every card key and the menu's own items, each with its key; a Board key is pressed, so it runs as typed. */
  function cardMenu(card: Card): MenuItem[] {
    const onBoard = (action: string, keys: string, more: Partial<MenuItem> = {}) => ({
      ...scopedItem(action, () => host ?? null),
      run: () => press(host ?? document.body, keys.replace(/\s+/g, "")),
      ...more,
    });
    const common = menuItems(card).filter((i) => i.id !== "run" && i.id !== "anyway" && i.id !== "sessions");
    // Board keys show as keys; the rest are the menu's own accelerators.
    const boardKey: Record<string, string> = { open: "<cr>", tick: "x", p1: "p 1", p2: "p 2", p3: "p 3" };
    /** The Board key an item is the click place of too. */
    const cardAction: Record<string, string> = { open: "card.open", p1: "card.priority", p2: "card.priority", p3: "card.priority", tick: "card.tick" };
    const item = (i: BoardMenuItem, separator = false): MenuItem => ({
      action: cardAction[i.id] ? `card-menu.${i.id} ${cardAction[i.id]}` : `card-menu.${i.id}`,
      label: i.label,
      keys: boardKey[i.id],
      accel: boardKey[i.id] === (i.key === "Enter" ? "<cr>" : i.key) ? undefined : i.key,
      separator,
      run: () => pick(i, card),
    });
    const extra = menuItems(card).filter((i) => i.id === "run" || i.id === "anyway" || i.id === "sessions");
    const items: MenuItem[] = [
      item(common[0]),
      onBoard("card.next", ">", { label: "Next state", keys: ">" }),
      onBoard("card.move", "m h", { label: "Move left", keys: "m h", disabled: col === 0 }),
      onBoard("card.move", "m l", { label: "Move right", keys: "m l", disabled: col >= columns.length - 1 }),
      ...common.slice(1).map((i) => item(i, i.id === "p1" || i.id === "awaiting-you" || i.id === "tick")),
    ];
    if (card.personal && !card.round)
      items.push(onBoard("card.plan", "P", { label: "Make plan", keys: "P", separator: true }), onBoard("card.grill", "G", { label: "Grill with Claude", keys: "G" }));
    if (isUnfiled(card)) items.push(onBoard("card.file", "f", { label: "Move to project…", keys: "f", separator: true }));
    if (planOf(card))
      items.push(
        onBoard("card.pipeline", "i", { label: "Pipeline", keys: "i", separator: true }),
        onBoard("card.stack", "s", { label: "Stack", keys: "s" }),
      );
    items.push(...extra.map((i, n) => item(i, n === 0)));
    if (card.page)
      items.push(
        { action: "copy-link", label: "Copy link", accel: "y", separator: true, run: () => void ctx.copyLink?.(card.path) },
        { action: "copy-for-claude", label: "Copy for Claude", accel: "c", run: () => void ctx.copyForClaude?.(card.path) },
      );
    return items;
  }

  function closeMenu() {
    menu = null;
    host?.focus();
  }

  /**
   * Every run from the Board (R, the run icon, the menu's Run, a row's ▶,
   * SPC a a/s): `path`'s next step with `agent`, else the default, which
   * must be set up (a picked agent's own errors come from slate-core).
   */
  async function runPath(space: string, path: string, agent: AgentKind | null = null, anyway = false) {
    if (!agent && ctx.agents?.connected === false) return ctx.report(`No agent to run: ${NOT_CONNECTED}`);
    // On a plan whose Ticket Run Plan is parallel or continuous, Run is that run (as WRITE's Run button is).
    if (!anyway && (path === "plan.md" || path.endsWith("/plan.md"))) {
      const run = await api.ticketRunPlan(space, path).catch(() => null);
      if (run && run.mode !== "one") {
        await ctx.agents?.runPlan(space, path, agent, run);
        return;
      }
    }
    await ctx.agents?.run(space, path, agent, null, anyway);
  }

  /** The card's run icon (and its menu's Run): the next step. */
  const runCard = (card: Card, agent: AgentKind | null = null) => runPath(card.space, card.path, agent);

  /** The plan a card belongs to (its own plan.md for a plan). */
  const planOfCard = (card: Card) => (card.kind === "plan" ? card.path : (card.page?.plan ?? card.path));

  function pick(item: BoardMenuItem, card: Card) {
    closeMenu();
    if (item.id === "run") runCard(card);
    else if (item.id === "anyway") runPath(card.space, card.path, null, true);
    else if (item.id === "sessions") ctx.agents?.openSessions(card.space, planOfCard(card));
    else if (item.id === "open") void openCard(card);
    else if (item.id === "tick") void change(card, { done: !card.done });
    else if (item.priority) void change(card, { priority: item.priority });
    else if (item.status) void change(card, { status: item.status, ...(card.done ? { done: false } : {}) });
  }

  function cycleView() {
    const i = VIEWS.findIndex((v) => v.id === filter.view);
    filter.view = VIEWS[(i + 1) % VIEWS.length].id;
  }

  /** `z`: comfortable ⇄ compact, recorded for this window's session. */
  function toggleDensity() {
    density = density === "compact" ? "comfortable" : "compact";
    api.setBoardDensity(density).catch((e) => ctx.report(message(e)));
  }

  function cycleDone() {
    const i = DONE_WINDOWS.findIndex((w) => w.id === filter.done);
    filter.done = DONE_WINDOWS[(i + 1) % DONE_WINDOWS.length].id;
  }

  function toggleRecent() {
    showRecent = !showRecent;
    clamp();
  }

  function toggleUnfiled() {
    unfiledOnly = !unfiledOnly;
    clamp();
  }

  /** × on a header chip: that filter back to what the Board opens on. */
  function removeFilter(chip: FilterChip) {
    if (chip.id === "recent") toggleRecent();
    else if (chip.id === "unfiled") toggleUnfiled();
    else filter[chip.id] = DEFAULT_FILTER[chip.id] as never;
    host?.focus();
  }

  /** What each of the Board's keys does (`BOARD_KEYS`, `CARD_KEYS` in `board.ts`). */
  const handlers: KeyHandlers<BoardAction> = {
    column: (e) => {
      // l expands a plan card's tickets, h folds them; otherwise a column.
      const card = selected;
      if (e.key === "l" && card && hasTickets(card) && !isExpanded(card)) return expand(card, true);
      if (e.key === "h" && isExpanded(card)) return expand(card!, false);
      toColumn(col + (e.key === "l" ? 1 : -1));
    },
    card: (e) => {
      const down = e.key === "j";
      const tickets = rowsOf(selected);
      if (down && tickets.length && (sub === null || sub < tickets.length - 1)) {
        sub = sub === null ? 0 : sub + 1;
        return;
      }
      if (!down && sub !== null) {
        sub = sub === 0 ? null : sub - 1;
        return;
      }
      const next = Math.max(0, Math.min(cardsIn(col).length - 1, row + (down ? 1 : -1)));
      if (next === row) return;
      row = next;
      // Up onto an expanded plan lands on its last ticket.
      const above = cardsIn(col)[row];
      sub = !down && isExpanded(above) ? rowsOf(above).length - 1 : null;
    },
    view: cycleView,
    add: () => {
      adding = "";
      void tick().then(() => addInput?.focus());
    },
    filter: () => {
      headerView?.focus();
    },
    done: cycleDone,
    recent: toggleRecent,
    open: () => {
      if (col === doneColumn && !doneOpen) doneOpen = true;
      else if (selected) void openCard(selected);
    },
    run: () => {
      if (selected?.page?.run) runCard(selected);
      else if (selected?.page?.blocked_run) reviewFirst(selected);
      else if (selected) ctx.report(heldReason(selected.page?.guard) ?? "This card has no next step to run");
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
      else if (selected) ctx.report("f moves a plan with no project (an Inbox Page) to a project");
    },
    unfiled: toggleUnfiled,
    pipeline: () => showPlan("pipeline"),
    stack: () => showPlan("stack"),
    density: toggleDensity,
    close: () => {
      if (!grill && !approving) return false;
      closeSplit();
    },
  };

  /** Handles a key while the Board (or its split or menu) has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    // A grill round, a spec to approve or a plan's pipeline or stack fills the view: its keys only.
    if (planView) return planViews?.key(e) ?? false;
    if (grill) return split?.key(e) ?? false;
    if (approving) return approveView?.key(e) ?? false;
    if (e.ctrlKey || e.metaKey || e.altKey) return false;
    if (menu) return menuView?.key(e) ?? true;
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
    if (selectedRow && dispatchKey(PLAN_ROW_KEYS, rowHandlers, e)) return true;
    if (selectedRow && dispatchKey(rowWaits, foldFirst, e)) return true;
    return dispatchKey([...BOARD_KEYS, ...CARD_KEYS], handlers, e);
  }

  /** A card key that would act on the plan while one of its rows is selected says to fold first. */
  const rowWaits = CARD_KEYS.filter((b) => PLAN_ONLY_KEYS.includes(b.action));
  const foldFirst = Object.fromEntries(
    PLAN_ONLY_KEYS.map((a) => [a, (e: KeyboardEvent) => void ctx.report(`${e.key} is for the plan card: fold first (h)`)]),
  ) as KeyHandlers<BoardAction>;

  /**
   * SPC a a, ⌘↵ and SPC a s in BOARD (`ModeViewExports.runSelected`): R on
   * what is selected, a row's ticket or the card, with `agent` (else the
   * default); false when nothing is selected.
   */
  export function runSelected(agent: AgentKind | null = null): boolean {
    if (selectedRow) {
      if (!buildable(selectedRow))
        ctx.report(heldReason(rowGuard(selectedRow)) ?? "This row can't be built from here: R builds a Doing or Next ticket");
      else runPath(selected!.space, selectedRow.ticket.path, agent);
      return true;
    }
    if (!selected) return false;
    if (selected.page?.run) runCard(selected, agent);
    else void handlers.run(new KeyboardEvent("keydown", { key: "R" }));
    return true;
  }

  /**
   * The palette's Run in BOARD (`ModeViewExports.selectedRun`): the selected
   * row's or card's step, naming the card when the step doesn't ("Write
   * spec · CSV import"); null when nothing would run.
   */
  export function selectedRun(): string | null {
    if (selectedRow) return buildable(selectedRow) ? `Build ${selectedRow.ticket.id}` : null;
    const run = selected?.page?.run;
    if (!run) return null;
    return /TICK-\d+/.test(run) ? run : `${run} · ${selected!.title}`;
  }

  /** The selected card's hints: its action first; a grill round only answers; P and G are for todos. */
  const cardHints = (card: Card): [string, string][] =>
    selectedRow
      ? rowHints(selectedRow)
      : card.round
      ? [["<cr>", card.page?.action?.label.toLowerCase() ?? "answer"]]
      : [
          ...(card.page?.action
            ? [["<cr>", card.page.action.label.toLowerCase()] as [string, string]]
            : hasTickets(card)
              ? [["<cr>/l", isExpanded(card) ? "fold tickets" : "show tickets"] as [string, string]]
              : []),
          ...keyHints(
          CARD_KEYS.filter(
            (b) =>
              (card.personal || (b.action !== "plan" && b.action !== "grill")) &&
              (b.action !== "file" || isUnfiled(card)) &&
              (b.action !== "run" || !!card.page?.run) &&
              ((b.action !== "pipeline" && b.action !== "stack") || !!planOf(card)) &&
              (b.action !== "open" || (!card.page?.action && !hasTickets(card))),
          ),
        ),
        ];

  /** What the hint line shows: the key typed waiting for its second, the selected card's keys, or an empty column. */
  const hints = $derived.by((): [string, string][] => {
    if (pending === "p") return [["1/2/3", "priority"]];
    if (pending === "m") return [["h/l", "move"]];
    if (col === doneColumn && !doneOpen) return [["<cr>/l", "show Done"]];
    if (selected) {
      // The footer holds 6 keys and ? more: the card's 3 (filing first on an Unfiled card), then the Board's 3.
      const all = cardHints(selected);
      return [...all.filter(([k]) => k === "f"), ...all.filter(([k]) => k !== "f")].slice(0, 3);
    }
    return [["h/l", unfiledOnly ? "nothing here is outside a project: another column, or u shows all" : "empty column: another column"]];
  });

  // Keeps the selected card (or an empty column's placeholder) in view as j/k/h/l move.
  $effect(() => {
    void col;
    void row;
    void sub;
    void board;
    void tick().then(() =>
      host
        ?.querySelector("[data-column] [data-row][aria-current=true], [data-column] [aria-current=true]")
        ?.scrollIntoView?.({ block: "nearest", inline: "nearest" }),
    );
  });

  /** A column's name: Done says its window. */
  const columnName = (column: (typeof columns)[number]) =>
    column.id === "done" && filter.done !== "all" ? `Done ${DONE_WINDOWS.find((w) => w.id === filter.done)?.label.toLowerCase()}` : column.label;

  /** The Board's own keys in the footer: the moves, then `?` for the rest. */
  const boardHints = footerHints(keyHints(BOARD_KEYS), 4);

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

<div class="relative flex min-h-0 flex-1 flex-col focus:outline-none" tabindex="-1" bind:this={host}>
  {#if planView && ctx.space}
    {#key planView.plan}
      <PlanViews
        bind:this={planViews}
        bind:view={planView.view}
        space={ctx.space}
        plan={planView.plan}
        openPage={(path) => {
          planView = null;
          void ctx.openPage(path, 1);
        }}
        onclose={() => {
          planView = null;
          host?.focus();
        }}
        report={ctx.report}
      />
    {/key}
  {:else if grill && ctx.space}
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
        agents={ctx.agents}
      />
    {/key}
  {:else if approving && ctx.space}
    {#key approving.path}
      <SpecApprove
        bind:this={approveView}
        space={ctx.space}
        pages={ctx.pages}
        card={approving}
        onclose={closeSplit}
        onedit={() => {
          const path = approving!.path;
          approving = null;
          void ctx.openPage(path, 1);
        }}
        report={ctx.report}
        coreEdit={ctx.coreEdit}
      />
    {/key}
  {:else}
  <BoardHeader
    bind:this={headerView}
    bind:filter
    bind:open={moreFilters}
    {total}
    done={board?.done.length ?? 0}
    facets={board?.facets ?? null}
    {density}
    chips={filterChips(filter, showRecent, unfiledOnly)}
    {showRecent}
    {unfiledOnly}
    {unfiledCount}
    onremove={removeFilter}
    ontogglerecent={toggleRecent}
    ontoggleunfiled={toggleUnfiled}
    onleave={() => host?.focus()}
  />
  {#if notice}
    <!-- A toast: it floats, so the columns don't move. -->
    <p role="status" class="toast absolute right-4 bottom-10 z-20 max-w-[min(560px,80%)]">
      <span class="h-2 w-2 shrink-0 rounded-full bg-chrome-accent" aria-hidden="true"></span>{notice}
    </p>
  {/if}
  {#if adding !== null}
    <label class="flex items-center gap-2 border-b border-chrome-border px-4 py-1 text-sm">
      <span class="text-chrome-muted">{personalView ? "New todo (todo.md)" : "New card (Inbox)"}</span>
      <input
        class="field min-w-0 flex-1"
        aria-label={personalView ? "New todo" : "New card"}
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
      <BoardColumn
        {column}
        name={columnName(column)}
        cards={cardsIn(ci)}
        collapsed={isCollapsed(column.id)}
        doneLabel={doneCount(cardsIn(ci).length, filter.done)}
        focused={ci === col}
        {row}
        {sub}
        expanded={isExpanded}
        rows={rowsOf}
        modified={board?.modified ?? {}}
        {repoStatus}
        agents={ctx.agents}
        report={ctx.report}
        onselect={(ri) => {
          col = ci;
          row = ri;
          sub = null;
        }}
        onopendone={() => {
          col = ci;
          row = 0;
          doneOpen = true;
        }}
        onopen={(card) => void openCard(card)}
        onmenu={(card, at) => openMenu(card, at)}
        ondragstart={(card) => (dragged = { card, from: column.id })}
        ondrop={() => drop(column.id)}
        onrun={runCard}
        onreviewfirst={reviewFirst}
        onplan={makePlan}
        onopenticket={(path) => void ctx.openPage(path, 1)}
        onselectrow={(ri, at) => {
          col = ci;
          row = ri;
          sub = at;
        }}
        ongoto={goToTicket}
        ontoggledone={(card) => toggleDone(card)}
        compact={density === "compact"}
      />
    {/each}
  </div>

  <!-- The hint footer is always there, one line high: the keys change, nothing moves. -->
  <div class="hint-footer gap-6 px-4">
    <p role="note" aria-label="Card keys" class="flex min-w-0 items-center gap-4 overflow-hidden">
      <KeyHints {hints} />
    </p>
    <p class="ml-auto flex shrink-0 items-center gap-4" aria-label="Board keys">
      <KeyHints hints={boardHints} />
    </p>
  </div>

  {#if menu}
    <ContextMenu
      bind:this={menuView}
      label="Card menu: {menu.card.title}"
      items={cardMenu(menu.card)}
      x={menu.x}
      y={menu.y}
      onclose={closeMenu}
    />
  {/if}
  {/if}
</div>
