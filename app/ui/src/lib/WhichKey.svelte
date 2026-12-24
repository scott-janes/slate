<script lang="ts">
  // The which-key popup: the keys that can follow the leader (and what has
  // been typed after it so far), each with what it does. Features not built
  // yet are listed, marked "not yet".
  import type { LeaderOption } from "./leader";

  interface Props {
    /** The leader as shown, e.g. "Space". */
    leader: string;
    /** The keys typed after the leader so far. */
    prefix: string;
    options: LeaderOption[];
  }

  let { leader, prefix, options }: Props = $props();
</script>

<div
  role="dialog"
  aria-label="Leader keys"
  class="fixed right-4 bottom-10 z-30 min-w-72 rounded-lg border border-chrome-border bg-chrome-sidebar p-2 text-sm shadow-xl"
>
  <p class="mb-1 px-1 text-xs text-chrome-muted">{leader}{prefix ? ` ${prefix.split("").join(" ")}` : ""}</p>
  <ul>
    {#each options as option (option.key)}
      <li class="flex items-baseline gap-3 rounded px-1 py-0.5">
        <kbd class="w-4 font-mono text-chrome-accent">{option.key}</kbd>
        <span class={option.group ? "text-chrome-accent" : option.ready ? "" : "text-chrome-muted"}>
          {option.group ? `+${option.label}` : option.label}
        </span>
        {#if !option.ready}
          <span class="ml-auto pl-3 text-xs text-chrome-muted">not yet</span>
        {/if}
      </li>
    {/each}
  </ul>
</div>
