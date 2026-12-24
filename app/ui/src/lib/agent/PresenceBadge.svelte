<script lang="ts">
  // "Claude · editing": shown on a Board card, a tree row or the open
  // Page's header while an agent session writes to that Page (presence
  // fades a few minutes after its last write).
  import type { Presence } from "../api";
  import { agentLabel, editingSessions } from "./agents.svelte";

  interface Props {
    presence: Presence[];
    space: string | null;
    path: string;
    /** Just the dot, for tight rows. */
    compact?: boolean;
  }

  let { presence, space, path, compact = false }: Props = $props();

  const sessions = $derived(space ? editingSessions(presence, space, path) : []);
  const label = $derived([...new Set(sessions.map((s) => agentLabel(s.client)))].join(", "));
</script>

{#if sessions.length}
  <span class="presence" data-presence={path} title="{label} is editing this Page" aria-label="{label} · editing">
    {#if !compact}{label} · editing{/if}
  </span>
{/if}
