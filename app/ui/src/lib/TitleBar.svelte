<script lang="ts">
  // The window's title bar (38px, macOS overlay style): the traffic lights
  // sit in its first 78px (drawn by macOS), then the mode tabs ("1 Write" …
  // "5 Today", the active one underlined in its mode colour), and on the
  // right the Space (⌘⇧O switches) and Settings. Settings and Help replace
  // the whole window, so they get their own centred title here instead of
  // the tabs. The bar drags the window (`data-tauri-drag-region`).
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import type { AppMode } from "./api";
  import { MODES } from "./modes";

  interface Props {
    mode: AppMode;
    space: string | null;
    /** A screen replacing the whole window (Settings, Help): its title, shown instead of the tabs. */
    screen?: string | null;
    /** The key that closes that screen, shown on the right. */
    screenKey?: string;
    onmode: (mode: AppMode) => void;
    onswitchspace: () => void;
    onsettings: () => void;
  }

  let { mode, space, screen = null, screenKey = "esc", onmode, onswitchspace, onsettings }: Props = $props();

  const title = (label: string) => label.charAt(0) + label.slice(1).toLowerCase();
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="w-[78px] shrink-0" data-tauri-drag-region aria-hidden="true"></div>
  {#if screen}
    <h1 class="pointer-events-none absolute inset-x-0 text-center text-[13px] font-semibold" data-tauri-drag-region>{screen}</h1>
    <span class="ml-auto"><kbd>{screenKey}</kbd></span>
  {:else}
    <div role="tablist" aria-label="Modes" class="flex h-full items-stretch">
      {#each MODES as m, i (m.id)}
        <button
          role="tab"
          aria-selected={m.id === mode}
          tabindex="-1"
          class="mode-tab"
          style:--tab-colour="var(--modes-{m.id})"
          title="{title(m.label)} (SPC {i + 1})"
          onclick={() => onmode(m.id)}
        >
          <span class="mode-tab-key">{i + 1}</span>{title(m.label)}
        </button>
      {/each}
    </div>
    <div class="ml-auto flex items-center gap-2" data-tauri-drag-region>
      <button class="titlebar-space" aria-label="Switch Space (⌘⇧O): {space ?? ''}" title="Switch Space (⌘⇧O)" onclick={onswitchspace}>{space ?? ""}</button>
      <kbd>SPC 1-5</kbd>
      <button class="titlebar-icon" aria-label="Settings" title="Settings (⌘,)" onclick={onsettings}>
        <SettingsIcon size={14} strokeWidth={1.5} />
      </button>
    </div>
  {/if}
</header>
