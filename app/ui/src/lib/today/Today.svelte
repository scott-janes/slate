<script lang="ts">
  import { chipTip, stepTip } from "../tips";
  import { TODAY_KEYS, type TodayViewAction as Action } from "./keys";
  // TODAY, the start screen (as ModeToday): one header line with today's
  // date from the app's clock and the counts, then two columns: this
  // Space's todos for today (`todo.md` and `status: todo` Cards: open ones
  // in file order, then those done today, each open one with ▶ Plan it) on
  // the left; on the right two titled sections across every Space, grouped
  // by Space: Awaiting you (Page cards awaiting you, from the core's
  // page_cards, with their type and action, then agent Cards waiting on
  // someone) and Doing / Blocked; titles take two lines; the Harpoon pins
  // 1-4 (SPC h 1–4) under them once something is pinned; then this Space's
  // recent Pages. One navigation scheme: j/k
  // move through the items (todos first) and <cr> opens the one under the
  // cursor, as a click does; a right-click opens the row's menu (its keys,
  // as `ContextMenu` items). An Awaiting you card does its
  // action, as on the Board: a grill round full screen, a spec to approve,
  // a ticket in REVIEW). On a todo: x toggles it (with
  // its Done date), T pushes it to tomorrow, P (or ▶ Plan it) makes a plan
  // from it and says so in a toast with Open plan (WRITE, typing under
  // `## Problem`), G
  // "Grill with Claude" (makes the plan if needed, copies `/sw:grill
  // "<plan path>"`); a (or t) adds a todo; n makes a new Page. The keys are
  // `TODAY_KEYS`, which the hint footer shows too. A Card in this Space opens at
  // its line in WRITE (<C-o> comes back); one in another Space brings that
  // Space's window forward. Live: it reads again whenever any Space
  // changes. The todos come from the window's todo store (`ctx.todos`).
  import KeyHints from "../KeyHints.svelte";
  import { press } from "../press";
  import { onMount, tick } from "svelte";
  import { api, type Card, type RecentPage, type SpaceToday } from "../api";
  import { type KeyBinding, type KeyHandlers, dispatchKey, footerHints, keyHints } from "../keymap";
  import { latest } from "../latest";
  import type { ModeViewProps } from "../modes";
  import { message } from "../pageSession.svelte";
  import { chipsOf, progressOf } from "../plan/board";
  import { ANYWAY_LABEL, anywayLabel, heldReason, offersAnyway } from "../plan/guard";
  import { when } from "../time";
  import { planMade, planOf } from "../todos";
  import KindIcon, { kindOf } from "../KindIcon.svelte";
  import { NOT_CONNECTED, agentLabel } from "../agent/agents.svelte";
  import GrillSplit from "../plan/GrillSplit.svelte";
  import SpecApprove from "../plan/SpecApprove.svelte";
  import PlayIcon from "@lucide/svelte/icons/play";
  import ContextMenu from "../ContextMenu.svelte";
  import { type MenuItem, scopedItem } from "../actions";

  let { ctx }: ModeViewProps = $props();

  /** How many recent Pages show. */
  const RECENT = 6;
  const hintsFor = (...actions: Action[]) => keyHints(TODAY_KEYS.filter((b) => actions.includes(b.action)));
  const START_HINTS = hintsFor("new-page", "add", "move", "open");
  const TODO_HINTS = hintsFor("toggle", "tomorrow", "plan", "grill");

  let groups = $state<SpaceToday[]>([]);
  /** The new todo's title while `a` asks for it. */
  let adding = $state<string | null>(null);
  let addInput = $state<HTMLInputElement>();
  let recent = $state<RecentPage[]>([]);
  let cursor = $state(0);
  let creating = $state<string | null>(null);
  let createInput = $state<HTMLInputElement>();
  let notice = $state<string | null>(null);
  /** Today from the app's clock (`SLATE_TODAY` fixes it), `YYYY-MM-DD`. */
  let date = $state<string | null>(null);
  /** An Awaiting you grill round answered full screen, or a spec to approve (as on the Board); <esc> comes back. */
  let grill = $state<Card | null>(null);
  let grillView = $state<ReturnType<typeof GrillSplit>>();
  let approving = $state<Card | null>(null);
  let approveView = $state<ReturnType<typeof SpecApprove>>();

  function closeSplit(why?: string) {
    grill = null;
    approving = null;
    if (why) notice = why;
    void loadToday();
  }

  type Item = { kind: "todo"; card: Card } | { kind: "card"; card: Card } | { kind: "page"; path: string; modified: number };

  /** The row whose menu is open (a right-click), and where. */
  let menu = $state<{ at: number; row: HTMLElement; x: number; y: number } | null>(null);
  let menuView = $state<ReturnType<typeof ContextMenu>>();

  const SECTIONS = [
    { field: "awaiting", label: "Awaiting you" },
    { field: "in_progress", label: "Doing" },
    { field: "blocked", label: "Blocked" },
  ] as const;

  /** A Space's cards in one section: its Page cards (the Board's) first, then its line Cards. */
  const section = (g: SpaceToday, field: (typeof SECTIONS)[number]["field"]): Card[] =>
    field === "awaiting"
      ? [...g.pages, ...g.awaiting]
      : field === "in_progress"
        ? [...g.pages_in_progress, ...g.in_progress]
        : [...g.pages_blocked, ...g.blocked];

  /** This Space's todos. */
  const mine = $derived(ctx.todos.of(ctx.space));
  const todos = $derived(mine ? [...mine.today, ...mine.done_today] : []);

  /** TODAY's two Card sections, each listing its parts by Space: Awaiting you, then Doing / Blocked. */
  const sectionsOf = (...fields: (typeof SECTIONS)[number]["field"][]) => SECTIONS.filter((s) => fields.includes(s.field));
  const PANELS = [
    { label: "Awaiting you", dot: "awaiting-you", empty: "Nothing waiting.", parts: sectionsOf("awaiting") },
    { label: "Doing / Blocked", dot: "in-progress", empty: "Nothing in progress.", parts: sectionsOf("in_progress", "blocked") },
  ];
  /** How many Cards a section holds across every Space. */
  const countOf = (parts: (typeof SECTIONS)[number][]) => groups.reduce((n, g) => n + parts.reduce((m, s) => m + section(g, s.field).length, 0), 0);

  /** Every item in cursor order, as they show: todos, each section's Cards by Space, then recent Pages. */
  const items = $derived.by(() => {
    const all: Item[] = todos.map((card) => ({ kind: "todo", card }));
    for (const p of PANELS)
      for (const g of groups) for (const s of p.parts) for (const card of section(g, s.field)) all.push({ kind: "card", card });
    for (const p of recent) all.push({ kind: "page", path: p.path, modified: p.modified });
    return all;
  });
  const indexOfCard = (card: Card) =>
    items.findIndex((i) => i.kind !== "page" && i.card.id === card.id && i.card.space === card.space);
  const indexOfPage = (path: string) => items.findIndex((i) => i.kind === "page" && i.path === path);
  /** This Space's Board Awaiting you count: the header's, as the status bar has it. */
  const boardAwaiting = $derived(groups.find((g) => g.space === ctx.space)?.pages.length ?? 0);
  const waiting = $derived(groups.reduce((n, g) => n + g.pages.length + g.awaiting.length, 0));

  const todayReads = latest();
  const recentReads = latest();

  async function loadToday() {
    const newest = todayReads.start();
    try {
      const next = await api.today();
      if (newest()) groups = next;
    } catch (e) {
      ctx.report(message(e));
    }
    clamp();
  }

  const clamp = () => (cursor = Math.min(cursor, Math.max(0, items.length - 1)));

  /** The todo under the cursor, if the cursor is on one. */
  const todoAtCursor = () => {
    const item = items[cursor];
    return item?.kind === "todo" ? item.card : null;
  };

  /** Runs a todo command (the todo store's); what it says shows. Undefined: refused (the open Page's conflict says why). */
  async function onTodo(run: () => Promise<string | null | undefined>) {
    try {
      const said = await run();
      if (said !== undefined) notice = said;
      ctx.report(null);
    } catch (e) {
      ctx.report(message(e));
    }
    clamp();
  }

  const toggle = (card: Card) => onTodo(async () => ((await ctx.todos.toggle(card)) ? null : undefined));
  const pushToTomorrow = (card: Card) =>
    onTodo(async () => ((await ctx.todos.push(card)) ? `${card.title}: tomorrow` : undefined));
  /** P (and a todo's ▶ Plan it): the plan, said in a toast with Open plan; Awaiting you shows it at once. */
  const makePlan = (card: Card) =>
    onTodo(async () => {
      const plan = await ctx.todos.makePlan(card);
      if (!plan) return undefined;
      planMade(ctx, plan);
      void loadToday();
      return null;
    });
  const grillWithClaude = (card: Card) =>
    onTodo(async () => {
      const command = await ctx.todos.grill(card);
      return command ? `Copied: ${command}` : undefined;
    });

  async function addTodo() {
    const title = adding?.trim() ?? "";
    adding = null;
    const space = ctx.space;
    if (!title || !space) return;
    await onTodo(async () => ((await ctx.todos.add(space, title)) ? null : undefined));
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
    api.todayDate().then(
      (d) => (date = d),
      (e) => ctx.report(message(e)),
    );
    const stopTodos = ctx.todos.use();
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
      stopTodos();
      // The view is going away: nothing to do if stopping fails.
      for (const stop of stops) stop.then((s) => s()).catch(() => {});
    };
  });

  async function act(item: Item) {
    if (item.kind === "page") {
      await ctx.openPage(item.path);
    } else if (item.card.space === ctx.space) {
      // An Awaiting you card does its action, as <cr> on the Board does.
      const action = item.card.page?.action?.kind;
      if (item.card.round && item.card.page) grill = item.card;
      else if (action === "approve") approving = item.card;
      else if (action === "review") ctx.reviewPage(item.card.path);
      else if (action === "code-review") ctx.reviewCode(item.card.path);
      else await ctx.openPage(item.card.path, item.card.page ? 1 : item.card.line);
    } else {
      try {
        await api.openSpace(item.card.space);
        notice = `${item.card.title} is in ${item.card.space}: its window is in front`;
      } catch (e) {
        ctx.report(message(e));
      }
    }
  }

  /** Puts the cursor on item `i` and opens it (a click or its key). */
  function choose(i: number) {
    if (!items[i]) return;
    cursor = i;
    void act(items[i]);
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

  /** A todo command on the todo under the cursor; nothing on a Card or a Page. */
  const onCursorTodo = (run: (card: Card) => void) => () => {
    const card = todoAtCursor();
    if (card) run(card);
  };

  const handlers: KeyHandlers<Action> = {
    move: (e) => {
      cursor = Math.max(0, Math.min(items.length - 1, cursor + (e.key === "j" ? 1 : -1)));
    },
    open: () => choose(cursor),
    "new-page": () => {
      creating = "";
      void tick().then(() => createInput?.focus());
    },
    add: () => {
      adding = "";
      void tick().then(() => addInput?.focus());
    },
    toggle: onCursorTodo((card) => void toggle(card)),
    tomorrow: onCursorTodo((card) => {
      if (!card.done) void pushToTomorrow(card);
    }),
    plan: onCursorTodo((card) => void makePlan(card)),
    grill: onCursorTodo((card) => void grillWithClaude(card)),
    run: () => runAt(cursor),
  };

  /** A run label without its ticket's id ("Build TICK-009" → "Build"): the row's title has it. */
  const stepOnly = (run: string | null | undefined) => (run ?? "").replace(/ [A-Z][A-Z0-9]*-\d+$/, "");

  /** Whether a row's Card shows the next-step button: a Doing Page card of this Space whose next step is an agent's. */
  const runnable = (card: Card) => card.space === ctx.space && !!card.page?.run && card.page.column === "doing";

  /** A guarded Doing row's word: what its agent is doing, else that it waits. */
  const heldWord = (card: Card) => {
    const guard = card.page?.guard;
    if (guard?.kind !== "in-progress") return "held";
    return guard.activity ?? "in progress";
  };

  /** Build anyway on a Doing row in progress with no agent heard (as the Board's menu offers it). */
  function anywayAt(i: number) {
    const item = items[i];
    if (item?.kind !== "card") return;
    cursor = i;
    if (ctx.agents?.connected === false) return ctx.report(`No agent to run: ${NOT_CONNECTED}`);
    void ctx.agents?.run(item.card.space, item.card.path, null, null, true);
  }

  /** R, or a row's button: runs the next step of the Card at `i` (as the Board's button does). */
  function runAt(i: number) {
    const item = items[i];
    if (item?.kind === "card" && item.card.page?.guard) return void ctx.report(heldReason(item.card.page.guard) ?? "");
    if (item?.kind !== "card" || !runnable(item.card)) return void ctx.report("R runs a Doing card's next step: move to one first");
    cursor = i;
    if (ctx.agents?.connected === false) return ctx.report(`No agent to run: ${NOT_CONNECTED}`);
    void ctx.agents?.run(item.card.space, item.card.path);
  }

  /** Handles a key while TODAY has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    // A grill round or a spec to approve fills the view: its keys only.
    if (grill) return grillView?.key(e) ?? false;
    if (approving) return approveView?.key(e) ?? false;
    if (menu) return menuView?.key(e) ?? true;
    return dispatchKey(TODAY_KEYS, handlers, e);
  }

  /** A right-click on item `at`'s row: the cursor goes there and its menu opens at the pointer. */
  function rowMenu(e: MouseEvent, at: number) {
    e.preventDefault();
    cursor = at;
    menu = { at, row: e.currentTarget as HTMLElement, x: e.clientX, y: e.clientY };
  }

  /** A row's menu: Open, then on a todo its keys (Tomorrow only while it is open). Each presses its key from the row. */
  function menuOf(at: number, row: HTMLElement): MenuItem[] {
    const item = items[at];
    const from = () => row;
    const out = [scopedItem("today.open", from)];
    if (item?.kind === "todo") {
      out.push(scopedItem("today.toggle", from));
      if (!item.card.done) out.push(scopedItem("today.tomorrow", from));
      out.push(scopedItem("today.plan", from), scopedItem("today.grill", from));
    }
    return out;
  }

  /** What a row's menu says it is for. */
  const menuLabel = (item: Item | undefined) => (item ? (item.kind === "page" ? split(item.path).name : item.card.title) : "");

  /** `YYYY-MM-DD` as "Thursday 24 December" (read at noon, so no time zone moves the day). */
  const longDate = (d: string) =>
    new Date(`${d}T12:00:00`).toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long" });
  const panel = "panel p-4";
  const row = "row today-row";
  /** `a/b/c.md` as its name, then its folder (muted). */
  const split = (path: string) => ({ name: path.slice(path.lastIndexOf("/") + 1), dir: path.slice(0, path.lastIndexOf("/") + 1) });
</script>

{#snippet cardRow(card: Card, todo: boolean, at = indexOfCard(card))}
  <button
    class={row}
    aria-current={at === cursor ? "true" : undefined}
    data-card={card.id}
    onclick={() => choose(at)}
    oncontextmenu={(e) => rowMenu(e, at)}
  >
    {#if todo}
      <span data-box class={["font-mono text-xs", card.done ? "text-[var(--chips-done)]" : "text-chrome-muted"]}>{card.done ? "[x]" : "[ ]"}</span>
    {/if}
    <span data-title class={["line-clamp-2", card.done && "text-chrome-muted line-through"]}>{card.title}</span>
    <!-- P1 only, as a compact Board card: lower priorities would crowd the row. -->
    {#each chipsOf(card).filter((c) => c.key !== "status" && (c.key !== "priority" || c.label === "P1")) as c (c.key)}
      <span class="chip chip-{c.shape}" data-key={c.key} title={chipTip(c.key, c.label)} style="--chip-color: {c.color}">{c.label}</span>
    {/each}
    {#if card.page?.action}
      <!-- The Board's action label: what <cr> on it is for. -->
      <span class="row-meta" data-testid="action" title="<cr>: {card.page.action.label}">{card.page.action.label}</span>
    {:else if progressOf(card)}
      <span class="row-meta font-mono tabular-nums" data-testid="progress" title="Tasks done of all">{progressOf(card)}</span>
    {/if}
  </button>
{/snippet}

{#snippet pageRow(page: RecentPage, at: number)}
  <li>
    <button
      class={row}
      aria-current={at === cursor ? "true" : undefined}
      data-path={page.path}
      title={page.path}
      onclick={() => choose(at)}
      oncontextmenu={(e) => rowMenu(e, at)}
    >
      <KindIcon kind={kindOf(page.path)} />
      <span class="flex min-w-0 items-baseline gap-2"
        ><span class="order-2 truncate text-xs text-chrome-muted">{split(page.path).dir}</span
        ><span class="order-1 shrink-0">{split(page.path).name}</span></span
      >
      <span class="row-meta font-mono">{when(page.modified)}</span>
    </button>
  </li>
{/snippet}

{#if grill && ctx.space}
  {#key grill.path}
    <GrillSplit
      bind:this={grillView}
      space={ctx.space}
      pages={ctx.pages}
      card={grill}
      onclose={closeSplit}
      onanswered={() => void loadToday()}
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
<div class="flex min-h-0 flex-1 flex-col">
<div class="min-h-0 flex-1 overflow-y-auto">
  <div class="mx-auto max-w-[960px] space-y-4 px-6 pt-4 pb-6">
    <!-- One line: the date and the counts, then the start buttons. -->
    <header class="flex flex-wrap items-center gap-x-3 gap-y-2" data-testid="today-header">
      <p class="min-w-0 truncate text-[13px]">
        <span class="font-semibold" data-testid="today-date">{date ? longDate(date) : ""}</span> ·
        <span class="text-chrome-muted">
          {ctx.space ?? ""} · {mine?.done_today.length ?? 0} of {todos.length} done · {boardAwaiting} awaiting you
        </span>
      </p>
      <span class="ml-auto flex shrink-0 gap-2" role="group" aria-label="Start">
        <button class="btn btn-secondary btn-sm" data-action="today.new-page" title="New Page (n)" onclick={(e) => press(e.currentTarget, "n")}>New Page</button>
        <button class="btn btn-secondary btn-sm" data-action="today.add" title="Add a todo (a)" onclick={(e) => press(e.currentTarget, "a")}>Add todo</button>
        <button class="btn btn-quiet btn-sm" data-action="quick-capture" title={ctx.shortcut?.("quick-capture") ? `Quick capture (${ctx.shortcut("quick-capture")})` : "Quick capture"} onclick={() => ctx.run?.("quick-capture")}>Capture</button>
      </span>
    </header>
    {#if creating !== null}
      <label class="flex max-w-sm items-center gap-2 text-sm">
        <span class="text-chrome-muted">New Page</span>
        <input class="field min-w-0 flex-1" aria-label="New Page" bind:this={createInput} bind:value={creating} onkeydown={createKey} />
      </label>
    {/if}
    {#if notice}<p role="status" class="text-sm text-chrome-muted">{notice}</p>{/if}

    <div class="grid items-start gap-4 md:grid-cols-2">
      <section aria-label="Todos" class={panel}>
        <h2 class="mb-2 flex items-center gap-2 text-[13px] font-semibold">
          Today
        </h2>
        {#if adding !== null}
          <label class="mb-1 flex items-center gap-2 text-sm">
            <span class="text-chrome-muted">New todo</span>
            <input class="field min-w-0 flex-1" aria-label="New todo" bind:this={addInput} bind:value={adding} onkeydown={addKey} />
          </label>
        {/if}
        <ul role="list" aria-label="Today's todos">
          {#each todos as card (card.id)}
            <li class="today-run flex items-center gap-1">
              {@render cardRow(card, true)}
              {#if !card.done && !planOf(card)}
                <button
                  type="button"
                  tabindex="-1"
                  class="btn btn-secondary btn-sm shrink-0"
                  data-action="today.plan"
                  aria-label="Plan it: {card.title}"
                  title="Make a plan from this todo (P)"
                  onclick={() => makePlan(card)}><PlayIcon size={11} strokeWidth={2} aria-hidden="true" />Plan it</button
                >
              {/if}
            </li>
          {:else}
            <li class="px-2 text-sm text-chrome-muted">Nothing for today: a adds a todo to todo.md.</li>
          {/each}
        </ul>
        {#if mine?.upcoming.length}
          <p class="mt-1 px-2 text-xs text-chrome-muted">{mine.upcoming.length} upcoming</p>
        {/if}
      </section>

      <div class="space-y-4">
        {#each PANELS as p (p.label)}
        <section aria-label={p.label} class={panel}>
          <h2 class="mb-2 flex items-center gap-2 text-[13px] font-semibold">
            <span class="dot" style:--dot="var(--chips-{p.dot})"></span>{p.label}
            <span class="count ml-auto" title="{countOf(p.parts)} in {p.label}">{countOf(p.parts)}</span>
          </h2>
          {#each groups as group (group.space)}
            <section aria-label={group.space} class="mt-2">
              <h3 class="section-label px-2">
                {group.space}{group.space === ctx.space ? " (this Space)" : ""}
              </h3>
              {#if p.parts.every((s) => !section(group, s.field).length)}
                <p class="px-2 text-sm text-chrome-muted">{p.empty}</p>
              {/if}
              {#each p.parts as s (s.field)}
                {#if section(group, s.field).length}
                  <ul role="list" aria-label={s.label} class="mt-1">
                    {#if p.parts.length > 1}<li class="px-2 pt-1 text-[11px] text-chrome-muted" aria-hidden="true">{s.label}</li>{/if}
                    {#each section(group, s.field) as card (card.id)}
                      {#if s.field === "in_progress" && runnable(card) && ctx.agents}
                        <li class="today-run flex items-center gap-1">
                          {@render cardRow(card, false)}
                          <button
                            class="btn btn-secondary btn-sm shrink-0"
                            data-action="today.run"
                            aria-label="Run: {card.page?.run}"
                            title={ctx.agents.connected === false ? NOT_CONNECTED : stepTip(card.page?.run ?? "", "R")}
                            disabled={ctx.agents.connected === false}
                            onclick={() => runAt(indexOfCard(card))}
                          >
                            <PlayIcon size={11} strokeWidth={2} aria-hidden="true" />{stepOnly(card.page?.run)}
                          </button>
                        </li>
                      {:else if s.field === "in_progress" && card.page?.guard}
                        <!-- The in-progress guard: no step; what the agent is doing (or why it waits), and Build anyway when no agent is heard. -->
                        <li class="today-run flex items-center gap-1">
                          {@render cardRow(card, false)}
                          <span class="row-meta shrink-0" data-testid="today-held" title={heldReason(card.page.guard)}>{heldWord(card)}</span>
                          {#if offersAnyway(card.page.guard) && ctx.agents && card.space === ctx.space}
                            <button
                              class="btn btn-quiet btn-sm shrink-0"
                              data-action="card-menu.anyway"
                              aria-label="{ANYWAY_LABEL}: {card.title}"
                              title={card.page.guard.computer ? anywayLabel(card.page.guard) : `${ANYWAY_LABEL}: no agent is heard on it`}
                              disabled={ctx.agents.connected === false}
                              onclick={() => anywayAt(indexOfCard(card))}
                            >
                              {ANYWAY_LABEL}
                            </button>
                          {/if}
                        </li>
                      {:else}
                        <li>{@render cardRow(card, false)}</li>
                      {/if}
                    {/each}
                  </ul>
                {/if}
              {/each}
            </section>
          {/each}
        </section>
        {/each}
        {#if ctx.agents?.presence.length}
          <section aria-label="Agent sessions" class={panel}>
            <h2 class="mb-2 flex items-center gap-2 text-[13px] font-semibold">
              Agents at work <span class="count ml-auto" title="{ctx.agents.presence.length} agent {ctx.agents.presence.length === 1 ? 'session' : 'sessions'} at work">{ctx.agents.presence.length}</span>
            </h2>
            <ul role="list">
              {#each ctx.agents.presence as p (p.id)}
                <li>
                  <button
                    class={row}
                    data-session={p.id}
                    disabled={p.pages[0]?.space !== ctx.space}
                    onclick={() => p.pages[0] && void ctx.openPage(p.pages[0].path)}
                  >
                    <span class="presence">{agentLabel(p.client)}</span>
                    <span class="flex min-w-0 items-baseline gap-2">
                      <span class="truncate">{p.pages[0] ? split(p.pages[0].path).name : "connected"}</span>
                      {#if p.pages[0]}<span class="truncate text-xs text-chrome-muted"
                          >{p.pages[0].space === ctx.space ? split(p.pages[0].path).dir : p.pages[0].space}</span
                        >{/if}
                    </span>
                    <span class="row-meta font-mono">{p.pages.length} {p.pages.length === 1 ? "Page" : "Pages"}</span>
                  </button>
                </li>
              {/each}
            </ul>
          </section>
        {/if}
        {#if ctx.harpoon.pins.length}
        <section aria-label="Harpoon" class={panel}>
          <h2 class="mb-2 flex items-center text-[13px] font-semibold">
            Harpoon <span class="ml-auto flex items-center gap-1.5 text-[11px] font-normal text-chrome-muted"><KeyHints hints={[["SPC h h", "menu"]]} /></span>
          </h2>
          <ol>
            {#each ctx.harpoon.pins as path, i (path)}
              <li>
                <button class={row} data-pin={i + 1} onclick={() => void ctx.openPage(path)}>
                  <span class="w-3 shrink-0 font-mono text-[11px] text-chrome-muted">{i + 1}</span>
                  <KindIcon kind={kindOf(path)} />
                  <span class="flex min-w-0 items-baseline gap-2"
                    ><span class="order-2 truncate text-xs text-chrome-muted">{split(path).dir}</span
                    ><span class="order-1 shrink-0">{split(path).name}</span></span
                  >
                  <span class="row-meta font-mono">SPC h{i + 1}</span>
                </button>
              </li>
            {/each}
          </ol>
        </section>
        {/if}
      </div>
    </div>

    <section aria-label="Recent Pages" class={panel}>
      <h2 class="mb-2 text-[13px] font-semibold">Recent Pages</h2>
      <ul role="list" class="grid gap-x-6 md:grid-cols-2">
        {#each recent as page (page.path)}
          {@render pageRow(page, indexOfPage(page.path))}
        {:else}
          <li class="px-2 text-sm text-chrome-muted">No Pages yet: n makes one.</li>
        {/each}
      </ul>
    </section>

  </div>
</div>
<!-- TODAY's one hint place: 6 keys and ? more (Help lists the rest). -->
<footer role="note" class="hint-footer gap-4 px-4" aria-label="Start keys">
  <KeyHints hints={footerHints([...START_HINTS, ...TODO_HINTS, ["SPC 2", "board"], ["SPC 1", "write"]], 7)} />
</footer>
</div>
{#if menu}
  <ContextMenu
    bind:this={menuView}
    label="Today menu: {menuLabel(items[menu.at])}"
    items={menuOf(menu.at, menu.row)}
    x={menu.x}
    y={menu.y}
    onclose={() => {
      const row = menu?.row;
      menu = null;
      if (row?.isConnected) row.focus();
    }}
  />
{/if}
{/if}
