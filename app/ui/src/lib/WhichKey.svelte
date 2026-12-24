<script lang="ts">
  // The which-key panel, along the bottom of the window as in the user's
  // Neovim setup: the keys that can follow the leader (and what has been
  // typed after it so far), in columns: groups first (in the accent; they
  // open the next panel), then the app modes in their mode colours, then
  // the other actions. Features not built yet are listed, marked "not yet".
  import type { LeaderOption } from "./leader";
  import { modeForAction } from "./modes";

  interface Props {
    /** The leader as shown, e.g. "Space". */
    leader: string;
    /** The keys typed after the leader so far. */
    prefix: string;
    options: LeaderOption[];
  }

  let { leader, prefix, options }: Props = $props();

  const modeOfOption = (o: LeaderOption) => (o.action ? modeForAction(o.action) : undefined);
  const rank = (o: LeaderOption) => (o.group ? 0 : modeOfOption(o) ? 1 : 2);
  const sorted = $derived(
    [...options]
      .sort((a, b) => rank(a) - rank(b) || a.key.localeCompare(b.key))
      .map((option) => ({ option, mode: modeOfOption(option) })),
  );
</script>

<div
  role="dialog"
  aria-label="Leader keys"
  data-placement="bottom"
  class="fixed inset-x-0 bottom-6 z-30 border-t border-chrome-border bg-chrome-sidebar px-6 pt-2 pb-1 text-sm shadow-xl"
>
  <h2 class="mb-2 flex items-center gap-2 text-xs text-chrome-muted">
    <kbd class="rounded bg-chrome-accent px-1.5 font-semibold text-chrome-accent-fg">{leader}</kbd>
    <span>{prefix ? prefix.split("").join(" ") : "leader"} · {options.length} {options.length === 1 ? "key" : "keys"}</span>
  </h2>
  <ul class="grid grid-flow-col grid-rows-4 gap-x-8 gap-y-0.5" style:grid-auto-columns="minmax(10rem, 1fr)">
    {#each sorted as { option, mode } (option.key)}
      <li class="flex items-baseline gap-2">
        <kbd class="w-4 font-mono text-chrome-accent">{option.key}</kbd>
        <span class="text-chrome-muted" aria-hidden="true">→</span>
        {#if option.group}
          <span class="text-chrome-accent">+{option.label}</span>
        {:else if mode}
          <span style:color="var(--modes-{mode.id})">{option.label}</span>
        {:else}
          <span class={option.ready ? "" : "text-chrome-muted"}>{option.label}</span>
        {/if}
        {#if !option.ready}
          <span class="text-xs text-chrome-muted">not yet</span>
        {/if}
      </li>
    {/each}
  </ul>
  <p class="mt-2 text-center text-xs text-chrome-muted">
    <kbd class="text-chrome-fg">&lt;esc&gt;</kbd> close · <kbd class="text-chrome-fg">&lt;bs&gt;</kbd> back
  </p>
</div>
