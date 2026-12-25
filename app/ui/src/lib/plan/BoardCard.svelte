<script lang="ts">
  // What a Board card shows (inside its button in `Board.svelte`): its kind
  // (or a todo's list), presence and progress; its title; project, agent
  // and age; a ticket's repo status; an Awaiting you card's action; one
  // pill (Unfiled, else its priority, else a line Card's status); its Jira
  // badge.
  import type { Card, RepoStatus } from "../api";
  import type { AgentStore } from "../agent/agents.svelte";
  import PresenceBadge from "../agent/PresenceBadge.svelte";
  import KindIcon, { KIND_LABELS, kindOf } from "../KindIcon.svelte";
  import { agentName, ago } from "../time";
  import { UNFILED_TIP, chipsOf, doneShare, isUnfiled, pageName, progressOf } from "./board";
  import JiraBadge from "./JiraBadge.svelte";
  import { isTicket, repoBits } from "./repo";
  import BranchIcon from "@lucide/svelte/icons/git-branch";

  let {
    card,
    modified,
    repo,
    agents,
    report,
  }: {
    card: Card;
    /** When the card's Page last changed (seconds), for its age. */
    modified: number | undefined;
    /** A ticket's repo status, once read. */
    repo: RepoStatus | null | undefined;
    agents?: AgentStore;
    report: (error: string | null) => void;
  } = $props();

  const TONES = { good: "var(--chips-done)", bad: "var(--chips-blocked)", warn: "var(--chips-awaiting-you)" };

  type Pill = { unfiled?: true; chip?: ReturnType<typeof chipsOf>[number]; tinted?: boolean };

  const kind = $derived(card.page ? kindOf(card.path, card.kind) : "todo");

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

  const pill = $derived(pillOf(card));
  /** A plan's or spec's stage (`grilled`, `draft`, …): a quiet pill of its own, never its column. */
  const stage = $derived(card.page?.stage ?? null);
</script>

<span class="flex h-4 items-center gap-1.5 text-[11px] text-chrome-muted" data-testid="kind">
  <KindIcon {kind} />
  {card.page ? KIND_LABELS[kind] : card.personal ? (card.group ?? pageName(card.path)) : pageName(card.path)}
  {#if agents}<PresenceBadge presence={agents.presence} space={card.space} path={card.path} />{/if}
  {#if progressOf(card)}
    <span class="ml-auto flex shrink-0 items-center gap-2 font-mono whitespace-nowrap tabular-nums" data-testid="progress" title={progressOf(card)}>
      <span class="meter" aria-hidden="true"><i style:width="{doneShare(card)}%"></i></span>
      {progressOf(card)}
    </span>
  {/if}
</span>
<span class="mt-1.5 block text-[13px] leading-[18px] font-semibold" data-card-title>{card.title}</span>
<span class="mt-1 block truncate font-mono text-[11px] text-chrome-muted">
  {[card.project, agentName(card.agent), modified !== undefined ? ago(modified) : ""]
    .filter(Boolean)
    .join(" · ")}
</span>
{#if isTicket(card) && repo}
  <span class="card-repo" data-testid="repo-status">
    <BranchIcon size={12} strokeWidth={1.5} class="shrink-0" aria-hidden="true" />
    {#each repoBits(repo) as b (b.key)}
      <span class={b.key === "commit" ? "w-full truncate" : undefined} style:color={b.tone ? TONES[b.tone] : undefined}>{b.text}</span>
    {/each}
  </span>
{/if}
{#if card.page?.action}
  <span class="card-action" data-testid="action"><kbd aria-hidden="true">↵</kbd>{card.page.action.label}</span>
{/if}
{#if pill || stage}
  <span class="mt-2 flex gap-1.5">
    {#if pill?.unfiled}
      <span class="pill" data-testid="unfiled" title={UNFILED_TIP}
        ><span class="dot" aria-hidden="true"></span>Not in a project · <kbd class="pill-key">f</kbd> to file</span
      >
    {:else if pill?.chip}
      <span
        class={["pill", `chip-${pill.chip.shape}`, pill.tinted && "pill-tinted"]}
        data-key={pill.chip.key}
        style:--pill={pill.chip.color}>{pill.chip.label}</span
      >
    {/if}
    {#if stage}
      <span class="pill chip-kind" data-testid="stage" title="stage: {stage}" style:--pill="var(--chips-fg)">{stage}</span>
    {/if}
  </span>
{/if}
{#if card.page?.jira}
  <span class="mt-2 flex"><JiraBadge jira={card.page.jira} {report} /></span>
{/if}
