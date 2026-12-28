<script lang="ts">
  // A Page's agent badge, on a Board card, a ticket row or the open Page's
  // header: "Claude · working" mid-turn, "Claude · waiting" once its turn
  // ended (agent activity: the sw plugin's hooks, or slate's headless
  // runs), else "Claude · edited 2m ago" from presence (which fades a few
  // minutes after the session's last write).
  import type { Activity, Presence } from "../api";
  import { pageBadge } from "./agents.svelte";

  interface Props {
    presence: Presence[];
    activity?: Activity[];
    space: string | null;
    path: string;
    /** Just the dot, for tight rows. */
    compact?: boolean;
  }

  let { presence, activity = [], space, path, compact = false }: Props = $props();

  const badge = $derived(space ? pageBadge(activity, presence, space, path) : null);
</script>

{#if badge}
  <span class="presence" data-presence={path} data-state={badge.state} title={badge.title} aria-label={badge.text}>
    {#if !compact}{badge.text}{/if}
  </span>
{/if}
