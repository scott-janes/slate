<script lang="ts">
  // The sessions of a Page's plan (else of the Page) in one chip,
  // "Claude · 3 runs · 12m ago", on its header: a click opens its Sessions
  // view. Its latest session's agent activity, when it has some, replaces
  // the age ("Claude · 3 runs · working"). Hidden until it has a session.
  import { type PlanSessions, api } from "../api";
  import { latest } from "../latest";
  import { ago } from "../time";
  import { type AgentStore, agentShort } from "./agents.svelte";

  interface Props {
    agents: AgentStore;
    space: string;
    /** The open Page (its plan's sessions when it is in one). */
    path: string;
  }

  let { agents, space, path }: Props = $props();

  let view = $state<PlanSessions | null>(null);
  const reads = latest();

  $effect(() => {
    // Read again as runs start and end.
    void agents.runs.map((r) => `${r.id}${r.running}`).join();
    void agents.sessionsFor;
    const current = reads.start();
    void api
      .planSessions(space, path)
      .catch(() => null)
      .then((v) => {
        if (current()) view = v;
      });
  });

  const latestSession = $derived(view?.sessions[0] ?? null);
  const doing = $derived(latestSession ? (agents.activity.find((a) => a.session === latestSession.id)?.state ?? null) : null);
  const runs = $derived(view?.sessions.reduce((n, s) => n + s.run_count, 0) ?? 0);
  const text = $derived(
    latestSession
      ? [
          agentShort(latestSession.agent),
          `${runs} ${runs === 1 ? "run" : "runs"}`,
          doing ?? (latestSession.live ? "live" : latestSession.last_active ? `${ago(latestSession.last_active)} ago` : ""),
        ]
          .filter(Boolean)
          .join(" · ")
      : "",
  );
</script>

{#if latestSession}
  <button
    class={["badge hover:bg-chrome-hover", (doing === "working" || (!doing && latestSession.live)) && "presence"]}
    data-state={doing}
    data-testid="session-chip"
    title="Agent sessions"
    onclick={() => agents.openSessions(space, path)}>{text}</button
  >
{/if}
