<script lang="ts">
  // Run with options… (SPC a o, the Run button's ▾ on a plan, WRITE's ⋯):
  // one run of a plan's tickets the way you pick, each option starting at
  // the plan's best (slate-core's Ticket Run Plan, Settings → Agents):
  // which tickets (Blocked / Awaiting you ones can't be picked; waiting ones
  // start once what they wait on is Done), parallel or in order, max at
  // once, agent, and session. An option that doesn't apply is greyed out
  // with why (the plan's session in parallel; max at once in order). Run
  // hands the run to slate-core, which checks it (`agent_run_options`).
  // The keys are `RUN_OPTIONS_KEYS`; each button runs the same function.
  import type { AgentKind, RunChoice, RunOptions, TicketRun } from "../api";
  import { dispatchKey, type KeyHandlers, keysOf } from "../keymap";
  import { RUN_OPTIONS_KEYS, type RunOptionsAction } from "./runOptionsKeys";

  interface Props {
    options: RunOptions;
    /** Starts the run picked; true once it started (it closes then). */
    onrun: (run: Omit<TicketRun, "label">) => Promise<boolean>;
    onclose: () => void;
  }

  let { options, onrun, onclose }: Props = $props();

  type Mode = "parallel" | "continuous";
  const PLAN_SESSION_OFF = "A parallel run gives each ticket a new session";
  const MAX_OFF = "A run in order builds one ticket at a time";

  /** A ticket building, Blocked or Awaiting you can't be picked: why. */
  const OFF: Partial<Record<RunChoice["column"], [string, string]>> = {
    doing: ["Building already", "building"],
    blocked: ["Blocked: unblock it first", "Blocked"],
    "awaiting-you": ["Awaiting you: answer it first", "Awaiting you"],
  };
  const offWhy = (t: RunChoice) => OFF[t.column]?.[0] ?? null;

  // The best run's choices, once (svelte: read on purpose at start).
  // svelte-ignore state_referenced_locally
  const best = options.best;
  let picked = $state<string[]>(best.tickets.filter((p) => options.tickets.some((t) => t.path === p && !offWhy(t))));
  let mode = $state<Mode>(best.mode === "parallel" ? "parallel" : "continuous");
  // svelte-ignore state_referenced_locally
  let max = $state(best.mode === "parallel" ? best.max_at_once : options.max_default);
  let agent = $state<AgentKind>(best.agent);
  let session = $state<TicketRun["session"]>(best.mode === "parallel" ? "new-per-ticket" : best.session);
  let starting = $state(false);

  const label = $derived(`Run ${picked.length} ${mode === "parallel" ? "in parallel" : "in order"}`);

  /** Parallel always gives new sessions; back in order, the plan's best session again. */
  function setMode(m: Mode) {
    mode = m;
    session = m === "parallel" || best.mode === "parallel" ? "new-per-ticket" : best.session;
  }

  function toggle(path: string) {
    picked = picked.includes(path) ? picked.filter((p) => p !== path) : [...picked, path];
  }

  /** Every pickable ticket, or only the ones ready now. */
  function pickAll(readyOnly: boolean) {
    picked = options.tickets.filter((t) => !offWhy(t) && (!readyOnly || t.ready)).map((t) => t.path);
  }

  /** Why a ticket can't be picked (null: it can), and what its row says. */
  const why = (t: RunChoice) => offWhy(t) ?? (t.ready ? "Ready" : `Starts once ${t.waits_on.join(", ")} ${t.waits_on.length > 1 ? "are" : "is"} Done`);
  const shownState = (t: RunChoice) => OFF[t.column]?.[1] ?? (t.ready ? "ready" : `after ${t.waits_on.join(", ")}`);

  async function run() {
    if (starting || picked.length === 0) return;
    starting = true;
    const ok = await onrun({
      plan: best.plan,
      mode,
      // In the plan's order; slate-core puts them in blocker or id order.
      tickets: options.tickets.filter((t) => picked.includes(t.path)).map((t) => t.path),
      max_at_once: mode === "parallel" ? Math.max(1, Math.min(10, Math.round(max) || 1)) : 1,
      agent,
      session,
    });
    starting = false;
    if (ok) onclose();
  }

  const handlers: KeyHandlers<RunOptionsAction> = { run: () => void run(), cancel: () => onclose() };

  function key(e: KeyboardEvent) {
    // Enter on a focused button, checkbox or select is that control's own.
    const on = e.target as HTMLElement;
    if (e.key === "Enter" && (on.tagName === "BUTTON" || on.tagName === "SELECT" || (on as HTMLInputElement).type === "checkbox")) return;
    if (dispatchKey(RUN_OPTIONS_KEYS, handlers, e)) {
      e.preventDefault();
      e.stopPropagation();
    }
  }
