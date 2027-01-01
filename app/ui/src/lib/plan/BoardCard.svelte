<script lang="ts">
  // What a Board card shows (inside its button in `Board.svelte`), only
  // what its column doesn't say: its kind (or a todo's list), its priority
  // mark (P1–P3), how long a Doing or Blocked card has been there ("blocked
  // 3d: <reason>" for a Blocked one with a reason), presence
  // and progress; its title; the computer that builds it; project, agent and age; a ticket's repo
  // status; then quiet badges: No project (else a line Card's status), its
  // stage and its action; its Jira badge. Compact, it is one line: kind
  // icon, priority, time in column, title, project, and one badge (the
  // action, else the repo status's most telling bit).
  import { chipTip } from "../tips";
  import type { Card, RepoStatus } from "../api";
  import type { AgentStore } from "../agent/agents.svelte";
  import PresenceBadge from "../agent/PresenceBadge.svelte";
  import KindIcon, { KIND_LABELS, kindOf } from "../KindIcon.svelte";
  import { agentName, ago } from "../time";
  import { COLUMNS, UNFILED_TIP, chipsOf, doneShare, isUnfiled, pageName, progressOf } from "./board";
  import JiraBadge from "./JiraBadge.svelte";
  import { isTicket, repoBadge, repoBits } from "./repo";
  import BranchIcon from "@lucide/svelte/icons/git-branch";

  let {
    card,
    modified,
    repo,
    agents,
    report,
    compact = false,
  }: {
    card: Card;
    /** When the card's Page last changed (seconds), for its age. */
    modified: number | undefined;
    /** A ticket's repo status, once read. */
    repo: RepoStatus | null | undefined;
    agents?: AgentStore;
    report: (error: string | null) => void;
    /** One line: the compact density. */
    compact?: boolean;
  } = $props();

  const TONES = { good: "var(--chips-done)", bad: "var(--chips-blocked)", warn: "var(--chips-awaiting-you)" };

  type Pill = { unfiled?: true; chip?: ReturnType<typeof chipsOf>[number]; tinted?: boolean };

  /** Its priority as a small mark (P1–P3), or null without one. */
  const priority = $derived(card.priority ? `P${card.priority}` : null);

  /** How long a Doing or Blocked card has been there: amber (`slow`) from 7 days, red (`late`) from 14. */
  const age = $derived.by(() => {
    const days = card.page?.age_days;
    const at = card.page?.column;
    const column = at === "doing" || at === "blocked" ? COLUMNS.find((c) => c.id === at)?.label : undefined;
    if (days == null || !column) return null;
    const text = at === "blocked" ? `blocked ${days}d` : `${days}d`;
    return { days, column, text, tone: days >= 14 ? "late" : days >= 7 ? "slow" : undefined };
  });
  /** Why a Blocked card is blocked (`blocked_reason:`), or null. */
  const reason = $derived(card.page?.column === "blocked" ? (card.page.blocked_reason ?? null) : null);

  /** Which computer builds it (`building:`), or null. */
  const building = $derived(card.page?.building ? `Building on ${card.page.building}` : null);

  const kind = $derived(card.page ? kindOf(card.path, card.kind) : "todo");

  /** A card's one pill: No project, else a line Card's status (only blocked tinted). */
  function pillOf(card: Card): Pill | null {
    if (isUnfiled(card)) return { unfiled: true };
    const chip = chipsOf(card).find((c) => c.key === "status");
    if (!chip) return null;
    return { chip, tinted: card.status === "blocked" };
  }

  const pill = $derived(pillOf(card));
  /** A plan's or spec's stage (`grilled`, `draft`, …): a quiet pill of its own, never its column. */
  const stage = $derived(card.page?.stage ?? null);
  /** A compact ticket's one repo bit. */
  const badge = $derived(isTicket(card) && repo ? repoBadge(repo) : null);
</script>

