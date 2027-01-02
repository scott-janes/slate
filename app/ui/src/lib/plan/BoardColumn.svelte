<script lang="ts">
  import { heldReason } from "./guard";
  // One Board column (`Board.svelte` holds the selection and acts): its
  // head and count, then its cards (`BoardCard`), each with its Run button
  // and, expanded, a plan's tickets; Done collapsed shows only its count.
  // Cards drag between columns; a click opens one, a right-click its menu.
  // Compact, each card is one line and has no Run button (its menu's `r`).
  import { stepTip } from "../tips";
  import type { Card, RepoStatus } from "../api";
  import { type AgentStore, NOT_CONNECTED } from "../agent/agents.svelte";
  import type { ColumnId } from "./board";
  import BoardCard from "./BoardCard.svelte";
  import PlanTickets from "./PlanTickets.svelte";
  import type { PlanRow } from "./planTickets";
  import PlayIcon from "@lucide/svelte/icons/play";
  import { planOf } from "../todos";

  let {
    column,
    name,
    cards,
    collapsed,
    doneLabel,
    focused,
    row,
    sub,
    expanded,
    modified,
    repoStatus,
    agents,
    report,
    onselect,
    onopendone,
    onopen,
    onmenu,
    ondragstart,
    ondrop,
    onrun,
    onreviewfirst,
    onplan,
    onopenticket,
    rows,
    onselectrow,
    ongoto,
    ontoggledone,
    compact = false,
  }: {
    column: { id: ColumnId; label: string; token: string };
    /** The column's name (Done says its window). */
    name: string;
    cards: Card[];
    /** Done shown as its count. */
    collapsed: boolean;
    /** What Done collapsed says. */
    doneLabel: string;
    /** The selection is in this column (at `row`, and `sub` of an expanded plan's tickets). */
    focused: boolean;
    row: number;
    sub: number | null;
    expanded: (card: Card) => boolean;
    modified: Record<string, number>;
    repoStatus: Record<string, RepoStatus | null>;
    agents?: AgentStore;
    report: (error: string | null) => void;
    onselect: (row: number) => void;
    onopendone: () => void;
    onopen: (card: Card) => void;
    onmenu: (card: Card, at: { x: number; y: number }) => void;
    ondragstart: (card: Card) => void;
    ondrop: () => void;
    onrun: (card: Card) => void;
    /** A held card's Review first: REVIEW on what holds it. */
    onreviewfirst: (card: Card) => void;
    /** A todo card's ▶ Plan it (what P does); left out, todo cards have none. */
    onplan?: (card: Card) => void;
    onopenticket: (path: string) => void;
    /** An expanded plan card's rows (`planTickets.ts`). */
    rows: (card: Card) => PlanRow[];
    /** Selects card `row` and its list's row `sub`. */
    onselectrow: (row: number, sub: number) => void;
    /** Selects the listed ticket a blocked row waits on. */
    ongoto: (id: string) => void;
    ontoggledone: (card: Card) => void;
    /** One line per card (the compact density). */
    compact?: boolean;
  } = $props();
