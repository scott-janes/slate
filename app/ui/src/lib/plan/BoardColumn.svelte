<script lang="ts">
  // One Board column (`Board.svelte` holds the selection and acts): its
  // head and count, then its cards (`BoardCard`), each with its Run button
  // and, expanded, a plan's tickets; Done collapsed shows only its count.
  // Cards drag between columns; a click opens one, a right-click its menu.
  // Compact, each card is one line and has no Run button (its menu's `r`).
  import type { Card, RepoStatus } from "../api";
  import { type AgentStore, NOT_CONNECTED } from "../agent/agents.svelte";
  import type { ColumnId } from "./board";
  import BoardCard from "./BoardCard.svelte";
  import PlayIcon from "@lucide/svelte/icons/play";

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
    onopenticket,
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
    onopenticket: (path: string) => void;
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
      <span class="font-normal text-chrome-muted">{cards.length}</span>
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
              data-action="card-menu.run"
              aria-label="Run: {card.page.run}"
              title={agents.connected === false ? NOT_CONNECTED : `Run: ${card.page.run} (the card's menu: r)`}
              disabled={agents.connected === false}
              onclick={() => onrun(card)}
            >
              <PlayIcon size={11} strokeWidth={2} aria-hidden="true" />{card.page.run}
            </button>
          {/if}
          {#if expanded(card)}
            <ul role="list" aria-label="Tickets of {card.title}" class="plan-tickets">
              {#each card.page!.tickets!.tickets as t, ti (t.path)}
                <li>
                  <button
                    type="button"
                    tabindex="-1"
                    class="plan-ticket"
                    data-ticket={t.path}
                    aria-current={focused && ri === row && sub === ti ? "true" : undefined}
                    onclick={() => onopenticket(t.path)}
                  >
                    <span class="dot" style:--dot={`var(--chips-${t.column === "todo" ? "fg" : t.column === "doing" ? "in-progress" : t.column})`} aria-hidden="true"></span>
                    <span class="font-mono text-[11px] text-chrome-muted">{t.id}</span>
                    <span class="min-w-0 flex-1 truncate">{t.title.replace(new RegExp(`^${t.id}[:\\s—-]*`), "")}</span>
                    <span class="text-[11px] text-chrome-muted" data-testid="ticket-state">{t.stage ?? t.column}</span>
                  </button>
                </li>
              {/each}
            </ul>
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