{#if compact}
<span class="card-line">
  <KindIcon {kind} />
  {#if priority}<span class="priority-mark" data-key="priority" data-level={card.priority} title="Priority {card.priority}">{priority}</span>{/if}
  {#if age}<span class="age-mark" data-testid="age" data-tone={age.tone} title="{age.days} {age.days === 1 ? 'day' : 'days'} in {age.column}">{age.text}</span>{#if reason}<span class="blocked-reason min-w-0 truncate" data-testid="blocked-reason" title="Blocked: {reason}">: {reason}</span>{/if}{/if}
  {#if building}<span class="min-w-0 shrink-[2] truncate text-[11px] text-chrome-muted" data-testid="building" title={building}>{building}</span>{/if}
  <span class="min-w-[35%] flex-1 truncate font-medium" data-card-title>{card.title}</span>
  {#if card.project}<span class="min-w-0 shrink-[3] truncate font-mono text-[11px] text-chrome-muted" data-testid="project" title="Project: {card.project}">{card.project}</span>{/if}
  {#if agents}<PresenceBadge presence={agents.presence} activity={agents.activity} space={card.space} path={card.path} />{/if}
  {#if card.page?.action}
    <!-- Compact: the action's verb, never cut; the whole label is the tooltip. -->
    <span class="badge ml-auto shrink-0" data-testid="action" title="<cr>: {card.page.action.label}">{card.page.action.label.split(" ")[0]}</span>
  {:else if badge}
    <span class="badge ml-auto max-w-[50%] min-w-0 shrink truncate" data-testid="repo-badge" style:color={badge.tone ? TONES[badge.tone] : undefined} title={badge.text}><span class="truncate">{badge.text}</span></span>
  {:else if pill?.unfiled}
    <span class="badge ml-auto shrink-0" data-testid="unfiled" title={UNFILED_TIP}>No project</span>
  {/if}
</span>
{:else}

<span class="flex min-h-4 flex-wrap items-center gap-x-1.5 gap-y-1 text-[11px] text-chrome-muted" data-testid="kind">
  <KindIcon {kind} />
  {card.page ? KIND_LABELS[kind] : card.personal ? (card.group ?? pageName(card.path)) : pageName(card.path)}
  {#if priority}<span class="priority-mark" data-key="priority" data-level={card.priority} title="Priority {card.priority}">{priority}</span>{/if}
  {#if age}<span class="age-mark" data-testid="age" data-tone={age.tone} title="{age.days} {age.days === 1 ? 'day' : 'days'} in {age.column}">{age.text}</span>{#if reason}<span class="blocked-reason min-w-0 truncate" data-testid="blocked-reason" title="Blocked: {reason}">: {reason}</span>{/if}{/if}
  {#if agents}<PresenceBadge presence={agents.presence} activity={agents.activity} space={card.space} path={card.path} />{/if}
  {#if progressOf(card)}
    <span class="ml-auto flex shrink-0 items-center gap-2 font-mono whitespace-nowrap tabular-nums" data-testid="progress" title={progressOf(card)}>
      <span class="meter" aria-hidden="true"><i style:width="{doneShare(card)}%"></i></span>
      {progressOf(card)}
    </span>
  {/if}
</span>
<span class="mt-1.5 block text-[13px] leading-[18px] font-semibold" data-card-title>{card.title}</span>
{#if card.kind === "ticket" && card.page?.plan_title}
  <span class="mt-0.5 block truncate text-[11px] text-chrome-muted" data-testid="plan-title" title="Plan: {card.page.plan_title}">{card.page.plan_title}</span>
{/if}
{#if building}<span class="mt-0.5 block truncate text-[11px] text-chrome-muted" data-testid="building" title={building}>{building}</span>{/if}
<span class="mt-1 flex flex-wrap gap-x-1.5 font-mono text-[11px] text-chrome-muted" data-testid="meta">
  {#each [card.project, agentName(card.agent), modified !== undefined ? ago(modified) : ""].filter(Boolean) as bit, i (i)}
    <span class="break-all">{i ? " · " : ""}{bit}</span>
  {/each}
</span>
{#if isTicket(card) && repo}
  <span class="card-repo" data-testid="repo-status">
    <BranchIcon size={12} strokeWidth={1.5} class="shrink-0" aria-hidden="true" />
    {#each repoBits(repo) as b (b.key)}
      <span class={b.key === "commit" ? "w-full truncate" : undefined} style:color={b.tone ? TONES[b.tone] : undefined}>{b.text}</span>
    {/each}
  </span>
{/if}
{#if pill || stage || card.page?.action}
  <span class="mt-2 flex flex-wrap gap-1.5" data-testid="pills">
    {#if pill?.unfiled}
      <span class="pill pill-wrap" data-testid="unfiled" title={UNFILED_TIP}
        ><span class="dot" aria-hidden="true"></span>No project · <kbd class="pill-key">f</kbd> to move</span
      >
    {:else if pill?.chip}
      <span
        class={["pill pill-wrap", `chip-${pill.chip.shape}`, pill.tinted && "pill-tinted"]}
        data-key={pill.chip.key}
        title={chipTip(pill.chip.key, pill.chip.label)}
        style:--pill={pill.chip.color}>{pill.chip.label}</span
      >
    {/if}
    {#if stage}
      <span class="pill pill-wrap chip-kind" data-testid="stage" title={chipTip("stage", stage)} style:--pill="var(--chips-fg)">{stage}</span>
    {/if}
    {#if card.page?.action}
      <!-- What <cr> does here: a badge, since the column already says it waits. -->
      <span class="badge" data-testid="action" title="<cr>: {card.page.action.label}">{card.page.action.label}</span>
    {/if}
  </span>
{/if}
{#if card.page?.jira}
  <span class="mt-2 flex"><JiraBadge jira={card.page.jira} {report} /></span>
{/if}
{/if}