</script>

  <section
    aria-label={name}
    data-column={column.id}
    data-focused={focused ? "true" : undefined}
    data-collapsed={collapsed ? "true" : undefined}
    class={["flex min-h-0 flex-col", collapsed ? "w-[136px] shrink-0" : "board-column"]}
    ondragover={(e) => e.preventDefault()}
    ondrop={(e) => {
      e.preventDefault();
      ondrop();
    }}
  >
    <h2 class="column-head">
      <span class="dot" style:--dot={`var(--chips-${column.token})`} aria-hidden="true"></span>
      <span>{column.id === "done" ? "Done" : column.label}</span>
      <span class="font-normal text-chrome-muted" title="{cards.length} {cards.length === 1 ? 'card' : 'cards'}">{cards.length}</span>
    </h2>
    {#if collapsed}
      <!-- Done as its count: <cr>, l into it or a click shows its cards. -->
      <button
        type="button"
        tabindex="-1"
        class="done-count"
        aria-current={focused ? "true" : undefined}
        data-testid="done-count"
        onclick={onopendone}>{doneLabel}</button
      >
    {:else}
    <ul role="list" aria-label={column.label} class={["min-h-8 overflow-y-auto pt-2 pb-3", compact ? "space-y-1" : "space-y-2"]}>
      {#each cards as card, ri (card.id)}
        <li aria-current={focused && ri === row && (sub === null || !expanded(card)) ? "true" : undefined}>
          <button
            type="button"
            tabindex="-1"
            draggable="true"
            data-card={card.id}
            data-expanded={expanded(card) ? "true" : undefined}
            data-density={compact ? "compact" : "comfortable"}
            class="card board-card"
            ondragstart={() => ondragstart(card)}
            onclick={() => {
              onselect(ri);
              onopen(card);
            }}
            oncontextmenu={(e) => {
              e.preventDefault();
              onselect(ri);
              onmenu(card, { x: e.clientX, y: e.clientY });
            }}
          >
            <BoardCard {card} modified={modified[card.path]} repo={repoStatus[card.path]} {agents} {report} {compact} />
          </button>
          {#if card.page?.run && agents && !compact}
            <button
              type="button"
              tabindex="-1"
              class="card-run"
              data-testid="card-run"
              data-action="card-menu.run card.run"
              aria-label="Run: {card.page.run}"
              title={agents.connected === false ? NOT_CONNECTED : stepTip(card.page.run, "R")}
              disabled={agents.connected === false}
              onclick={() => onrun(card)}
            >
              <PlayIcon size={11} strokeWidth={2} aria-hidden="true" />{card.page.run}
            </button>
          {:else if card.page?.blocked_run && agents && !compact}
            <!-- The review gate: the step waits for a review; the button opens it in REVIEW and says why. -->
            <button
              type="button"
              tabindex="-1"
              class="card-run"
              data-testid="card-run"
              data-action="card.run"
              aria-label="Review first: {card.title}"
              title={card.page.blocked_run}
              onclick={() => onreviewfirst(card)}
            >
              <PlayIcon size={11} strokeWidth={2} aria-hidden="true" />Review first
            </button>
          {:else if card.page?.guard && agents && !compact}
            <!-- The in-progress guard: held, saying why (another ticket building, or this one in progress); on the wrapper: a disabled button shows no tooltip. -->
            <span class="card-held flex" title={heldReason(card.page.guard)} data-testid="card-held">
              <button type="button" tabindex="-1" class="card-run" aria-label="Build: {heldReason(card.page.guard)}" disabled>
                <PlayIcon size={11} strokeWidth={2} aria-hidden="true" />Build
              </button>
            </span>
          {/if}
          {#if onplan && card.personal && !card.done && !card.round && !planOf(card) && !compact}
            <button
              type="button"
              tabindex="-1"
              class="card-run"
              data-action="card.plan"
              aria-label="Plan it: {card.title}"
              title="Make a plan from this todo (P)"
              onclick={() => onplan(card)}
            >
              <PlayIcon size={11} strokeWidth={2} aria-hidden="true" />Plan it
            </button>
          {/if}
          {#if expanded(card)}
            <PlanTickets
              {card}
              rows={rows(card)}
              selected={focused && ri === row ? sub : null}
              onselect={(at) => onselectrow(ri, at)}
              onopen={onopenticket}
              {ongoto}
              ontoggledone={() => ontoggledone(card)}
              presence={agents?.presence}
              activity={agents?.activity}
            />
          {/if}
        </li>
      {:else}
        <li aria-current={focused ? "true" : undefined} class="empty-state">
          {column.id === "blocked" ? "Nothing blocked" : column.id === "awaiting-you" ? "Nothing waiting on you" : "Empty"}
        </li>
      {/each}
    </ul>
    {/if}
  </section>
