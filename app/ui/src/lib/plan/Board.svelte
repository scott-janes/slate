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
  import { api, type Board, type BoardFilter, type Card, type CardEdit, type RepoStatus } from "../api";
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
    menuItems,
    type MenuItem as BoardMenuItem,
    VIEWS,
    chipsOf,
    columnsFor,
    doneCount,
    doneShare,
    hasTickets,
    isUnfiled,
    moveChange,
    nextChange,
    pageEdit,
    pageName,
    progressOf,
    UNFILED_TIP,
  } from "./board";
  import GrillSplit from "./GrillSplit.svelte";
  import PlanViews, { type PlanView } from "./PlanViews.svelte";
  import JiraBadge from "./JiraBadge.svelte";
  import { isTicket, planOf, repoBits } from "./repo";
  import BranchIcon from "@lucide/svelte/icons/git-branch";
  import PlayIcon from "@lucide/svelte/icons/play";
  import PresenceBadge from "../agent/PresenceBadge.svelte";
  import { NOT_CONNECTED } from "../agent/agents.svelte";
  import SpecApprove from "./SpecApprove.svelte";
  import KanbanIcon from "@lucide/svelte/icons/square-kanban";
  import FilterIcon from "@lucide/svelte/icons/list-filter";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import KindIcon, { KIND_LABELS, kindOf } from "../KindIcon.svelte";
  import { latest } from "../latest";
  import KeyHints from "../KeyHints.svelte";
  import ContextMenu from "../ContextMenu.svelte";
  import { type MenuItem, scopedItem } from "../actions";
  import { press } from "../press";

  let { ctx }: ModeViewProps = $props();

  let board = $state<Board | null>(null);
  let filter = $state<BoardFilter>({ project: null, agent: null, kind: null, done: "this-week", view: "agent" });
  /** Recently modified: hidden until `r` (the Board is work, not files). */
  let showRecent = $state(false);
  /** Done shows its count until `l` into it, or Enter or a click on it. */
  let doneOpen = $state(false);
  /** The plan cards expanded to list their tickets, by path. */
  let expanded = $state<string[]>([]);
  /** On an expanded plan card: the listed ticket selected, or null for the card. */
  let sub = $state<number | null>(null);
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
  const TONES = { good: "var(--chips-done)", bad: "var(--chips-blocked)", warn: "var(--chips-awaiting-you)" };
  /** The new Card's title while `a` asks for it. */
  let adding = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let split = $state<ReturnType<typeof GrillSplit>>();
  let filters = $state<HTMLElement>();
  /** The Filters popover (view, agent, kind, Unfiled) is open. */
  let moreFilters = $state(false);
  let columnsHost = $state<HTMLElement>();
  /** The columns scroll sideways (some are out of view): their edge fades. */
  let overflowing = $state(false);
  /** How many of the popover's filters are set (shown on its button). */
  const setFilters = $derived(
    [filter.view !== "agent", filter.agent, filter.kind, unfiledOnly].filter(Boolean).length,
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
  const isExpanded = (card: Card | null) => !!card && hasTickets(card) && expanded.includes(card.path);
  /** The listed ticket selected on an expanded plan card. */
  const selectedTicket = $derived(sub !== null && isExpanded(selected) ? (selected!.page!.tickets!.tickets[sub] ?? null) : null);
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
    else if (sub !== null) sub = Math.min(sub, selected!.page!.tickets!.tickets.length - 1);
  }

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

  /**
   * Enter or a click on a card: its action when it has one (a grill round
   * full screen, a spec to approve, a ticket to review in REVIEW),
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
    if (!action && hasTickets(card)) {
      expand(card, !isExpanded(card));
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
    const common = menuItems(card).filter((i) => i.id !== "run" && i.id !== "sessions");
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
    const extra = menuItems(card).filter((i) => i.id === "run" || i.id === "sessions");
    const items: MenuItem[] = [
      item(common[0]),
      onBoard("card.next", ">", { label: "Next state", keys: ">" }),
      onBoard("card.move", "m h", { label: "Move left", keys: "m h", disabled: col === 0 }),
      onBoard("card.move", "m l", { label: "Move right", keys: "m l", disabled: col >= columns.length - 1 }),
      ...common.slice(1).map((i) => item(i, i.id === "p1" || i.id === "awaiting-you" || i.id === "tick")),
    ];
    if (card.personal && !card.round)
      items.push(onBoard("card.plan", "P", { label: "Make plan", keys: "P", separator: true }), onBoard("card.grill", "G", { label: "Grill with Claude", keys: "G" }));
    if (isUnfiled(card)) items.push(onBoard("card.file", "f", { label: "File to project…", keys: "f", separator: true }));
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

  /** The card's run icon (and its menu's Run): the next step with the default agent. */
  function runCard(card: Card) {
    if (ctx.agents?.connected === false) return ctx.report(`No agent to run: ${NOT_CONNECTED}`);
    void ctx.agents?.run(card.space, card.path);
  }

  /** The plan a card belongs to (its own plan.md for a plan). */
  const planOfCard = (card: Card) => (card.kind === "plan" ? card.path : (card.page?.plan ?? card.path));

  function pick(item: BoardMenuItem, card: Card) {
    closeMenu();
    if (item.id === "run") runCard(card);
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

  function cycleDone() {
    const i = DONE_WINDOWS.findIndex((w) => w.id === filter.done);
    filter.done = DONE_WINDOWS[(i + 1) % DONE_WINDOWS.length].id;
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
      const tickets = isExpanded(selected) ? selected!.page!.tickets!.tickets : [];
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
      sub = !down && isExpanded(above) ? above.page!.tickets!.tickets.length - 1 : null;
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
      if (col === doneColumn && !doneOpen) doneOpen = true;
      else if (selectedTicket) void ctx.openPage(selectedTicket.path, 1);
      else if (selected) void openCard(selected);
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
    pipeline: () => showPlan("pipeline"),
    stack: () => showPlan("stack"),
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
    return dispatchKey([...BOARD_KEYS, ...CARD_KEYS], handlers, e);
  }

  /** The selected card's hints: its action first; a grill round only answers; P and G are for todos. */
  const cardHints = (card: Card): [string, string][] =>
    selectedTicket
      ? [["<cr>", `open ${selectedTicket.id}`], ["h", "fold"]]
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
        ?.querySelector("[data-column] [data-ticket][aria-current=true], [data-column] [aria-current=true]")
        ?.scrollIntoView?.({ block: "nearest", inline: "nearest" }),
    );
  });

  type Pill = { unfiled?: true; chip?: ReturnType<typeof chipsOf>[number]; tinted?: boolean };

  /** A column's name: Done says its window. */
  const columnName = (column: (typeof columns)[number]) =>
    column.id === "done" ? `Done ${DONE_WINDOWS.find((w) => w.id === filter.done)?.label.toLowerCase()}` : column.label;
  const kindFor = (card: Card) => (card.page ? kindOf(card.path, card.kind) : "todo");
  /** How much of a Page card's progress is done, in percent. */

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
      <span class="pill" data-testid="unfiled" title={UNFILED_TIP}
        ><span class="dot" aria-hidden="true"></span>Not in a project · <kbd class="pill-key">f</kbd> to file</span
      >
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
        onsendanswers={ctx.agents
          ? () => {
              if (ctx.space && grill) void ctx.agents?.sendAnswers(ctx.space, grill.path);
            }
          : undefined}
        sendDisabled={ctx.agents?.connected === false ? NOT_CONNECTED : null}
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
  <header class="flex h-11 shrink-0 items-center gap-x-2 border-b border-chrome-border px-4">
    <KanbanIcon size={16} strokeWidth={1.5} class="shrink-0 text-chrome-muted" aria-hidden="true" />
    <span class="pane-title">Board</span>
    <span class="truncate text-xs text-chrome-muted">{ctx.space ?? ""} · {total} {total === 1 ? "card" : "cards"}</span>
    <!-- The keys' buttons: each presses its key on the Board, as typed. -->
    <div class="segmented ml-3 shrink-0" role="group" aria-label="Board view" title="v cycles the views">
      {#each VIEWS as v (v.id)}
        <button aria-pressed={filter.view === v.id} data-action="board.view" onclick={() => (filter.view = v.id)}>{v.label}</button>
      {/each}
    </div>
    <button class="btn btn-quiet btn-sm shrink-0" aria-pressed={showRecent} title="Recent: what moved lately (r)" data-action="board.recent" onclick={(e) => press(e.currentTarget, "r")}>
      Recent
    </button>
    <button class="btn btn-secondary btn-sm shrink-0" title="Add a card (a)" data-action="board.add" onclick={(e) => press(e.currentTarget, "a")}>
      <PlusIcon size={14} strokeWidth={1.5} aria-hidden="true" />Add
    </button>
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
      <select class="field w-32" aria-label="Done" data-action="board.done" title="Which Done cards show: This week is each until 7 days after its done: date" value={filter.done} onchange={(e) => (filter.done = e.currentTarget.value as BoardFilter["done"])}>
        {#each DONE_WINDOWS as w (w.id)}<option value={w.id}>{w.label}</option>{/each}
      </select>
      <button class="btn btn-secondary" aria-expanded={moreFilters} aria-controls="board-filters" title="Filters (/ goes to them; esc closes them)" data-action="board.filter board.close" onclick={() => (moreFilters = !moreFilters)}>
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
        <label class="grid grid-cols-[64px_1fr] items-center gap-2" title={UNFILED_TIP}>
          {@render row("Unfiled")}
          <span class="flex items-center gap-2 text-xs">
            <input
              type="checkbox"
              class="toggle"
              aria-label="Only Unfiled"
              data-action="board.unfiled"
              checked={unfiledOnly}
              onchange={() => {
                unfiledOnly = !unfiledOnly;
                clamp();
              }}
            />
            Only not in a project <span class="text-chrome-muted">{unfiledCount}</span>
          </span>
        </label>
        <p class="text-[11px] leading-4 text-chrome-muted">{UNFILED_TIP} <kbd>u</kbd> toggles it.</p>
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
        data-collapsed={isCollapsed(column.id) ? "true" : undefined}
        class={["flex min-h-0 flex-col", isCollapsed(column.id) ? "w-[136px] shrink-0" : "board-column"]}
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
        {#if isCollapsed(column.id)}
          <!-- Done as its count: <cr>, l into it or a click shows its cards. -->
          <button
            type="button"
            tabindex="-1"
            class="done-count"
            aria-current={ci === col ? "true" : undefined}
            data-testid="done-count"
            onclick={() => {
              col = ci;
              row = 0;
              doneOpen = true;
            }}>{doneCount(cardsIn(ci).length, filter.done)}</button
          >
        {:else}
        <ul role="list" aria-label={column.label} class="min-h-8 space-y-2 overflow-y-auto pt-2 pb-3">
          {#each cardsIn(ci) as card, ri (card.id)}
            <li aria-current={ci === col && ri === row && (sub === null || !isExpanded(card)) ? "true" : undefined}>
              <button
                type="button"
                tabindex="-1"
                draggable="true"
                data-card={card.id}
                data-expanded={isExpanded(card) ? "true" : undefined}
                class="card board-card"
                ondragstart={() => (dragged = { card, from: column.id })}
                onclick={() => {
                  col = ci;
                  row = ri;
                  sub = null;
                  void openCard(card);
                }}
                oncontextmenu={(e) => {
                  e.preventDefault();
                  col = ci;
                  row = ri;
                  sub = null;
                  openMenu(card, { x: e.clientX, y: e.clientY });
                }}
              >
                <span class="flex h-4 items-center gap-1.5 text-[11px] text-chrome-muted" data-testid="kind">
                  <KindIcon kind={kindFor(card)} />
                  {card.page ? KIND_LABELS[kindFor(card)] : card.personal ? (card.group ?? pageName(card.path)) : pageName(card.path)}
                  {#if ctx.agents}<PresenceBadge presence={ctx.agents.presence} space={card.space} path={card.path} />{/if}
                  {#if progressOf(card)}
                    <span class="ml-auto flex shrink-0 items-center gap-2 font-mono whitespace-nowrap tabular-nums" data-testid="progress" title={progressOf(card)}>
                      <span class="meter" aria-hidden="true"><i style:width="{doneShare(card)}%"></i></span>
                      {progressOf(card)}
                    </span>
                  {/if}
                </span>
                <span class="mt-1.5 block text-[13px] leading-[18px] font-semibold" data-card-title>{card.title}</span>
                <span class="mt-1 block truncate font-mono text-[11px] text-chrome-muted">
                  {[card.project, agentName(card.agent), board?.modified[card.path] !== undefined ? ago(board.modified[card.path]) : ""]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
                {#if isTicket(card) && repoStatus[card.path]}
                  <span class="card-repo" data-testid="repo-status">
                    <BranchIcon size={12} strokeWidth={1.5} class="shrink-0" aria-hidden="true" />
                    {#each repoBits(repoStatus[card.path]!) as b (b.key)}
                      <span class={b.key === "commit" ? "w-full truncate" : undefined} style:color={b.tone ? TONES[b.tone] : undefined}>{b.text}</span>
                    {/each}
                  </span>
                {/if}
                {#if card.page?.action}
                  <span class="card-action" data-testid="action"><kbd aria-hidden="true">↵</kbd>{card.page.action.label}</span>
                {/if}
                {#if pillOf(card)}
                  {@render pillTag(pillOf(card)!)}
                {/if}
                {#if card.page?.jira}
                  <span class="mt-2 flex"><JiraBadge jira={card.page.jira} report={ctx.report} /></span>
                {/if}
              </button>
              {#if card.page?.run && ctx.agents}
                <button
                  type="button"
                  tabindex="-1"
                  class="card-run"
                  data-testid="card-run"
                  aria-label="Run: {card.page.run}"
                  title={ctx.agents.connected === false ? NOT_CONNECTED : `Run: ${card.page.run} (the card's menu: r)`}
                  disabled={ctx.agents.connected === false}
                  onclick={() => runCard(card)}
                >
                  <PlayIcon size={12} strokeWidth={1.75} aria-hidden="true" />
                </button>
              {/if}
              {#if isExpanded(card)}
                <ul role="list" aria-label="Tickets of {card.title}" class="plan-tickets">
                  {#each card.page!.tickets!.tickets as t, ti (t.path)}
                    <li>
                      <button
                        type="button"
                        tabindex="-1"
                        class="plan-ticket"
                        data-ticket={t.path}
                        aria-current={ci === col && ri === row && sub === ti ? "true" : undefined}
                        onclick={() => void ctx.openPage(t.path, 1)}
                      >
                        <span class="dot" style:--dot={`var(--chips-${t.column === "todo" ? "fg" : t.column})`} aria-hidden="true"></span>
                        <span class="font-mono text-[11px] text-chrome-muted">{t.id}</span>
                        <span class="min-w-0 flex-1 truncate">{t.title.replace(new RegExp(`^${t.id}[:\\s—-]*`), "")}</span>
                        <span class="text-[11px] text-chrome-muted" data-testid="ticket-state">{t.state ?? t.column}</span>
                      </button>
                    </li>
                  {/each}
                </ul>
              {/if}
            </li>
          {:else}
            <li aria-current={ci === col ? "true" : undefined} class="empty-state">
              {column.id === "blocked" ? "Nothing blocked" : column.id === "awaiting-you" ? "Nothing waiting on you" : "Empty"}
            </li>
          {/each}
        </ul>
        {/if}
      </section>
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
