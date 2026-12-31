<script lang="ts">
  // The window's title bar (38px): on macOS the traffic lights sit in its
  // first 78px (drawn by macOS over it; Linux and Windows draw their own bar
  // above), then the mode tabs ("1 Write" …
  // "4 Today"; INSIGHTS has no tab), the active one underlined in its mode colour), and on the
  // right Find (the pickers' menu), the Space (⌘⇧O switches), Help and
  // Settings; each tab and button runs its action. Settings and Help replace
  // the whole window, so they get their own centred title here instead of
  // the tabs. The bar drags the window (`data-tauri-drag-region`).
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import SearchIcon from "@lucide/svelte/icons/search";
  import HelpIcon from "@lucide/svelte/icons/circle-help";
  import type { AppMode } from "./api";
  import { MODE_TABS } from "./modes";
  import { keysHere, os } from "./platform";

  interface Props {
    mode: AppMode;
    space: string | null;
    /** A screen replacing the whole window (Settings, Help): its title, shown instead of the tabs. */
    screen?: string | null;
    /** The key that closes that screen, shown on the right. */
    screenKey?: string;
    /** Runs a registry action (a mode tab's `mode-*`, Help). */
    onaction: (id: string) => void;
    /** Opens the Find menu under the button. */
    onfind: (button: HTMLElement) => void;
    onswitchspace: () => void;
    onsettings: () => void;
  }

  let { mode, space, screen = null, screenKey = "<esc>", onaction, onfind, onswitchspace, onsettings }: Props = $props();

  /** Leader actions a mode tab is the click place of too (`SPC b` is the Board, BOARD's view). */
  const ALSO: Record<string, string> = { "mode-plan": "board", "mode-today": "today" };
  const title = (label: string) => label.charAt(0) + label.slice(1).toLowerCase();
</script>

<header class="titlebar" data-tauri-drag-region>
  {#if os() === "mac"}<div class="w-[78px] shrink-0" data-testid="traffic-lights" data-tauri-drag-region aria-hidden="true"></div>{/if}
  {#if screen}
    <h1 class="pointer-events-none absolute inset-x-0 text-center text-[13px] font-semibold" data-tauri-drag-region>{screen}</h1>
    <span class="ml-auto"><kbd>{screenKey}</kbd></span>
  {:else}
    <div role="tablist" aria-label="Modes" class="flex h-full items-stretch">
      {#each MODE_TABS as m, i (m.id)}
        <button
          role="tab"
          aria-selected={m.id === mode}
          tabindex="-1"
          class="mode-tab"
          style:--tab-colour="var(--modes-{m.id})"
          title="{title(m.label)} (SPC {i + 1})"
          data-action={ALSO[m.action] ? `${m.action} ${ALSO[m.action]}` : m.action}
          onclick={() => onaction(m.action)}
        >
          <span class="mode-tab-key">{i + 1}</span>{title(m.label)}
        </button>
      {/each}
    </div>
    <div class="ml-auto flex items-center gap-2" data-tauri-drag-region>
      <button class="titlebar-icon" aria-label="Find" aria-haspopup="menu" title="Find Pages, search, recent, commands (SPC f …)" onclick={(e) => onfind(e.currentTarget)}>
        <SearchIcon size={14} strokeWidth={1.5} />
      </button>
      <button class="titlebar-space" data-action="switch-space" aria-label="Switch Space ({keysHere('⌘⇧O')}): {space ?? ''}" title="Switch Space ({keysHere('⌘⇧O')})" onclick={onswitchspace}>{space ?? ""}</button>
      <kbd>SPC 1-4</kbd>
      <button class="titlebar-icon" data-action="help help-f1 help-key" aria-label="Help" title="Help (SPC ?, F1)" onclick={() => onaction("help")}>
        <HelpIcon size={14} strokeWidth={1.5} />
      </button>
      <button class="titlebar-icon" data-action="toggle-settings settings" aria-label="Settings" title="Settings ({keysHere('⌘,')})" onclick={onsettings}>
        <SettingsIcon size={14} strokeWidth={1.5} />
      </button>
    </div>
  {/if}
</header>
