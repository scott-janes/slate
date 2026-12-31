<script lang="ts">
  import { SESSION_KEYS, type SessionAction } from "./sessionKeys";
  import { type KeyHandlers, dispatchKey } from "../keymap";
  // A plan's Sessions view: every agent session tied to the plan (its
  // current one and the earlier ones in its run log), newest first,
  // with agent, id, started and last active, live or ended, runs and Pages
  // touched. A session expands to its runs (step, command, start and end,
  // exit code, Pages). Each action is a button and a key, running the same
  // thing: Resume here (r), Open in terminal (t), Make current (c), Forget
  // (d, then y), View conversation (v: the agent's own transcript,
  // read-only, when it keeps one). j/k pick, l/<cr> expands, h folds,
  // q/<esc> closes (or leaves the transcript).
  import { onMount, tick } from "svelte";
  import { type AgentRun, type AgentSessionInfo, type PlanSessions, type TranscriptTurn, api } from "../api";
  import { toolLine } from "./stream";
  import { message } from "../pageSession.svelte";
  import { ago } from "../time";
  import { type AgentStore, agentShort, sessionKey } from "./agents.svelte";
  import { openLabel } from "./names";

  interface Props {
    agents: AgentStore;
    space: string;
    /** A Page in the plan (its plan.md, usually). */
    path: string;
    /** Opens a Page a run touched. */
    onopen: (path: string) => void;
    onclose: () => void;
  }

  let { agents, space, path, onopen, onclose }: Props = $props();

  let view = $state<PlanSessions | null>(null);
  let error = $state<string | null>(null);
  let at = $state(0);
  let expanded = $state<Record<string, boolean>>({});
  /** The session Forget waits to be confirmed for. */
  let forgetting = $state<string | null>(null);
  let transcript = $state<{ session: AgentSessionInfo; turns: TranscriptTurn[] } | null>(null);
  let host = $state<HTMLElement>();

  async function load() {
    try {
      view = await api.planSessions(space, path);
      error = null;
      at = Math.min(at, Math.max(0, view.sessions.length - 1));
    } catch (e) {
      error = message(e);
    }
  }

  onMount(() => {
    void load().then(() => host?.focus());
  });

  const sessions = $derived(view?.sessions ?? []);
  const plan = $derived(view?.plan ?? path);

  const time = (secs: number | null) =>
    !secs ? "" : new Date(secs * 1000).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });

  /** A run's step: the sw command its prompt carries. */
  const stepOf = (r: AgentRun) => /\/sw:(\w+)/.exec(r.prompt)?.[1] ?? (r.prompt ? "message" : "terminal");

  function runStatus(r: AgentRun): string {
    if (r.running) return "running";
    if (r.mode !== "headless") return r.mode === "app" ? "in the app" : "in terminal";
    if (r.exit_code === null) return "stopped";
    return `exit ${r.exit_code}`;
  }

  async function resume(s: AgentSessionInfo) {
    const run = await agents.resume(space, plan, s);
    if (run) onclose();
  }

  async function terminal(s: AgentSessionInfo) {
    await agents.openSessionInTerminal(space, plan, s);
    void load();
  }

  async function makeCurrent(s: AgentSessionInfo) {
    if (await agents.makeCurrent(space, plan, s)) void load();
  }

  async function forget(s: AgentSessionInfo) {
    forgetting = null;
    if (await agents.forget(space, plan, s)) void load();
    host?.focus();
  }

  async function conversation(s: AgentSessionInfo) {
    if (!s.transcript) return;
    try {
      transcript = { session: s, turns: await api.sessionTranscript(space, plan, sessionKey(s)) };
      await tick();
      host?.focus();
    } catch (e) {
      error = message(e);
    }
  }

  function toggle(s: AgentSessionInfo, open = !expanded[s.id]) {
    expanded[s.id] = open;
  }

  /** The view's keys; true when one was used. */
  export function key(e: KeyboardEvent): boolean {
    if (e.metaKey || e.ctrlKey || e.altKey) return false;
    if (transcript) {
      if (e.key === "Escape" || e.key === "q" || e.key === "h") transcript = null;
      else return false;
      e.preventDefault();
      return true;
    }
    const s = sessions[at];
    if (forgetting) {
      if (e.key === "y" && s) void forget(s);
      else forgetting = null;
    } else if (!dispatchKey(SESSION_KEYS, handlers, e)) return false;
    e.preventDefault();
    return true;
  }

  /** What each of `SESSION_KEYS` does on the session in hand; false: not taken. */
  const handlers: KeyHandlers<SessionAction> = {
    close: () => onclose(),
    move: (e) => {
      at = e.key === "j" ? Math.min(sessions.length - 1, at + 1) : Math.max(0, at - 1);
    },
    expand: () => (sessions[at] ? toggle(sessions[at], true) : false),
    fold: () => (sessions[at] ? toggle(sessions[at], false) : false),
    resume: () => (sessions[at] ? void resume(sessions[at]) : false),
    terminal: () => (sessions[at] ? void terminal(sessions[at]) : false),
    current: () => (sessions[at] && !sessions[at].current ? void makeCurrent(sessions[at]) : false),
    forget: () => {
      if (!sessions[at]) return false;
      forgetting = sessions[at].id;
    },
    view: () => (sessions[at]?.transcript ? void conversation(sessions[at]) : false),
  };
