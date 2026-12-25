<script lang="ts" module>
  import type { KeyBinding } from "../keymap";

  export type AgentPanelAction = "runs" | "stop" | "new-session" | "terminal" | "sessions" | "close";

  /** The panel's keys; its footer shows them, and the buttons run the same handlers. */
  export const AGENT_PANEL_KEYS: KeyBinding<AgentPanelAction>[] = [
    { keys: ["j", "k"], action: "runs", label: "runs" },
    { keys: ["c"], ctrl: true, action: "stop", label: "stop", show: "⌃C" },
    { keys: ["N"], action: "new-session", label: "new session" },
    { keys: ["T"], action: "terminal", label: "open in terminal" },
    { keys: ["S"], action: "sessions", label: "sessions" },
    { keys: ["q", "Escape"], action: "close", label: "close", show: "q" },
  ];
</script>

<script lang="ts">
  // The Agent panel (bottom, SPC a p): the shown run's streamed output on
  // the left, this session's run history on the right (agent, command,
  // start and end, exit code, Pages touched), and the session's controls:
  // Stop (<c-c>: the process ends, the plan's session is kept for the next
  // run), New session (N: the plan's agent_session: goes), Open in terminal
  // (T: take the session over interactively), Sessions (S: the plan's
  // Sessions view). j/k pick a run, q or <esc> closes. The history is the
  // plans' run logs, so it survives a restart.
  import KeyHints from "../KeyHints.svelte";
  import { type KeyHandlers, dispatchKey, keyHints } from "../keymap";
  import { tick } from "svelte";
  import type { AgentRun } from "../api";
  import type { AgentStore } from "./agents.svelte";

  interface Props {
    agents: AgentStore;
    /** Opens a Page the run touched. */
    onopen: (path: string) => void;
    onclose: () => void;
  }

  let { agents, onopen, onclose }: Props = $props();

  let root = $state<HTMLElement>();
  let log = $state<HTMLElement>();

  const run = $derived(agents.current);
  const lines = $derived(run ? (agents.output[run.id] ?? []) : []);
  const history = $derived([...agents.runs].reverse());

  // Follow the output as it streams.
  $effect(() => {
    void lines.length;
    void tick().then(() => {
      if (log) log.scrollTop = log.scrollHeight;
    });
  });

  export function focus() {
    root?.focus();
  }

  const handlers: KeyHandlers<AgentPanelAction> = {
    runs: (e) => agents.step(e.key === "j" ? -1 : 1),
    stop: () => void agents.stop(),
    "new-session": () => void agents.newSession(),
    terminal: () => void agents.openInTerminal(),
    sessions: () => openSessions(),
    close: () => onclose(),
  };

  /** The panel's keys (`AGENT_PANEL_KEYS`); true when one was used. */
  export function key(e: KeyboardEvent): boolean {
    if (!dispatchKey(AGENT_PANEL_KEYS, handlers, e)) return false;
    e.preventDefault();
    return true;
  }

  const time = (secs: number | null) =>
    secs === null ? "" : new Date(secs * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });

  function status(r: AgentRun): string {
    if (r.running) return "running";
    if (r.mode === "terminal") return "in terminal";
    if (r.exit_code === null) return "stopped";
    return r.exit_code === 0 ? "done" : `exit ${r.exit_code}`;
  }

  /** The shown run's plan's Sessions view. */
  function openSessions() {
    if (run?.plan) agents.openSessions(run.space, run.plan);
  }

  const agentName = (r: AgentRun) => (r.agent === "claude" ? "Claude" : "OpenCode");
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<section
  bind:this={root}
  aria-label="Agent panel"
  tabindex="0"
  class="flex h-[240px] shrink-0 flex-col border-t border-chrome-border bg-chrome-bg focus:outline-none"
  data-pane="agent"
  onkeydown={(e) => {
    if (key(e)) e.stopPropagation();
  }}
