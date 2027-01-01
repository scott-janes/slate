<script lang="ts">
  // The WRITE header's run button, the mouse's SPC a a / SPC a s: a split
  // button "Run ▸ <next step>" ("Grill with Claude", "Build TICK-021"; the
  // label is slate-core's, from Copy for Claude's mapping). The main part
  // runs the step with the default agent; ▾ opens a menu: run with Claude
  // Code or OpenCode, Copy for Claude, Open in terminal. Hidden when the
  // Page has no next step (and, by App, on a grill round with open
  // questions: "Answer N questions" stands there); "Running…" with Stop while a run on its plan is
  // live; disabled with a tooltip when no agent is set up, or while the
  // in-progress guard holds it (saying why; ▾ offers Build anyway on a
  // ticket in Doing with no agent heard).
  import { stepTip } from "../tips";
  import { tick } from "svelte";
  import { type AgentKind, type NextStep, type TicketRun, api } from "../api";
  import { latest } from "../latest";
  import { openLabel } from "./names";
  import { type AgentStore, NOT_CONNECTED } from "./agents.svelte";
  import { WORKTREE_LABEL, anywayLabel, heldReason, offersAnyway, offersWorktree } from "../plan/guard";

  interface Props {
    agents: AgentStore;
    space: string;
    path: string;
    /** Changes when the Page's frontmatter does, so the step is read again. */
    revision: string;
    /** Runs the step (the open Page saved first): the same as SPC a a / SPC a s; `anyway` past the in-progress guard (Build anyway). */
    onrun: (agent: AgentKind | null, mode?: "terminal", anyway?: boolean) => void;
    /** Copy for Claude, as SPC c does. */
    oncopy: () => void;
    /** Build in a worktree: the ticket beside the one building in the checkout. */
    onworktree?: () => void;
    /** Run with options…: the ▾ item on a plan (SPC a o). */
    onoptions?: () => void;
    /** On a plan, says what Run does when its Ticket Run Plan is parallel ("Run 3 in parallel"; `onrun` runs it, as SPC a a does). */
    plans?: boolean;
    /** The step read (null: none), so the palette says the same. */
    onstep?: (step: NextStep | null) => void;
  }

  let { agents, space, path, revision, onrun, oncopy, onworktree, onoptions, plans = false, onstep }: Props = $props();

  let step = $state<NextStep | null>(null);
  /** A plan's Ticket Run Plan: parallel → the main part runs it. */
  let ticketRun = $state<TicketRun | null>(null);
  let open = $state(false);
  let at = $state(0);
  let menuEl = $state<HTMLElement>();
  let toggle = $state<HTMLButtonElement>();
  const reads = latest();

  // What agents are doing, as a key: the in-progress guard can move with it.
  const activityKey = $derived(agents.activity.map((a) => `${a.space}/${a.page}:${a.state}`).join());

  $effect(() => {
    void revision;
    void activityKey;
    const current = reads.start();
    // Read now: the Page can close before the answers come back.
    const [where, page, asks] = [space, path, plans];
    void api
      .nextStep(where, page)
      .catch(() => null)
      .then(async (next) => {
        // On a plan, Run may be a parallel run of its tickets.
        const isPlan = page === "plan.md" || page.endsWith("/plan.md");
        const run = next && isPlan && asks && current() ? await api.ticketRunPlan(where, page).catch(() => null) : null;
        if (!current()) return;
        step = next;
        ticketRun = run;
        onstep?.(next);
      });
  });

  const running = $derived(agents.runningFor(space, path));
  const disabled = $derived(agents.connected === false);
  /** The in-progress guard holds the step: a ticket of the plan is building (or this one is). */
  const held = $derived(heldReason(step?.guard));
  /** A plan's parallel or continuous run is what the main part does: "Run 3 in parallel", "Run 4 in order". */
  const parallel = $derived(!held && ticketRun && ticketRun.mode !== "one" ? ticketRun : null);
  const label = $derived(parallel?.label ?? step?.label ?? "");
  const planTip = $derived(
    parallel?.mode === "continuous"
      ? `${label}: one ticket after another in this checkout, stopping at one Blocked or Awaiting you`
      : `${label}: each ticket in its own worktree, terminal and session`,
  );
  const runMain = () => onrun(null);

  interface Item {
    id: string;
    label: string;
    detail?: string;
    run: () => void;
    needsAgent: boolean;
  }

  /** SPC a a runs the default agent; SPC a s asks which, so it names the other. */
  const keyFor = (agent: AgentKind) => ((agents.defaultAgent ?? "claude") === agent ? "SPC a a" : "SPC a s");
  const items: Item[] = $derived([
    ...(held
      ? offersAnyway(step?.guard)
        ? [{ id: "anyway", label: anywayLabel(step?.guard), run: () => onrun(null, undefined, true), needsAgent: true }]
        : offersWorktree(step?.guard) && onworktree
          ? [{ id: "worktree", label: WORKTREE_LABEL, run: onworktree, needsAgent: true }]
          : []
      : [
          { id: "claude", label: "Run with Claude Code", detail: keyFor("claude"), run: () => onrun("claude"), needsAgent: true },
          { id: "opencode", label: "Run with OpenCode", detail: keyFor("opencode"), run: () => onrun("opencode"), needsAgent: true },
          { id: "t3", label: "Run with T3 Code", detail: keyFor("t3"), run: () => onrun("t3"), needsAgent: true },
        ]),
    // Run with options…: on a plan with tickets to run.
    ...(ticketRun?.tickets.length && onoptions ? [{ id: "options", label: "Run with options…", detail: "SPC a o", run: onoptions, needsAgent: true }] : []),
    { id: "copy", label: "Copy for Claude", detail: "SPC c", run: () => oncopy(), needsAgent: false },
    // T3 Code has no terminal: its steps run in the background only.
    ...(held || step?.agent === "t3" ? [] : [{ id: "terminal", label: openLabel(step?.agent, agents.opens(step?.agent)), run: () => onrun(null, "terminal"), needsAgent: true }]),
  ]);

  async function show() {
    open = true;
    at = 0;
    await tick();
    menuEl?.focus();
  }

  function close() {
    open = false;
    toggle?.focus();
  }

  function pick(item: Item) {
    if (item.needsAgent && disabled) return;
    open = false;
    item.run();
  }

  function menuKey(e: KeyboardEvent) {
    if (e.key === "Escape" || e.key === "q") close();
    else if (e.key === "j" || e.key === "ArrowDown") at = Math.min(items.length - 1, at + 1);
    else if (e.key === "k" || e.key === "ArrowUp") at = Math.max(0, at - 1);
    else if (e.key === "Enter") pick(items[at]);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

{#if step}
  <div class="run-split relative flex items-center" data-testid="run-button">
    {#if running}
      <span class="badge presence" aria-live="polite" title="The agent is working on this Page">Running…</span>
      <button class="btn btn-secondary btn-sm" onclick={() => void agents.stopFor(space, path)} title="Stop the run (the session is kept)">Stop</button>
    {:else}
      <!-- The tooltip is on the wrapper: a disabled button shows none. -->
      <span class="flex" title={disabled ? NOT_CONNECTED : (held ?? (parallel ? planTip : stepTip(step.label, "SPC a a")))}>
        <button class="btn btn-primary btn-sm run-main" data-action="agent-run" disabled={disabled || !!held} onclick={runMain} aria-label={parallel ? label : `Run ▸ ${label}`}>
          {#if !parallel}<span aria-hidden="true">Run ▸</span>{/if}
          {label}
        </button>
        <button
          bind:this={toggle}
          class="btn btn-primary btn-sm run-more"
          aria-label="More ways to run"
          aria-haspopup="menu"
          aria-expanded={open}
          onclick={() => (open ? close() : void show())}>▾</button
        >
      </span>
    {/if}
    {#if open}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div
        role="menu"
        tabindex="0"
        aria-label="Run {step.label}"
        class="dialog absolute top-full right-0 z-20 mt-1 w-60 p-1 text-sm focus:outline-none"
        bind:this={menuEl}
        onkeydown={menuKey}
        onfocusout={(e) => {
          if (!menuEl?.contains(e.relatedTarget as Node | null)) open = false;
        }}
      >
        {#each items as item, i (item.id)}
          <button
            type="button"
            role="menuitem"
            tabindex="-1"
            aria-label={item.label}
            data-action={item.id === "anyway" ? "card-menu.anyway" : item.id === "options" ? "agent-run-options" : undefined}
            class={["row w-full", i === at && "selected"]}
            disabled={item.needsAgent && disabled}
            title={item.needsAgent && disabled ? NOT_CONNECTED : undefined}
            onclick={() => pick(item)}
          >
            {item.label}
            {#if item.detail}<kbd class="ml-auto">{item.detail}</kbd>{/if}
          </button>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .run-main {
    border-top-right-radius: 0;
    border-bottom-right-radius: 0;
  }
  .run-more {
    border-top-left-radius: 0;
    border-bottom-left-radius: 0;
    border-left: 1px solid color-mix(in srgb, var(--chrome-bg) 35%, transparent);
    padding-inline: 6px;
  }
</style>
