<script lang="ts" module>
  /** Settings' sections, in the order the list shows them. */
  export type SettingsSection = "appearance" | "editor" | "preview" | "search" | "keybindings" | "spaces" | "agents" | "notifications" | "insights" | "startup" | "updates" | "help";

  export const SECTIONS: { id: SettingsSection; label: string }[] = [
    { id: "appearance", label: "Appearance" },
    { id: "editor", label: "Editor" },
    { id: "preview", label: "Preview" },
    { id: "search", label: "Search" },
    { id: "keybindings", label: "Keybindings" },
    { id: "spaces", label: "Spaces" },
    { id: "agents", label: "Agents" },
    { id: "notifications", label: "Notifications" },
    { id: "insights", label: "Insights" },
    { id: "startup", label: "Startup" },
    { id: "updates", label: "Updates" },
    { id: "help", label: "Help" },
  ];

  /** The fixed rows: their section, group, label and help text. */
  const FIXED_ROWS = {
    theme: { section: "appearance", group: "Theme", label: "Theme", help: "Colours for the whole app, the editor and the preview. Every theme keeps text at 4.5:1." },
    accents: { section: "appearance", group: "Theme", label: "Mode accents", help: "Each mode's colour, from the theme: the status line block and which-key." },
    font: { section: "appearance", group: "Type", label: "Font", help: "Monospaced font for the editor and code blocks. The preview and the interface use Inter." },
    size: { section: "appearance", group: "Type", label: "Font size", help: "The editor and preview text size, 8 to 48 px." },
    vim: { section: "editor", group: "Editing", label: "Vim keybindings", help: "Normal, insert and visual modes, and the SPC leader." },
    wrap: { section: "editor", group: "Editing", label: "Wrap at a column", help: "Wrap lines at a column instead of the window's width." },
    numbers: { section: "editor", group: "Editing", label: "Line numbers", help: "Relative counts from the cursor line, as in Neovim." },
    frontmatter: { section: "editor", group: "Editing", label: "Show frontmatter", help: "Show a Page's YAML at its top. Off, the header shows type, status, stage, project and priority as pills; zf or the Frontmatter pill shows the YAML." },
    layout: { section: "preview", group: "Preview", label: "Layout", help: "Where the rendered Page sits beside the editor." },
    sync: { section: "preview", group: "Preview", label: "Scroll sync with the editor", help: "The preview follows the editor as you scroll." },
    semantic: { section: "search", group: "Semantic search", label: "Semantic search", help: "Find Pages by meaning as well as by their words: SPC f g, then <c-s>, and Similar pages beside the open Page. Turning it on downloads a small model once; it runs on this Mac." },
    keys: { section: "keybindings", group: "Keys", label: "Keybindings", help: "The leader, leader bindings and global shortcuts: record and reset." },
    agents: { section: "agents", group: "Agents", label: "Agents", help: "Run Claude Code, OpenCode or T3 Code from slate: the default agent, terminal, idle sessions, per-step agent and model, the exact commands, and Connect (MCP, sw skills). Also the language servers hover in a code review asks." },
    commitQuiet: { section: "spaces", group: "History", label: "Commit after a quiet period", help: "slate commits each Space's changed Pages once nothing has changed for this many seconds (at least 5): yours as slate:, Claude's as slate (claude):." },
    notify: { section: "notifications", group: "Notifications", label: "Notify me", help: "A notification from the system when a card or task arrives in Awaiting you, in any Space. Clicking it opens it." },
    runs: { section: "notifications", group: "Notifications", label: "When an agent run finishes", help: "Also when a run slate started ends, or stops." },
    p1: { section: "notifications", group: "Notifications", label: "Priority 1 only", help: "Only cards and tasks with priority 1 notify; the rest wait in TODAY." },
    quiet: { section: "notifications", group: "Quiet hours", label: "Quiet hours", help: "No notifications from the first time up to the second (it may cross midnight). What arrives meanwhile isn't kept for later." },
    insights: { section: "insights", group: "Insights", label: "Insights", help: "Dashboards over your Spaces: work done, cycle time, grill rounds, blocked by reason, stale work, projects. Also SPC t i, or Insights in the palette." },
    weekly: { section: "insights", group: "Insights", label: "Weekly review", help: "Write (or open) this week's review Page from the numbers. Also SPC t w, or TODAY's Weekly review." },
    first: { section: "startup", group: "When slate starts", label: "Open first", help: "The Space a new slate opens." },
    start: { section: "startup", group: "When slate starts", label: "Start in", help: "The mode a fresh window starts in." },
    restore: { section: "startup", group: "When slate starts", label: "Reopen last session's windows and Pages", help: "Each window comes back with its Space, Page and mode." },
    updates: { section: "updates", group: "Updates", label: "Look for a newer slate", help: "When slate starts and once a day, on GitHub. Nothing about you is sent, and nothing is installed until you say so." },
  } satisfies Record<string, { section: SettingsSection; group: string; label: string; help: string }>;