</script>

<div class="scrim z-40 flex items-start justify-center pt-[10vh]" role="presentation" onclick={onclose}>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    role="dialog"
    aria-modal="true"
    aria-label="Sessions"
    tabindex="-1"
    class="dialog flex max-h-[76vh] w-[760px] flex-col overflow-hidden focus:outline-none"
    bind:this={host}
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (key(e)) e.stopPropagation();
    }}
  >
    <header class="flex items-center gap-3 border-b border-chrome-border px-4 py-3">
      <div class="min-w-0">
        <h2 class="pane-title">Sessions{view ? ` · ${view.title}` : ""}</h2>
        <p class="truncate font-mono text-[11px] text-chrome-muted">{plan}</p>
      </div>
      {#if transcript}
        <button class="btn btn-quiet btn-sm ml-auto" onclick={() => (transcript = null)}>Back <kbd>&lt;esc&gt;</kbd></button>
      {:else}
        <button class="btn btn-quiet btn-sm ml-auto" aria-label="Close Sessions" onclick={onclose}>×</button>
      {/if}
    </header>
    {#if error}<p role="alert" class="px-4 pt-2 text-sm text-chrome-danger">{error}</p>{/if}

    {#if transcript}
      <section aria-label="Conversation" class="agent-output min-h-0 flex-1 space-y-2 overflow-y-auto px-4 py-3">
        <p class="text-xs text-chrome-muted">
          {agentShort(transcript.session.agent)}'s own transcript of session <span class="font-mono">{transcript.session.id}</span>, read-only.
        </p>
        {#each transcript.turns as t, i (i)}
          <div class="flex gap-3" data-role={t.role}>
            <span class={["w-16 shrink-0 text-[11px]", t.role === "user" ? "text-chrome-accent" : "text-chrome-muted"]}>{t.role === "assistant" ? agentShort(transcript.session.agent) : t.role === "user" ? "You" : "tool"}</span>
            <p class={["min-w-0 flex-1 whitespace-pre-wrap", t.role === "tool" && "text-chrome-muted"]}>{t.role === "tool" ? `→ ${toolLine(t.text, t.target)}` : t.text}</p>
          </div>
        {:else}
          <p class="text-chrome-muted">The transcript is empty.</p>
        {/each}
      </section>
    {:else}
      <ul class="min-h-0 flex-1 overflow-y-auto p-1.5" aria-label="Agent sessions">
        {#each sessions as s, i (s.id)}
          <li class={["rounded-md px-3 py-2", i === at && "bg-chrome-selected"]} aria-current={i === at ? "true" : undefined} data-session={s.id}>
            <div class="flex items-center gap-2 text-sm">
              <button
                class="btn btn-quiet btn-sm px-1"
                aria-label={expanded[s.id] ? "Hide runs" : "Show runs"}
                aria-expanded={!!expanded[s.id]}
                onclick={() => {
                  at = i;
                  toggle(s);
                }}>{expanded[s.id] ? "▾" : "▸"}</button
              >
              <span class="font-medium">{agentShort(s.agent)}</span>
              <span class="truncate font-mono text-[11px] text-chrome-muted" title={s.id}>{s.id}</span>
              {#if s.current}<span class="badge">current</span>{/if}
              <span class={["badge", s.live && "presence"]}>{s.live ? "live" : "ended"}</span>
              <span class="ml-auto shrink-0 text-xs text-chrome-muted">
                {s.run_count} {s.run_count === 1 ? "run" : "runs"} · {s.pages.length} {s.pages.length === 1 ? "Page" : "Pages"}
              </span>
            </div>
            <p class="mt-0.5 pl-8 text-[11px] text-chrome-muted">
              {#if s.started}started {time(s.started)} · last active {ago(s.last_active)} ago{:else}no runs logged yet{/if}
            </p>
            <div class="mt-1.5 flex flex-wrap gap-1.5 pl-8" role="group" aria-label="Actions for {s.id}">
              <button class="btn btn-secondary btn-sm" onclick={() => void resume(s)}>Resume here <kbd>r</kbd></button>
              <button class="btn btn-secondary btn-sm" onclick={() => void terminal(s)}>{openLabel(s.agent, agents.opens(s.agent))} <kbd>t</kbd></button>
              {#if !s.current}
                <button class="btn btn-secondary btn-sm" onclick={() => void makeCurrent(s)}>Make current <kbd>c</kbd></button>
              {/if}
              {#if s.transcript}
                <button class="btn btn-secondary btn-sm" onclick={() => void conversation(s)}>View conversation <kbd>v</kbd></button>
              {/if}
              {#if forgetting === s.id}
                <span class="flex items-center gap-1.5 text-xs" role="group" aria-label="Confirm forget">
                  Forget its {s.run_count} {s.run_count === 1 ? "run" : "runs"}?
                  <button class="btn btn-danger btn-sm" onclick={() => void forget(s)}>Forget <kbd>y</kbd></button>
                  <button class="btn btn-quiet btn-sm" onclick={() => (forgetting = null)}>Cancel</button>
                </span>
              {:else}
                <button class="btn btn-quiet btn-sm" onclick={() => (forgetting = s.id)}>Forget <kbd>d</kbd></button>
              {/if}
            </div>
            {#if expanded[s.id]}
              <ul class="mt-2 space-y-1 pl-8" aria-label="Runs of {s.id}">
                {#each s.runs as r (r.id)}
                  <li class="rounded border border-chrome-border px-2 py-1.5 text-xs" data-run={r.id}>
                    <div class="flex items-center gap-2">
                      <span class="font-medium">{stepOf(r)}</span>
                      <span class="text-chrome-muted">{r.mode}</span>
                      <span class="ml-auto font-mono text-chrome-muted">{time(r.started)}{r.ended ? ` – ${time(r.ended)}` : ""}</span>
                      <span class="badge">{runStatus(r)}</span>
                    </div>
                    <p class="truncate font-mono text-[11px] text-chrome-muted" title={r.command}>{r.command}</p>
                    {#if r.pages.length}
                      <div class="mt-1 flex flex-wrap gap-1">
                        {#each r.pages as p (p)}
                          <button class="font-mono text-[11px] text-chrome-muted underline hover:text-chrome-fg" onclick={() => onopen(p)}>{p}</button>
                        {/each}
                      </div>
                    {/if}
                  </li>
                {:else}
                  <li class="text-xs text-chrome-muted">No runs logged for this session.</li>
                {/each}
              </ul>
            {/if}
          </li>
        {:else}
          <li class="px-3 py-6 text-center text-sm text-chrome-muted">
            {view ? "No agent sessions here yet: Run ▸ in the header (or SPC a a) starts one." : "Reading sessions…"}
          </li>
        {/each}
      </ul>
    {/if}
    <footer class="flex h-7 shrink-0 items-center gap-3 border-t border-chrome-border px-4 text-[11px] text-chrome-muted">
      <span><kbd>j</kbd> <kbd>k</kbd> sessions</span>
      <span><kbd>l</kbd> runs</span>
      <span><kbd>r</kbd> resume</span>
      <span><kbd>t</kbd> terminal</span>
      <span><kbd>c</kbd> make current</span>
      <span><kbd>d</kbd> forget</span>
      <span><kbd>v</kbd> conversation</span>
      <span class="ml-auto"><kbd>q</kbd> close</span>
    </footer>
  </div>
</div>
