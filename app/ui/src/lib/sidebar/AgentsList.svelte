<script lang="ts">
  // BOARD sidebar's Agents tab: the agent sessions at work in this Space now
  // (slate's own live processes and MCP sessions writing Pages lately:
  // presence), newest first, each with its plan. A row is a button: a click
  // or <cr> opens its plan's Sessions view; j/k move.
  import { onMount, tick } from "svelte";
  import { type LiveSession, api } from "../api";
  import { latest } from "../latest";
  import { ago } from "../time";
  import { rowNav } from "./rowNav";
  import type { SidebarContext } from "./types";

  interface Props {
    ctx: SidebarContext;
  }

  let { ctx }: Props = $props();

  let sessions = $state<LiveSession[] | null>(null);
  let host = $state<HTMLElement>();
  const reads = latest();

  async function load() {
    const space = ctx.space?.name;
    if (!space) return;
    const newest = reads.start();
    try {
      const next = await api.liveSessions(space);
      if (newest()) sessions = next;
    } catch (e) {
      if (newest()) sessions = [];
      ctx.report(String(e));
    }
  }

  $effect(() => {
    // Read again when presence or the runs change.
    void ctx.agents?.presence;
    void ctx.agents?.runs.map((r) => `${r.id}${r.running}`).join();
    void load();
  });

  onMount(() => {
    const timer = window.setInterval(() => void load(), 15_000);
    return () => window.clearInterval(timer);
  });

  const nav = rowNav(() => host);

  function open(s: LiveSession) {
    const space = ctx.space?.name;
    if (!space) return;
    if (!s.plan) return ctx.report(`${s.agent} isn't working on a plan's Pages: its Pages are ${s.pages.join(", ") || "none yet"}`);
    ctx.agents?.openSessions(space, s.plan);
  }

  export function focus() {
    void tick().then(() => (nav.rows()[0] ?? host)?.focus());
  }

  /** j/k move; a row's button takes <cr> itself. */
  export function key(e: KeyboardEvent): boolean {
    if (e.metaKey || e.ctrlKey || e.altKey) return false;
    if (e.key === "j" || e.key === "k") {
      nav.step(e.key === "j" ? 1 : -1);
      return true;
    }
    return false;
  }
</script>

<div class="flex min-h-0 flex-1 flex-col" bind:this={host}>
  <h3 class="section-label flex items-center gap-2 px-3 pb-1">Agents at work <span class="count" title="{sessions?.length ?? 0} agent {(sessions?.length ?? 0) === 1 ? 'session' : 'sessions'} at work">{sessions?.length ?? 0}</span></h3>
  <ul class="min-h-0 flex-1 overflow-y-auto px-1 pb-2 text-sm" aria-label="Agents">
    {#each sessions ?? [] as s (s.id)}
      <li>
        <button class="row h-auto flex-col items-start gap-0.5 py-1.5" data-row={s.id} data-session={s.id} title="Open the plan's Sessions" onclick={() => open(s)}>
          <span class="flex w-full items-center gap-2">
            <span class="presence" aria-hidden="true"></span>
            <span class="font-medium">{s.agent}</span>
            <span class="min-w-0 flex-1 truncate">{s.plan_title ?? "no plan"}</span>
            <span class="row-meta">{ago(s.last_seen)}</span>
          </span>
          <span class="w-full truncate font-mono text-[11px] text-chrome-muted">{s.plan ?? s.pages[0] ?? s.id}</span>
        </button>
      </li>
    {:else}
      <li class="empty-state m-2">
        {sessions === null ? "Reading…" : "No agent is working here now. Runs you start (Run ▸, SPC a a) and Claude sessions writing through slate show here."}
      </li>
    {/each}
  </ul>
</div>