</script>

<script lang="ts">
  // The Settings screen, in the macOS System Settings style: a search field
  // and the sections on the left (`j` `k` move between them), the section's
  // grouped rows on the right, each a label, a line of help and one
  // control. Search shows every row whose label or help matches, across
  // sections. Help is a section too: slate's docs (`help/Help.svelte`).
  // Every change saves straight away through `onsave`; there is no Save
  // button. "Reset to defaults" puts the section back as slate ships it;
  // Done (or <esc>) closes.
  import { tick } from "svelte";
  import {
    SYSTEM_MONOSPACE,
    defaultNotifications,
    type AppMode,
    type NotificationSettings,
    type LineNumbers,
    type McpAccess,
    type PreviewLayout,
    type Settings,
    type SettingsView,
    type SpaceInfo,
    type ThemeId,
  } from "./api";
  import type Help from "./help/Help.svelte";
  import { loadHelp } from "./views";
  import Keybindings from "./Keybindings.svelte";
  import AgentSettings from "./agent/AgentSettings.svelte";
  import PrivateProjects from "./PrivateProjects.svelte";
  import SyncSettings from "./SyncSettings.svelte";
  import UpdateSettings from "./UpdateSettings.svelte";
  import type { Updates } from "./updates.svelte";
  import AgentsIcon from "@lucide/svelte/icons/bot";
  import { MODES } from "./modes";
  import SettingRow from "./SettingRow.svelte";
  import SemanticSetting from "./SemanticSetting.svelte";
  import ModelSetting from "./ModelSetting.svelte";
  import { THEMES } from "./themes";
  import AppearanceIcon from "@lucide/svelte/icons/eye";
  import EditorIcon from "@lucide/svelte/icons/type";
  import PreviewIcon from "@lucide/svelte/icons/file";
  import KeysIcon from "@lucide/svelte/icons/keyboard";
  import SpacesIcon from "@lucide/svelte/icons/folder";
  import StartupIcon from "@lucide/svelte/icons/power";
  import NotificationsIcon from "@lucide/svelte/icons/bell";
  import UpdatesIcon from "@lucide/svelte/icons/download";
  import HelpIcon from "@lucide/svelte/icons/circle-help";
  import SearchIcon from "@lucide/svelte/icons/search";
  import InsightsIcon from "@lucide/svelte/icons/chart-column";
  import { keysHere } from "./platform";

  const ICONS = {
    appearance: AppearanceIcon,
    editor: EditorIcon,
    preview: PreviewIcon,
    search: SearchIcon,
    keybindings: KeysIcon,
    spaces: SpacesIcon,
    agents: AgentsIcon,
    notifications: NotificationsIcon,
    insights: InsightsIcon,
    startup: StartupIcon,
    updates: UpdatesIcon,
    help: HelpIcon,
  } as const;

  interface Props {
    view: SettingsView;
    /** The configured Spaces, for the startup Space and MCP access. */
    spaces: SpaceInfo[];
    onsave: (settings: Settings) => void;
    /** Saves new keys; resolves to the core's refusal, or null once saved. */
    onsavekeys?: (keys: Settings["keys"]) => Promise<string | null>;
    /** Sets what `slate mcp` may do in a Space (saved in the Spaces config). */
    onmcp: (space: string, access: McpAccess) => void;
    /** Takes the Spaces as they are after Settings added one (a clone). */
    onspaces?: (spaces: SpaceInfo[]) => void;
    onclose: () => void;
    /** The section shown first. */
    section?: SettingsSection;
    /** The Help topic shown first, when `section` is Help. */
    topic?: string;
    /** Told the section shown, as it changes (for the window's title). */
    onsection?: (section: SettingsSection) => void;
    /** Runs a registry action (Insights' Open and Weekly review), closing Settings. */
    onrun?: (id: string) => void;
    /** Shows an error as a toast. */
    report: (error: string) => void;
    /** Shows a notice as a toast (Agents' Reinstall done). */
    notice?: (text: string) => void;
    /** The window's Space (Agents' Projects list). */
    space?: string | null;
    /** A newer slate and how to get it (the window's). */
    updates?: Updates;
    /** A project was made private, or shared again. */
    onprivate?: () => void;
  }

  let { view, spaces, onsave, onsavekeys, onmcp, onspaces, onclose, section: initial, topic, onsection, onrun, report, notice = () => {}, space = null, updates, onprivate }: Props = $props();

  let section = $state<SettingsSection>("appearance");
  let query = $state("");
  let nav = $state<HTMLElement>();
  let help = $state<ReturnType<typeof Help>>();

  // Help loads the first time its section shows (`views.ts`); a failed load is a toast.
  $effect(() => {
    if (section === "help") loadHelp().catch((e: unknown) => report(`Help didn't load: ${e instanceof Error ? e.message : String(e)}`));
  });

  // The section asked for when it opens (and when asked for again).
  $effect.pre(() => {
    if (initial) section = initial;
  });

  /** Opens section `next` (and, for Help, topic `topicId`). */
  export async function show(next: SettingsSection, topicId?: string) {
    section = next;
    onsection?.(next);
    query = "";
    if (next === "help") await loadHelp().catch(() => {});
    await tick();
    if (topicId) void help?.open(topicId);
  }

  /** Focuses the open section in the list, so the keys work. */
  export function focus() {
    nav?.querySelector<HTMLElement>("[aria-current=page]")?.focus();
  }

  const defaultSpace = $derived(spaces.find((sp) => sp.default)?.name ?? "");
  const s = $derived(view.settings);
  const column = $derived(s.editor.line_width === "full" ? 100 : s.editor.line_width);

  function save(change: (next: Settings) => void) {
    const next = $state.snapshot(s) as Settings;
    change(next);
    onsave(next);
  }

  function fontLabel(font: string): string {
    return font === SYSTEM_MONOSPACE ? "system monospace" : font;
  }

  function clamp(value: number, min: number, max: number, fallback: number): number {
    return Number.isFinite(value) ? Math.min(max, Math.max(min, Math.round(value))) : fallback;
  }

  type Row = { section: SettingsSection; group: string; label: string; help: string };
  const R: Record<keyof typeof FIXED_ROWS, Row> = FIXED_ROWS;
  const MCP_GROUP = "Claude's access (MCP)";
  const AUTO_GROUP = "Auto-commit";
  const SYNC_GROUP = "Sync";
  const AUTO_SYNC_HELP =
    "Pull (fast-forward only) and push by itself: after slate commits, at start and every few minutes. The whole branch is pushed, so in a Space inside a code repository its other commits go too.";
  const PRIVATE_GROUP = "Private projects";
  const NOTIFY_GROUP = "Spaces that notify";
  /** Every row, the Spaces' too, for the section list and search. */
  const rows = $derived<Row[]>([
    ...Object.values(R),
    ...spaces.map((sp) => ({ section: "spaces" as const, group: MCP_GROUP, label: sp.name, help: sp.path })),
    ...spaces.map((sp) => ({ section: "spaces" as const, group: AUTO_GROUP, label: `Auto-commit ${sp.name}`, help: "Keep this Space's history in git without thinking about it." })),
    ...spaces.map((sp) => ({ section: "spaces" as const, group: SYNC_GROUP, label: `Auto-sync ${sp.name}`, help: AUTO_SYNC_HELP })),
    ...spaces.map((sp) => ({ section: "spaces" as const, group: SYNC_GROUP, label: `Sync ${sp.name}`, help: "This Space's remote: its URL, Test, Set and Sync now, or a server of your own." })),
    { section: "spaces" as const, group: SYNC_GROUP, label: "Clone a Space from a remote", help: "Clone a remote into a folder and add it as a Space." },
    ...(space ? [{ section: "spaces" as const, group: PRIVATE_GROUP, label: `Private projects in ${space}`, help: "Projects kept on this computer, out of what the Space syncs." }] : []),
    ...spaces.map((sp) => ({ section: "notifications" as const, group: NOTIFY_GROUP, label: sp.name, help: `Notifications from ${sp.name}` })),
  ]);
  const history = $derived(s.history ?? { quiet_seconds: 60, off: [], auto_sync_spaces: [] });
  /** Turns auto-commit on or off for one Space (`[history] off`). */
  function autoCommit(name: string, on: boolean) {
    save((n) => {
      const h = (n.history ??= { quiet_seconds: 60, off: [], auto_sync_spaces: [] });
      h.off = on ? h.off.filter((x) => x !== name) : [...h.off.filter((x) => x !== name), name];
    });
  }
  /** Turns auto-sync on or off for one Space (`[history] auto_sync_spaces`). */
  function autoSync(name: string, on: boolean) {
    save((n) => {
      const h = (n.history ??= { quiet_seconds: 60, off: [], auto_sync_spaces: [] });
      const others = h.auto_sync_spaces.filter((x) => x !== name);
      h.auto_sync_spaces = on ? [...others, name] : others;
    });
  }
  const notifications = $derived<NotificationSettings>(s.notifications ?? defaultNotifications());

  /** Changes `[notifications]` and saves. */
  function saveNotify(change: (n: NotificationSettings) => void) {
    save((next) => {
      next.notifications ??= defaultNotifications();
      change(next.notifications);
    });
  }

  const words = $derived(query.toLowerCase().split(/\s+/).filter(Boolean));
  const matches = (r: Row) => {
    const text = `${r.label} ${r.help} ${r.group} ${r.section}`.toLowerCase();
    return words.every((w) => text.includes(w));
  };
  /** Whether `row` shows: in the open section, or matching the search. */
  const shown = (row: Row | undefined) => !!row && (words.length ? matches(row) : row.section === section);
  const groupShown = (group: string) => rows.some((r) => r.group === group && shown(r));
  const hits = $derived(words.length ? rows.filter(matches).length : -1);
  const sectionLabel = $derived(SECTIONS.find((x) => x.id === section)?.label ?? "");
  const spaceRow = (name: string) => rows.find((r) => r.section === "spaces" && r.label === name);
  const notifyRow = (name: string) => rows.find((r) => r.group === NOTIFY_GROUP && r.label === name);

  /** Puts the open section back as slate ships it. */
  async function reset() {
    const d = view.defaults;
    if (section === "keybindings") {
      const keys = $state.snapshot(view.default_keys) as Settings["keys"];
      if (onsavekeys) await onsavekeys(keys);
      else save((n) => (n.keys = keys));
    } else if (section === "appearance" || section === "editor" || section === "preview" || section === "startup" || section === "agents" || section === "notifications") {
      const part = section;
      save((n) => {
        Object.assign(n, { [part]: $state.snapshot(d[part]) });
        // Code reviews are in that section too, but for how the last one was read.
        if (part === "agents" && n.code_review) {
          const { view, last_style } = n.code_review;
          n.code_review = { view, last_style };
        }
      });
    }
  }
  const resettable = $derived(["appearance", "editor", "preview", "startup", "keybindings", "agents", "notifications"].includes(section) && !words.length);

  function navKey(e: KeyboardEvent) {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const step = e.key === "j" || e.key === "ArrowDown" ? 1 : e.key === "k" || e.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const i = SECTIONS.findIndex((x) => x.id === section);
    const next = SECTIONS[Math.max(0, Math.min(SECTIONS.length - 1, i + step))];
    void show(next.id).then(() => nav?.querySelector<HTMLElement>(`[data-section=${next.id}]`)?.focus());
  }

  function rootKey(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    const target = e.target as HTMLElement;
    if (e.key === "Escape") {
      e.preventDefault();
      if (query) query = "";
      else onclose();
      return;
    }
    if (section === "help" && !target.closest("input, select, textarea") && help?.key(e)) e.preventDefault();
  }

  const select = "field min-w-48";
