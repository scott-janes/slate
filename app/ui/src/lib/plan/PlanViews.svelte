<script lang="ts">
  // A plan's pipeline and its stack, opened from the Board (`i` and `s` on
  // a plan card or any card of the plan) and filling PLAN's main area like
  // a grill round. The pipeline is slate-core's seven stages (idea, grill,
  // spec, tickets, build, check, done), each a narrow column with its state
  // and the Pages it holds; h/l and j/k walk them, <cr> opens one in WRITE.
  // The stack is the plan's tickets in `blocked_by` order, indented by
  // depth, each with its repo status (branch, ahead/behind, uncommitted
  // files, PR and CI, or a trunk ticket's commits) asked of the core in the
  // background; o opens a ticket's PR, r reads git and gh again. i and s
  // switch between the two; <esc> goes back to the Board.
  import { onMount, tick } from "svelte";
  import { api, type Pipeline, type RepoStatus, type StackTicket, type StageState } from "../api";
  import { type KeyBinding, type KeyHandlers, dispatchKey, keyHints } from "../keymap";
  import { message } from "../pageSession.svelte";
  import { repoBits } from "./repo";
  import JiraBadge from "./JiraBadge.svelte";
  import WorkflowIcon from "@lucide/svelte/icons/workflow";
  import LayersIcon from "@lucide/svelte/icons/layers";
  import BranchIcon from "@lucide/svelte/icons/git-branch";

  export type PlanView = "pipeline" | "stack";

  interface Props {
    space: string;
    /** The plan's `plan.md`. */
    plan: string;
    view: PlanView;
    /** Opens a Page in WRITE at its top. */
    openPage: (path: string) => void;
    onclose: () => void;
    report: (error: string | null) => void;
  }

  let { space, plan, view = $bindable(), openPage, onclose, report }: Props = $props();

  let pipeline = $state<Pipeline | null>(null);
  let stack = $state<StackTicket[] | null>(null);
  /** Each ticket's repo status as it arrives (null: no repo, or it couldn't be read). */
  let repo = $state<Record<string, RepoStatus | null>>({});
  let host = $state<HTMLElement>();
  /** Pipeline: the stage and the Page in it selected. Stack: the ticket. */
  let stage = $state(0);
  let item = $state(0);
  let row = $state(0);

  const stages = $derived(pipeline?.stages ?? []);
  const selectedItem = $derived(stages[stage]?.items[item] ?? null);
  const selectedTicket = $derived(stack?.[row] ?? null);
  const title = $derived(pipeline?.title ?? plan);

  /** A stage's dot: active blue, done green, skipped and waiting quiet. */
  const DOTS: Record<StageState, string> = {
    active: "var(--chips-in-progress)",
    done: "var(--chips-done)",
    skipped: "var(--chrome-muted)",
    waiting: "var(--chrome-border)",
  };
  const TONES = { good: "var(--chips-done)", bad: "var(--chips-blocked)", warn: "var(--chips-awaiting-you)" };
  /** A ticket's dot by its state. */
  const stateDot = (state: string | null) =>
    state === "done"
      ? "var(--chips-done)"
      : state === "blocked"
        ? "var(--chips-blocked)"
        : state && ["doing", "in-progress", "review"].includes(state)
          ? "var(--chips-in-progress)"
          : "var(--chips-fg)";

  async function loadRepo(tickets: StackTicket[], refresh = false) {
    // Each lands as it comes (the core keeps them a short while).
    await Promise.all(
      tickets.map(async (t) => {
        try {
          repo[t.path] = await api.repoStatus(space, t.path, refresh);
        } catch {
          repo[t.path] = null;
        }
      }),
    );
  }

  onMount(async () => {
    try {
      [pipeline, stack] = await Promise.all([api.planPipeline(space, plan), api.planStack(space, plan)]);
    } catch (e) {
      report(message(e));
      onclose();
      return;
    }
    // Start on the first active stage's first Page.
    const first = stages.findIndex((s) => s.state === "active" && s.items.length);
    stage = Math.max(0, first);
    await tick();
    host?.focus();
    void loadRepo(stack ?? []);
  });

  /** Moves to stage `to` (clamped), keeping the row where it can. */
  function toStage(to: number) {
    stage = Math.max(0, Math.min(stages.length - 1, to));
    item = Math.min(item, Math.max(0, (stages[stage]?.items.length ?? 1) - 1));
  }

  type Action = "stage" | "item" | "open" | "pipeline" | "stack" | "pr" | "refresh" | "close";
  const PIPELINE_KEYS: KeyBinding<Action>[] = [
    { keys: ["h", "l"], action: "stage", label: "stage" },
    { keys: ["j", "k"], action: "item", label: "page" },
    { keys: ["Enter"], action: "open", label: "open" },
    { keys: ["s"], action: "stack", label: "stack" },
    { keys: ["Escape"], action: "close", label: "Board" },
  ];
  const STACK_KEYS: KeyBinding<Action>[] = [
    { keys: ["j", "k"], action: "item", label: "ticket" },
    { keys: ["Enter"], action: "open", label: "open" },
    { keys: ["o"], action: "pr", label: "open PR" },
    { keys: ["r"], action: "refresh", label: "refresh" },
    { keys: ["i"], action: "pipeline", label: "pipeline" },
    { keys: ["Escape"], action: "close", label: "Board" },
  ];

  const handlers: KeyHandlers<Action> = {
    stage: (e) => toStage(stage + (e.key === "l" ? 1 : -1)),
    item: (e) => {
      const step = e.key === "j" ? 1 : -1;
      if (view === "stack") row = Math.max(0, Math.min((stack?.length ?? 1) - 1, row + step));
      else item = Math.max(0, Math.min((stages[stage]?.items.length ?? 1) - 1, item + step));
    },
    open: () => {
      const path = view === "stack" ? selectedTicket?.path : selectedItem?.path;
      if (path) openPage(path);
    },
    pipeline: () => void (view = "pipeline"),
    stack: () => void (view = "stack"),
    pr: () => {
      const pr = selectedTicket && repo[selectedTicket.path]?.pr;
      if (pr) void api.openExternal(pr.url).catch((e) => report(message(e)));
      else if (selectedTicket) report(`${selectedTicket.id} has no pull request`);
    },
    refresh: () => {
      repo = {};
      void loadRepo(stack ?? [], true);
    },
    close: () => onclose(),
  };

  /** A key while the view has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    return dispatchKey(view === "stack" ? STACK_KEYS : PIPELINE_KEYS, handlers, e);
  }

  // Keeps the selection in view.
  $effect(() => {
    void stage;
    void item;
    void row;
    void view;
    void tick().then(() => host?.querySelector("[aria-current=true]")?.scrollIntoView?.({ block: "nearest", inline: "nearest" }));
  });
</script>

<section
  aria-label={view === "stack" ? "Stack" : "Pipeline"}
  tabindex="-1"
  class="flex min-h-0 flex-1 flex-col focus:outline-none"
  bind:this={host}
>
  <header class="flex h-11 shrink-0 items-center gap-x-2 border-b border-chrome-border px-4">
    {#if view === "stack"}
      <LayersIcon size={16} strokeWidth={1.5} class="shrink-0 text-chrome-muted" aria-hidden="true" />
    {:else}
      <WorkflowIcon size={16} strokeWidth={1.5} class="shrink-0 text-chrome-muted" aria-hidden="true" />
    {/if}
    <span class="pane-title truncate">{title}</span>
    {#if pipeline?.state}<span class="text-xs text-chrome-muted">{pipeline.state}</span>{/if}
    {#if pipeline?.jira}<JiraBadge jira={pipeline.jira} {report} />{/if}
    <span class="ml-auto flex items-center gap-3">
      <span class="segmented" role="group" aria-label="View">
        <button type="button" tabindex="-1" aria-pressed={view === "pipeline"} onclick={() => (view = "pipeline")}>Pipeline <kbd>i</kbd></button>
        <button type="button" tabindex="-1" aria-pressed={view === "stack"} onclick={() => (view = "stack")}>Stack <kbd>s</kbd></button>
      </span>
      <span class="flex items-center gap-1.5 text-xs text-chrome-muted">Board <kbd>esc</kbd></span>
    </span>
  </header>

  {#if view === "pipeline"}
    <div class="board-columns flex min-h-0 flex-1 gap-3 overflow-x-auto px-4 pt-3">
      {#each stages as s, si (s.id)}
        <section
          aria-label={s.label}
          data-stage={s.id}
          data-state={s.state}
          data-focused={si === stage ? "true" : undefined}
          class="pipeline-stage flex min-h-0 flex-col"
        >
          <h2 class="column-head">
            <span class="dot" style:--dot={DOTS[s.state]} aria-hidden="true"></span>
            <span>{s.label}</span>
            <span class="font-normal text-chrome-muted">{s.items.length}</span>
            <span class="ml-auto text-[11px] font-normal text-chrome-muted" data-testid="stage-state">{s.state}</span>
          </h2>
          <ul role="list" aria-label="{s.label} pages" class="min-h-8 space-y-1 overflow-y-auto pt-2 pb-3">
            {#each s.items as it, ii (it.path)}
              <li>
                <button
                  type="button"
                  tabindex="-1"
                  class="stage-item"
                  data-item={it.path}
                  aria-current={si === stage && ii === item ? "true" : undefined}
                  title={it.title}
                  onclick={() => openPage(it.path)}
                >
                  <span class="flex items-center gap-1.5">
                    <span class={["min-w-0 truncate", it.label === it.title ? "text-[12px]" : "font-mono text-[11px] text-chrome-muted"]}>{it.label}</span>
                    <span class="ml-auto shrink-0 text-[11px] text-chrome-muted">
                      {it.open !== null ? `${it.open} open` : (it.state ?? "")}
                    </span>
                  </span>
                  {#if it.title !== it.label}
                    <span class="block truncate text-[12px]">{it.title.replace(new RegExp(`^${it.label}[:\\s—-]*`), "")}</span>
                  {/if}
                </button>
              </li>
            {:else}
              <li class="empty-state" aria-current={si === stage ? "true" : undefined}>
                {s.state === "skipped" ? "Skipped" : "Nothing yet"}
              </li>
            {/each}
          </ul>
        </section>
      {/each}
    </div>
  {:else}
    <ul role="list" aria-label="Tickets in stack order" class="min-h-0 flex-1 space-y-1 overflow-y-auto px-4 py-3">
      {#each stack ?? [] as t, ti (t.path)}
        <li>
          <button
            type="button"
            tabindex="-1"
            class="stack-row"
            data-ticket={t.path}
            data-depth={t.depth}
            aria-current={ti === row ? "true" : undefined}
            style:--depth={t.depth}
            onclick={() => openPage(t.path)}
          >
            <span class="flex items-center gap-2">
              {#if t.depth}<span class="stack-elbow" aria-hidden="true">└</span>{/if}
              <span class="dot" style:--dot={stateDot(t.state)} aria-hidden="true"></span>
              <span class="font-mono text-[11px] text-chrome-muted">{t.id}</span>
              <span class="min-w-0 truncate text-[13px] font-semibold">{t.title.replace(new RegExp(`^${t.id}[:\\s—-]*`), "")}</span>
              <span class="ml-auto shrink-0 text-[11px] text-chrome-muted">{t.state ?? "todo"}</span>
            </span>
            <span class="stack-repo" data-testid="repo-status">
              <BranchIcon size={12} strokeWidth={1.5} class="shrink-0" aria-hidden="true" />
              {#if repo[t.path]}
                {#each repoBits(repo[t.path]!) as b (b.key)}
                  <span style:color={b.tone ? TONES[b.tone] : undefined}>{b.text}</span>
                {/each}
              {:else if repo[t.path] === null}
                <span>{t.branch ?? "no branch"}</span><span>no repo status</span>
              {:else}
                <span>{t.branch ?? ""}</span><span>reading git…</span>
              {/if}
              {#if t.missing.length}<span style:color={TONES.warn}>waits on {t.missing.join(", ")} (not in this plan)</span>{/if}
            </span>
          </button>
        </li>
      {:else}
        <li class="empty-state">No tickets yet: /sw:tickets writes them</li>
      {/each}
    </ul>
  {/if}

  <div class="hint-footer gap-6 px-4">
    <p role="note" aria-label="Plan view keys" class="flex min-w-0 items-center gap-4 overflow-hidden">
      {#each keyHints(view === "stack" ? STACK_KEYS : PIPELINE_KEYS) as [k, label] (k)}
        <span class="inline-flex items-center gap-1.5"><kbd>{k}</kbd> {label}</span>
      {/each}
    </p>
  </div>
</section>