</script>

<div class="scrim z-40 flex items-start justify-center pt-[12vh]" role="presentation" onclick={onclose}>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    role="dialog"
    aria-modal="true"
    aria-label="Run with options"
    tabindex="-1"
    class="dialog w-[520px] overflow-hidden"
    onclick={(e) => e.stopPropagation()}
    onkeydown={key}
    {@attach (n) => n.focus()}
  >
    <header class="px-4 pt-4 pb-3">
      <h2 class="pane-title">Run with options</h2>
      <p class="mt-0.5 text-xs text-chrome-muted">Each option starts at this plan's best: {best.label || "one ticket"}.</p>
    </header>

    <section class="border-t border-chrome-border px-4 py-3" aria-label="Tickets">
      <div class="mb-1.5 flex items-center gap-2">
        <span class="section-label">Tickets</span>
        <span class="mr-auto"></span>
        <button class="btn btn-quiet btn-sm" onclick={() => pickAll(false)}>All</button>
        <button class="btn btn-quiet btn-sm" onclick={() => pickAll(true)}>Ready now</button>
      </div>
      <ul class="max-h-56 overflow-y-auto">
        {#each options.tickets as t (t.path)}
          <li>
            <label class={["row h-8", offWhy(t) && "opacity-50"]} title={why(t)}>
              <input type="checkbox" checked={picked.includes(t.path)} disabled={!!offWhy(t)} onchange={() => toggle(t.path)} aria-label={t.title} />
              <span class="flex-1 truncate">{t.title}</span>
              <span class="row-meta">{shownState(t)}</span>
            </label>
          </li>
        {/each}
      </ul>
    </section>

    <section class="grid grid-cols-2 gap-x-4 gap-y-3 border-t border-chrome-border px-4 py-3">
      <div>
        <span class="section-label mb-1 block" id="run-mode-label">Run</span>
        <div class="segmented" role="group" aria-labelledby="run-mode-label">
          <button aria-pressed={mode === "parallel"} title="Each ticket in its own worktree, terminal and session, as soon as it is ready" onclick={() => setMode("parallel")}>In parallel</button>
          <button aria-pressed={mode === "continuous"} title="One after another in this checkout, stopping at one Blocked or Awaiting you" onclick={() => setMode("continuous")}>One after another</button>
        </div>
      </div>
      <label class="block" title={mode === "continuous" ? MAX_OFF : "How many build at once (1–10)"}>
        <span class="section-label mb-1 block">Max at once</span>
        <input class="field w-20" type="number" min="1" max="10" aria-label="Max at once" bind:value={max} disabled={mode === "continuous"} />
      </label>
      <label class="block">
        <span class="section-label mb-1 block">Agent</span>
        <select class="field w-full" aria-label="Agent" bind:value={agent}>
          <option value="claude">Claude Code</option>
          <option value="opencode">OpenCode</option>
          <option value="t3">T3 Code</option>
        </select>
      </label>
      <div>
        <span class="section-label mb-1 block" id="run-session-label">Session</span>
        <div class="segmented" role="group" aria-labelledby="run-session-label">
          <button aria-pressed={session === "new-per-ticket"} title="A new session for each ticket" onclick={() => (session = "new-per-ticket")}>New per ticket</button>
          <!-- The tooltip is on the wrapper: a disabled button shows none. -->
          <span class="flex" title={mode === "parallel" ? PLAN_SESSION_OFF : "The plan's one session, reused for each ticket in turn"}>
            <button aria-pressed={session === "plan"} disabled={mode === "parallel"} onclick={() => (session = "plan")}>The plan's</button>
          </span>
        </div>
      </div>
    </section>

    <footer class="flex items-center justify-end gap-2 border-t border-chrome-border px-4 py-3">
      <button class="btn btn-quiet" data-action="run-options.cancel" onclick={onclose}>
        Cancel <kbd aria-hidden="true">{keysOf(RUN_OPTIONS_KEYS, "cancel")}</kbd>
      </button>
      <span title={picked.length === 0 ? "Pick at least one ticket" : undefined}>
        <button class="btn btn-primary" data-action="run-options.run" disabled={starting || picked.length === 0} onclick={() => void run()}>
          {label} <kbd aria-hidden="true">{keysOf(RUN_OPTIONS_KEYS, "run")}</kbd>
        </button>
      </span>
    </footer>
  </div>
</div>