</script>

{#snippet glyph(Icon: (typeof ICONS)[SettingsSection])}
  <Icon size={14} strokeWidth={1.5} aria-hidden="true" />
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section aria-labelledby="settings-title" class="flex h-full min-h-0" onkeydown={rootKey}>
  <div class="sidebar flex w-[220px] shrink-0 flex-col gap-3 border-r border-chrome-border p-2.5">
    <h1 id="settings-title" class="sr-only">Settings</h1>
    <label class="relative block">
      <span class="sr-only">Search settings</span>
      <SearchIcon size={14} strokeWidth={1.5} class="pointer-events-none absolute top-[7px] left-2.5 text-chrome-muted" aria-hidden="true" />
      <input class="field w-full pl-8" type="search" placeholder="Search" aria-label="Search settings" bind:value={query} />
    </label>
    <nav aria-label="Settings sections" bind:this={nav}>
      <ul class="space-y-px">
        {#each SECTIONS as x (x.id)}
          {#if x.id === "help"}<li class="mx-2 my-2 border-t border-chrome-border" aria-hidden="true"></li>{/if}
          <li>
            <button
              class={[
                "settings-nav-row group flex h-8 w-full items-center gap-2.5 rounded-md px-2 text-left hover:bg-chrome-hover",
                x.id === section && !words.length ? "bg-chrome-selected font-medium" : "",
              ]}
              data-section={x.id}
              aria-current={x.id === section && !words.length ? "page" : undefined}
              onclick={() => void show(x.id)}
              onkeydown={navKey}
            >
              <span class="flex h-[22px] w-[22px] items-center justify-center rounded-[5px] bg-surface-2 text-chrome-muted">{@render glyph(ICONS[x.id])}</span>
              {x.label}
            </button>
          </li>
        {/each}
      </ul>
    </nav>
  </div>

  <div class="flex min-w-0 flex-1 flex-col">
    {#if section === "help" && !words.length}
      <header class="flex h-12 shrink-0 items-center border-b border-chrome-border px-6">
        <h2 class="pane-title">Help</h2>
        <span class="ml-auto flex items-center gap-2 text-[11px] text-chrome-muted"><kbd>/</kbd> search <kbd>[</kbd> <kbd>]</kbd> topics <kbd>&lt;esc&gt;</kbd> close</span>
      </header>
      <!-- Help loads the first time it opens (`views.ts`). -->
      {#await loadHelp() then HelpView}<HelpView bind:this={help} {topic} />{/await}
    {:else}
      <header class="flex h-12 shrink-0 items-center border-b border-chrome-border px-6">
        <h2 class="pane-title">{words.length ? `Search: ${query.trim()}` : sectionLabel}</h2>
      </header>
      <div class="min-h-0 flex-1 overflow-y-auto px-6 py-4">
        <div class="max-w-[720px] space-y-6">
          {#if hits === 0}
            <p class="empty-state">No setting matches "{query.trim()}". Help has its own search.</p>
          {/if}

          {#if groupShown("Theme")}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">Theme</legend>
              <div class="panel">
                {#if shown(R.theme)}
                  <SettingRow label={R.theme.label} help={R.theme.help} for="setting-theme">
                    <select
                      id="setting-theme"
                      class={select}
                      value={s.appearance.theme}
                      onchange={(e) => save((n) => (n.appearance.theme = e.currentTarget.value as ThemeId))}
                    >
                      {#each THEMES as theme (theme.id)}
                        <option value={theme.id}>{theme.label}</option>
                      {/each}
                    </select>
                  </SettingRow>
                {/if}
                {#if shown(R.accents)}
                  <SettingRow label={R.accents.label} help={R.accents.help}>
                    <span class="flex flex-wrap items-center gap-3 text-xs text-chrome-muted" data-testid="mode-accents">
                      {#each MODES.filter((m) => m.tab) as m (m.id)}
                        <span class="flex items-center gap-1.5" data-mode={m.id}>
                          <span class="h-2.5 w-2.5 rounded-[3px]" style:background={`var(--modes-${m.id})`} aria-hidden="true"></span>{m.label[0] + m.label.slice(1).toLowerCase()}
                        </span>
                      {/each}
                      <!-- INSIGHTS has a colour but no tab: set apart, so the four tabs read as the modes. -->
                      {#each MODES.filter((m) => !m.tab) as m (m.id)}
                        <span class="flex items-center gap-1.5 border-l border-chrome-border pl-3" data-testid="accent-{m.id}">
                          <span class="h-2.5 w-2.5 rounded-[3px]" style:background={`var(--modes-${m.id})`} aria-hidden="true"></span>{m.label[0] + m.label.slice(1).toLowerCase()} (no tab)
                        </span>
                      {/each}
                    </span>
                  </SettingRow>
                {/if}
              </div>
            </fieldset>
          {/if}

          {#if groupShown("Type")}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">Type</legend>
              <div class="panel">
                {#if shown(R.font)}
                  <SettingRow label={R.font.label} help={R.font.help} for="setting-font">
                    <select
                      id="setting-font"
                      class="{select} max-w-64"
                      value={s.appearance.font_family ?? ""}
                      onchange={(e) => save((n) => (n.appearance.font_family = e.currentTarget.value || null))}
                    >
                      <option value="">Default ({fontLabel(view.default_font)})</option>
                      <option value={SYSTEM_MONOSPACE}>System monospace</option>
                      {#each view.fonts as font (font)}
                        <option value={font}>{font}</option>
                      {/each}
                    </select>
                  </SettingRow>
                {/if}
                {#if shown(R.size)}
                  <SettingRow label={R.size.label} help={R.size.help} for="setting-font-size">
                    <!-- A stepper: - and + a pixel at a time; the number can be typed too. -->
                    <span class="stepper">
                      <button
                        type="button"
                        aria-label="Smaller font"
                        disabled={s.appearance.font_size <= 8}
                        onclick={() => save((n) => (n.appearance.font_size = clamp(s.appearance.font_size - 1, 8, 48, 14)))}
                        >−</button
                      >
                      <input
                        id="setting-font-size"
                        class="stepper-value"
                        type="number"
                        min="8"
                        max="48"
                        value={s.appearance.font_size}
                        onchange={(e) =>
                          save((n) => (n.appearance.font_size = clamp(e.currentTarget.valueAsNumber, 8, 48, 14)))}
                      />
                      <span class="stepper-unit" aria-hidden="true">px</span>
                      <button
                        type="button"
                        aria-label="Larger font"
                        disabled={s.appearance.font_size >= 48}
                        onclick={() => save((n) => (n.appearance.font_size = clamp(s.appearance.font_size + 1, 8, 48, 14)))}
                        >+</button
                      >
                    </span>
                  </SettingRow>
                {/if}
              </div>
            </fieldset>
          {/if}

          {#if groupShown("Editing")}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">Editing</legend>
              <div class="panel">
                {#if shown(R.vim)}
                  <SettingRow label={R.vim.label} help={R.vim.help} for="setting-vim">
                    <input
                      id="setting-vim"
                      class="toggle"
                      type="checkbox"
                      checked={s.editor.vim}
                      onchange={(e) => save((n) => (n.editor.vim = e.currentTarget.checked))}
                    />
                  </SettingRow>
                {/if}
                {#if shown(R.wrap)}
                  <SettingRow label={R.wrap.label} help={R.wrap.help} for="wrap-at-column">
                    <input
                      id="wrap-at-column"
                      class="toggle"
                      type="checkbox"
                      checked={s.editor.line_width !== "full"}
                      onchange={(e) => save((n) => (n.editor.line_width = e.currentTarget.checked ? column : "full"))}
                    />
                    <input
                      class="field w-20"
                      type="number"
                      aria-label="Wrap column"
                      min="40"
                      max="240"
                      value={column}
                      disabled={s.editor.line_width === "full"}
                      onchange={(e) =>
                        save((n) => (n.editor.line_width = clamp(e.currentTarget.valueAsNumber, 40, 240, 100)))}
                    />
                  </SettingRow>
                {/if}
                {#if shown(R.numbers)}
                  <SettingRow label={R.numbers.label} help={R.numbers.help} for="setting-line-numbers">
                    <select
                      id="setting-line-numbers"
                      class={select}
                      value={s.editor.line_numbers}
                      onchange={(e) => save((n) => (n.editor.line_numbers = e.currentTarget.value as LineNumbers))}
                    >
                      <option value="relative">Relative</option>
                      <option value="absolute">Absolute</option>
                      <option value="off">Off</option>
                    </select>
                  </SettingRow>
                {/if}
                {#if shown(R.frontmatter)}
                  <SettingRow label={R.frontmatter.label} help={R.frontmatter.help} for="setting-frontmatter">
                    <input
                      id="setting-frontmatter"
                      class="toggle"
                      type="checkbox"
                      checked={s.editor.show_frontmatter}
                      onchange={(e) => save((n) => (n.editor.show_frontmatter = e.currentTarget.checked))}
                    />
                  </SettingRow>
                {/if}
              </div>
            </fieldset>
          {/if}

          {#if groupShown("Preview")}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">Preview</legend>
              <div class="panel">
                {#if shown(R.layout)}
                  <SettingRow label={R.layout.label} help={R.layout.help} for="setting-layout">
                    <select
                      id="setting-layout"
                      class={select}
                      value={s.preview.layout}
                      onchange={(e) => save((n) => (n.preview.layout = e.currentTarget.value as PreviewLayout))}
                    >
                      <option value="side-by-side">Side by side</option>
                      <option value="hidden">Hidden</option>
                      <option value="preview-only">Preview only</option>
                    </select>
                  </SettingRow>
                {/if}
                {#if shown(R.sync)}
                  <SettingRow label={R.sync.label} help={R.sync.help} for="setting-scroll-sync">
                    <input
                      id="setting-scroll-sync"
                      class="toggle"
                      type="checkbox"
                      checked={s.preview.scroll_sync}
                      onchange={(e) => save((n) => (n.preview.scroll_sync = e.currentTarget.checked))}
                    />
                  </SettingRow>
                {/if}
              </div>
            </fieldset>
          {/if}

          {#if groupShown(R.semantic.group)}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">{R.semantic.group}</legend>
              <div class="panel">
                {#if shown(R.semantic)}
                  <SemanticSetting label={R.semantic.label} help={R.semantic.help} />
                  <ModelSetting
                    label="Embedding model"
                    help="Which model turns Pages into vectors for meaning search."
                    model={s.semantic?.model ?? ""}
                    onchange={(m) =>
                      save((n) => (n.semantic = { enabled: n.semantic?.enabled ?? false, model: m }))}
                    {notice}
                  />
                {/if}
              </div>
            </fieldset>
          {/if}

          {#if shown(R.keys)}
            <Keybindings
              keys={s.keys}
              defaults={view.default_keys}
              actions={view.leader_actions}
              reserved={view.reserved_shortcuts}
              onsave={async (keys) => {
                if (onsavekeys) return onsavekeys(keys);
                save((n) => (n.keys = keys));
                return null;
              }}
            />
          {/if}

          {#if shown(R.agents)}
            <AgentSettings settings={s} defaults={view.defaults.agents!} {onsave} {report} {notice} {space} />
          {/if}

          {#if groupShown(MCP_GROUP) || (section === "spaces" && !words.length)}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">{MCP_GROUP}</legend>
              <p class="mb-2 text-xs text-chrome-muted">What <code>slate mcp</code> may do in each Space. Read-only refuses every write.</p>
              <div class="panel">
                {#each spaces as space (space.name)}
                  {#if shown(spaceRow(space.name))}
                    <SettingRow label={space.name} help={space.path}>
                      <select
                        class={select}
                        aria-label="MCP access for {space.name}"
                        value={space.mcp}
                        onchange={(e) => onmcp(space.name, e.currentTarget.value as McpAccess)}
                      >
                        <option value="read-write">Read-write</option>
                        <option value="read-only">Read-only</option>
                      </select>
                    </SettingRow>
                  {/if}
                {:else}
                  <p class="px-4 py-3 text-chrome-muted">No Spaces yet: {keysHere("⌘⇧O")} adds one.</p>
                {/each}
              </div>
            </fieldset>
          {/if}

          {#if groupShown(R.commitQuiet.group) || groupShown(AUTO_GROUP)}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">History</legend>
              <div class="panel">
                {#if shown(R.commitQuiet)}
                  <SettingRow label={R.commitQuiet.label} help={R.commitQuiet.help} for="setting-commit-quiet">
                    <input
                      id="setting-commit-quiet"
                      class="field w-20"
                      type="number"
                      min="5"
                      max="3600"
                      value={history.quiet_seconds}
                      onchange={(e) =>
                        save((n) => (n.history = { ...history, quiet_seconds: clamp(e.currentTarget.valueAsNumber, 5, 3600, 60) }))}
                    />
                  </SettingRow>
                {/if}
                {#each spaces as space (space.name)}
                  {#if shown(rows.find((r) => r.group === AUTO_GROUP && r.label === `Auto-commit ${space.name}`))}
                    <SettingRow label={`Auto-commit ${space.name}`} help="Keep its history in git without thinking about it." for={`auto-commit-${space.name}`}>
                      <input
                        id={`auto-commit-${space.name}`}
                        class="toggle"
                        type="checkbox"
                        checked={!history.off.includes(space.name)}
                        onchange={(e) => autoCommit(space.name, e.currentTarget.checked)}
                      />
                    </SettingRow>
                  {/if}
                {/each}
              </div>
            </fieldset>
          {/if}

          {#if groupShown(SYNC_GROUP)}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">{SYNC_GROUP}</legend>
              <div class="panel">
                <SyncSettings {spaces} {report} {notice} {onspaces} onautosync={(name) => autoSync(name, true)} />
                {#each spaces as space (space.name)}
                  {#if shown(rows.find((r) => r.group === SYNC_GROUP && r.label === `Auto-sync ${space.name}`))}
                    <SettingRow label={`Auto-sync ${space.name}`} help={AUTO_SYNC_HELP} for={`auto-sync-${space.name}`}>
                      <input
                        id={`auto-sync-${space.name}`}
                        class="toggle"
                        type="checkbox"
                        checked={history.auto_sync_spaces.includes(space.name)}
                        onchange={(e) => autoSync(space.name, e.currentTarget.checked)}
                      />
                    </SettingRow>
                  {/if}
                {/each}
              </div>
            </fieldset>
          {/if}

          {#if space && groupShown(PRIVATE_GROUP)}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">{PRIVATE_GROUP} in {space}</legend>
              <div class="panel"><PrivateProjects {space} {report} {notice} onchange={onprivate} /></div>
            </fieldset>
          {/if}

          {#if groupShown(R.notify.group)}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">{R.notify.group}</legend>
              <div class="panel">
                {#if shown(R.notify)}
                  <SettingRow label={R.notify.label} help={R.notify.help} for="setting-notify">
                    <input
                      id="setting-notify"
                      class="toggle"
                      type="checkbox"
                      checked={notifications.enabled}
                      onchange={(e) => saveNotify((n) => (n.enabled = e.currentTarget.checked))}
                    />
                  </SettingRow>
                {/if}
                {#if shown(R.runs)}
                  <SettingRow label={R.runs.label} help={R.runs.help} for="setting-notify-runs">
                    <input
                      id="setting-notify-runs"
                      class="toggle"
                      type="checkbox"
                      disabled={!notifications.enabled}
                      checked={notifications.agent_runs}
                      onchange={(e) => saveNotify((n) => (n.agent_runs = e.currentTarget.checked))}
                    />
                  </SettingRow>
                {/if}
                {#if shown(R.p1)}
                  <SettingRow label={R.p1.label} help={R.p1.help} for="setting-notify-p1">
                    <input
                      id="setting-notify-p1"
                      class="toggle"
                      type="checkbox"
                      disabled={!notifications.enabled}
                      checked={notifications.priority_one_only}
                      onchange={(e) => saveNotify((n) => (n.priority_one_only = e.currentTarget.checked))}
                    />
                  </SettingRow>
                {/if}
              </div>
            </fieldset>
          {/if}

          {#if groupShown(R.quiet.group)}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">{R.quiet.group}</legend>
              <div class="panel">
                {#if shown(R.quiet)}
                  <SettingRow label={R.quiet.label} help={R.quiet.help} for="setting-quiet">
                    <input
                      class="field"
                      type="time"
                      aria-label="Quiet from"
                      disabled={!notifications.enabled || !notifications.quiet_hours}
                      value={notifications.quiet_from}
                      onchange={(e) => e.currentTarget.value && saveNotify((n) => (n.quiet_from = e.currentTarget.value))}
                    />
                    <span class="text-xs text-chrome-muted">to</span>
                    <input
                      class="field"
                      type="time"
                      aria-label="Quiet to"
                      disabled={!notifications.enabled || !notifications.quiet_hours}
                      value={notifications.quiet_to}
                      onchange={(e) => e.currentTarget.value && saveNotify((n) => (n.quiet_to = e.currentTarget.value))}
                    />
                    <input
                      id="setting-quiet"
                      class="toggle"
                      type="checkbox"
                      disabled={!notifications.enabled}
                      checked={notifications.quiet_hours}
                      onchange={(e) => saveNotify((n) => (n.quiet_hours = e.currentTarget.checked))}
                    />
                  </SettingRow>
                {/if}
              </div>
            </fieldset>
          {/if}

          {#if groupShown(NOTIFY_GROUP) || (section === "notifications" && !words.length)}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">{NOTIFY_GROUP}</legend>
              <div class="panel">
                {#each spaces as space (space.name)}
                  {#if shown(notifyRow(space.name))}
                    <SettingRow label={space.name} help={space.path} for="setting-notify-{space.name}">
                      <input
                        id="setting-notify-{space.name}"
                        class="toggle"
                        type="checkbox"
                        disabled={!notifications.enabled}
                        checked={!notifications.muted_spaces.includes(space.name)}
                        onchange={(e) => {
                          const on = e.currentTarget.checked;
                          saveNotify((n) => {
                            n.muted_spaces = n.muted_spaces.filter((m) => m !== space.name);
                            if (!on) n.muted_spaces.push(space.name);
                          });
                        }}
                      />
                    </SettingRow>
                  {/if}
                {:else}
                  <p class="px-4 py-3 text-chrome-muted">No Spaces yet: {keysHere("⌘⇧O")} adds one.</p>
                {/each}
              </div>
            </fieldset>
          {/if}

          {#if groupShown(R.insights.group)}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">{R.insights.group}</legend>
              <div class="panel">
                {#if shown(R.insights)}
                  <SettingRow label={R.insights.label} help={R.insights.help}>
                    <button class="btn btn-secondary" data-action="mode-insights" onclick={() => onrun?.("mode-insights")}>Open Insights</button>
                  </SettingRow>
                {/if}
                {#if shown(R.weekly)}
                  <SettingRow label={R.weekly.label} help={R.weekly.help}>
                    <button class="btn btn-secondary" data-action="weekly-review" onclick={() => onrun?.("weekly-review")}>Write the weekly review</button>
                  </SettingRow>
                {/if}
              </div>
            </fieldset>
          {/if}

          {#if groupShown(R.first.group)}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">{R.first.group}</legend>
              <div class="panel">
                {#if shown(R.first)}
                  <SettingRow label={R.first.label} help={R.first.help} for="setting-open-first">
                    <select
                      id="setting-open-first"
                      class={select}
                      value={s.startup.space ?? ""}
                      onchange={(e) => save((n) => (n.startup.space = e.currentTarget.value || null))}
                    >
                      <option value="">The default Space ({defaultSpace})</option>
                      {#each spaces as space (space.name)}
                        <option value={space.name}>{space.name}</option>
                      {/each}
                    </select>
                  </SettingRow>
                {/if}
                {#if shown(R.start)}
                  <SettingRow label={R.start.label} help={R.start.help} for="setting-start-in">
                    <select
                      id="setting-start-in"
                      class={select}
                      value={s.startup.mode ?? "today"}
                      onchange={(e) => save((n) => (n.startup.mode = e.currentTarget.value as AppMode))}
                    >
                      {#each MODES as m (m.id)}
                        <option value={m.id}>{m.label}</option>
                      {/each}
                    </select>
                  </SettingRow>
                {/if}
                {#if shown(R.restore)}
                  <SettingRow label={R.restore.label} help={R.restore.help} for="setting-restore">
                    <input
                      id="setting-restore"
                      class="toggle"
                      type="checkbox"
                      checked={s.startup.restore_session}
                      onchange={(e) => save((n) => (n.startup.restore_session = e.currentTarget.checked))}
                    />
                  </SettingRow>
                {/if}
              </div>
            </fieldset>
          {/if}

          {#if updates && shown(R.updates)}
            <fieldset>
              <legend class="mb-2 text-[13px] font-semibold">{R.updates.group}</legend>
              <div class="panel">
                <UpdateSettings
                  {updates}
                  label={R.updates.label}
                  help={R.updates.help}
                  check={s.updates?.check ?? true}
                  oncheck={(on) => save((n) => (n.updates = { install_without_app: true, ...n.updates, check: on }))}
                />
              </div>
            </fieldset>
          {/if}
        </div>
      </div>
    {/if}

    {#if section !== "help" || words.length}
    <footer class="flex min-h-14 shrink-0 flex-wrap items-center gap-2 border-t border-chrome-border px-6 py-2">
      <span class="text-xs text-chrome-muted">Saved as you change it, to <code>~/.config/slate/config.toml</code></span>
      {#if resettable}
        <button class="btn btn-secondary ml-auto" onclick={() => void reset()}>Reset to defaults</button>
      {/if}
      <button class={["btn btn-primary", !resettable && "ml-auto"]} onclick={onclose}>Done <kbd aria-hidden="true">&lt;esc&gt;</kbd></button>
    </footer>
    {/if}
  </div>
</section>
