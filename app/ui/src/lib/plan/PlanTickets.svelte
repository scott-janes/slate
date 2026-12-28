<script lang="ts">
  // An expanded plan card's tickets (`planTickets.ts` makes the rows): how
  // many are open, then each group's heading and rows (a dot, the id, the
  // the title without its id on up to two lines, its wave chip (W1, or
  // `no wave` with why as its tooltip), `next` on the first Next,
  // `waits on TICK-NNN` on a blocked one), "+N more · Pipeline i" past the
  // cap, and "N done ▸". Each row's title has one right-hand slot beside it,
  // in the line's flow: `next` at rest, a compact ▶ Build (R: its icon and
  // key, its name the tooltip and label) in its place when the row is
  // hovered or selected, so nothing covers the title. The title itself is
  // Open (<cr>): a click opens the ticket (on a blocked row too; its
  // `waits on` button goes to what it waits on, as <cr> does there). Build
  // presses R on the Board, so a click runs what the key runs. A ticket an
  // agent is on shows its badge (Claude · working / waiting, else edited
  // Nm ago) under its title. The Board
  // (`Board.svelte`) holds the selection (`sub`).
  import type { Activity, Card, Presence } from "../api";
  import PresenceBadge from "../agent/PresenceBadge.svelte";
  import { press } from "../press";
  import { GROUP_LABELS, type PlanRow, buildable, dotToken, rowGuard, ticketTitle, worktreeable } from "./planTickets";
  import WavePill from "./WavePill.svelte";
  import { waveChip } from "./waves";
  import PlayIcon from "@lucide/svelte/icons/play";

  let {
    card,
    rows,
    selected,
    onselect,
    onopen,
    ongoto,
    ontoggledone,
    presence = [],
    activity = [],
  }: {
    card: Card;
    rows: PlanRow[];
    /** The selected row, or null. */
    selected: number | null;
    onselect: (row: number) => void;
    onopen: (path: string) => void;
    /** Selects the ticket a blocked row waits on. */
    ongoto: (id: string) => void;
    ontoggledone: () => void;
    /** Who is on each ticket: its agent badge. */
    presence?: Presence[];
    activity?: Activity[];
  } = $props();

  const open = $derived(card.page?.tickets?.open ?? 0);
  const label = (row: PlanRow) => (row.kind === "ticket" ? row.ticket.id : row.kind === "more" ? `+${row.count} more` : `${row.count} done`);

  /** Selects row `i`, then presses `key` from the clicked button, as typing it would. */
  /** `buildable` without its narrowing, so the branches after it keep the ticket row's type. */
  const canBuild = (row: PlanRow): boolean => buildable(row);

  function pressOn(e: MouseEvent, i: number, key: string) {
    e.stopPropagation();
    onselect(i);
    press(e.currentTarget as HTMLElement, key);
  }
</script>

<ul role="list" aria-label="Tickets of {card.title}" class="plan-tickets">
  <li class="plan-open" data-testid="open-count">{open} open</li>
  {#each rows as row, i (row.kind === "ticket" ? row.ticket.path : row.kind)}
    {#if row.kind === "ticket" && row.first}
      <li class="plan-group" data-group={row.ticket.group}>{GROUP_LABELS[row.ticket.group]}</li>
    {/if}
    <li
      class="plan-row"
      data-row
      data-row-label={label(row)}
      data-ticket={row.kind === "ticket" ? row.ticket.path : undefined}
      aria-current={selected === i ? "true" : undefined}
    >
      {#if row.kind === "ticket"}
        <div class="plan-row-line">
        <button
          type="button"
          tabindex="-1"
          class="plan-ticket"
          data-action="plan-row.open"
          title="Open {row.ticket.id} (<cr>)"
          onclick={() => onopen(row.ticket.path)}
        >
          <span class="dot" style:--dot={`var(--chips-${dotToken(row.ticket)})`} aria-hidden="true"></span>
          <span class="font-mono text-[11px] text-chrome-muted">{row.ticket.id}</span>
          <span class="line-clamp-2 min-w-0 flex-1" data-testid="ticket-title" title={ticketTitle(row.ticket)}>{ticketTitle(row.ticket)}</span>
        </button>
        <span class="plan-row-slot" data-testid="row-slot">
          <WavePill chip={waveChip(row.ticket.wave, row.ticket.wave_issue)} />
          {#if row.next}<span class="plan-next" data-testid="next">next</span>{/if}
          <span class="plan-row-actions">
            {#if canBuild(row)}
              <button
                type="button"
                tabindex="-1"
                class="btn btn-secondary btn-sm"
                aria-label="Build {row.ticket.id}"
                title="Build {row.ticket.id} (R)"
                data-action="plan-row.build"
                onclick={(e) => pressOn(e, i, "R")}><PlayIcon size={11} strokeWidth={2} aria-hidden="true" /><kbd>R</kbd></button
              >
            {:else if worktreeable(row)}
              <!-- The checkout is busy with another ticket: this one can build beside it in its own worktree. -->
              <button
                type="button"
                tabindex="-1"
                class="btn btn-secondary btn-sm"
                aria-label="Build {row.ticket.id} in a worktree"
                title="{rowGuard(row)?.reason}: build {row.ticket.id} in its own worktree (W)"
                data-action="plan-row.worktree"
                onclick={(e) => pressOn(e, i, "W")}><PlayIcon size={11} strokeWidth={2} aria-hidden="true" /><kbd>W</kbd></button
              >
            {:else if rowGuard(row)?.reason}
              <!-- The in-progress guard: held, saying why (the tooltip is on the wrapper: a disabled button shows none). -->
              <span class="flex" title={rowGuard(row)?.reason} data-testid="row-held">
                <button type="button" tabindex="-1" class="btn btn-secondary btn-sm" aria-label="Build: {rowGuard(row)?.reason}" disabled
                  ><PlayIcon size={11} strokeWidth={2} aria-hidden="true" /><kbd>R</kbd></button
                >
              </span>
            {/if}
          </span>
        </span>
        </div>
        <PresenceBadge {presence} {activity} space={card.space} path={row.ticket.path} />
        {#if row.ticket.blocked_by.length}
          <button
            type="button"
            tabindex="-1"
            class="plan-waits"
            data-testid="waits-on"
            data-action="plan-row.open"
            title="Select {row.ticket.blocked_by[0]} (<cr>)"
            onclick={(e) => {
              e.stopPropagation();
              onselect(i);
              ongoto(row.ticket.blocked_by[0]);
            }}>waits on {row.ticket.blocked_by.join(", ")}</button
          >
        {/if}
      {:else if row.kind === "more"}
        <button type="button" tabindex="-1" class="plan-more" data-action="card.pipeline" onclick={(e) => pressOn(e, i, "i")}
          >+{row.count} more · Pipeline <kbd>i</kbd></button
        >
      {:else}
        <button
          type="button"
          tabindex="-1"
          class="plan-more"
          aria-expanded={row.open}
          data-action="plan-row.done"
          title="{row.open ? 'Fold' : 'Show'} the done tickets ({row.open ? 'h' : 'l'})"
          onclick={(e) => {
            e.stopPropagation();
            onselect(i);
            ontoggledone();
          }}>{row.count} done {row.open ? "▾" : "▸"}</button
        >
      {/if}
    </li>
  {/each}
</ul>