>
  <header class="flex h-9 shrink-0 items-center gap-3 border-b border-chrome-border px-4 text-xs">
    <span class="section-label">Agent</span>
    {#if run}
      <span class="flex min-w-0 items-center gap-2">
        <span class="font-medium">{agentName(run)}</span>
        <span class="truncate font-mono text-chrome-muted" title={run.page}>{run.plan ?? run.page}</span>
        <span class={["badge", run.running && "presence"]} data-status={status(run)}>{status(run)}</span>
      </span>
    {:else}
      <span class="text-chrome-muted">No runs yet: <kbd>SPC a a</kbd> runs the open Page's next step</span>
    {/if}
    <div class="ml-auto flex items-center gap-1.5">
      <button class="btn btn-quiet btn-sm" disabled={!run?.running} onclick={() => void agents.stop()}>Stop <kbd>⌃C</kbd></button>
      <button class="btn btn-quiet btn-sm" disabled={!run?.plan} onclick={() => void agents.newSession()}>New session <kbd>N</kbd></button>
      <button class="btn btn-quiet btn-sm" disabled={!run?.plan} onclick={() => void agents.openInTerminal()}>Open in terminal <kbd>T</kbd></button>
      <button class="btn btn-quiet btn-sm" disabled={!run?.plan} onclick={openSessions}>Sessions <kbd>S</kbd></button>
      <button class="btn btn-quiet btn-sm" aria-label="Close the Agent panel" onclick={onclose}>×</button>
    </div>
  </header>
  <div class="flex min-h-0 flex-1">
    <div bind:this={log} class="agent-output min-w-0 flex-1 overflow-y-auto px-4 py-2" aria-label="Agent output" aria-live="polite">
      {#if run}
        <p class="text-chrome-muted">$ {run.command}</p>
        {#each lines as line, i (i)}
          <p
            class={[
              "whitespace-pre-wrap",
              line.kind === "tool" && "text-chrome-muted",
              line.kind === "error" && "text-chrome-danger",
              line.kind === "done" && "text-chrome-accent",
              line.kind === "info" && "text-chrome-muted",
            ]}
            data-kind={line.kind}
          >{line.kind === "tool" ? `→ ${line.text}` : line.text}</p>
        {/each}
        {#if run.running && !lines.length}<p class="text-chrome-muted">Waiting for the agent…</p>{/if}
      {/if}
    </div>
    <aside class="w-[320px] shrink-0 overflow-y-auto border-l border-chrome-border" aria-label="Run history">
      <h3 class="section-label px-3 pt-2 pb-1">History</h3>
      <ul>
        {#each history as r (r.id)}
          <li>
            <button
              class={["flex w-full flex-col gap-0.5 px-3 py-1.5 text-left text-xs hover:bg-chrome-hover", r.id === run?.id && "bg-chrome-selected"]}
              aria-current={r.id === run?.id ? "true" : undefined}
              data-run={r.id}
              onclick={() => (agents.selected = r.id)}
            >
              <span class="flex items-center gap-2">
                <span class="font-medium">{agentName(r)}</span>
                <span class="text-chrome-muted">{r.mode}</span>
                <span class="ml-auto font-mono text-chrome-muted">{time(r.started)}{r.ended ? `–${time(r.ended)}` : ""}</span>
              </span>
              <span class="truncate font-mono text-chrome-muted" title={r.command}>{r.command}</span>
              <span class="flex items-center gap-2 text-chrome-muted">
                <span>{status(r)}</span>
                {#if r.pages.length}<span>· {r.pages.length} {r.pages.length === 1 ? "Page" : "Pages"}</span>{/if}
              </span>
            </button>
            {#if r.id === run?.id && r.pages.length}
              <ul class="pb-1">
                {#each r.pages as p (p)}
                  <li><button class="block w-full truncate px-6 py-0.5 text-left font-mono text-[11px] text-chrome-muted hover:text-chrome-fg" onclick={() => onopen(p)}>{p}</button></li>
                {/each}
              </ul>
            {/if}
          </li>
        {:else}
          <li class="px-3 py-2 text-xs text-chrome-muted">Runs show here, kept per plan across restarts.</li>
        {/each}
      </ul>
    </aside>
  </div>
  <footer class="flex h-6 shrink-0 items-center gap-3 border-t border-chrome-border px-4 text-[11px] text-chrome-muted">
    <KeyHints hints={keyHints(AGENT_PANEL_KEYS)} />
    <span class="ml-auto">Copy for Claude (<kbd>SPC c</kbd>) still works too</span>
  </footer>
</section>
