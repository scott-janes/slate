<script lang="ts">
  // The which-key panel, along the bottom of the window as in the user's
  // Neovim setup: the keys that can follow the leader (and what has been
  // typed after it so far), in columns: groups first (+name in the accent;
  // they open the next panel), then the app modes, then the other actions,
  // in plain text. Features not built yet are listed, marked "not yet".
  import type { LeaderOption } from "./leader";
  import KeyHints from "./KeyHints.svelte";
  import { press } from "./press";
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
  class="dialog fixed inset-x-4 bottom-8 z-30 px-5 pt-3 pb-1"
>
  <h2 class="mb-2 flex items-center gap-2 text-[11px] text-chrome-muted">
    <kbd>{leader}</kbd>
    <span>{prefix ? prefix.split("").join(" ") : "leader"} · {options.length} {options.length === 1 ? "key" : "keys"}</span>
  </h2>
  <ul class="grid grid-flow-col grid-rows-6 gap-x-8" style:grid-auto-columns="minmax(11rem, 1fr)">
    {#each sorted as { option } (option.key)}
      <li>
        <!-- A click types the key: the leader goes on (a group) or runs the action. -->
        <button
          type="button"
          tabindex="-1"
          class="which-key-entry flex h-6 w-full items-center gap-2 rounded px-1 text-left text-[13px]"
          data-key={option.key}
          onmousedown={(e) => e.preventDefault()}
          onclick={(e) => press(e.currentTarget, option.key === " " ? "<space>" : option.key)}
        >
          <kbd class="min-w-[22px]">{option.key}</kbd>
          <span class="text-chrome-muted" aria-hidden="true">→</span>
          {#if option.group}
            <span class="font-medium text-chrome-accent">+{option.label}</span>
          {:else}
            <span class={option.ready ? "text-chrome-fg" : "text-chrome-muted"}>{option.label}</span>
          {/if}
          {#if !option.ready}
            <span class="text-[11px] text-chrome-muted">not yet</span>
          {/if}
        </button>
      </li>
    {/each}
  </ul>
  <p class="hint-footer -mx-5 mt-2 justify-center border-chrome-border">
    <KeyHints hints={[["<esc>", "close"], ["<bs>", "back"]]} />
  </p>
</div>

<style>
  .which-key-entry:hover {
    background: var(--hover);
  }
</style>
