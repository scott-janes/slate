<script lang="ts">
  // The Settings screen. Every change saves straight away through
  // `onsave`; there is no Save button.
  import {
    SYSTEM_MONOSPACE,
    type AppMode,
    type LineNumbers,
    type McpAccess,
    type PreviewLayout,
    type Settings,
    type SettingsView,
    type SpaceInfo,
    type ThemeId,
  } from "./api";
  import Keybindings from "./Keybindings.svelte";
  import { MODES } from "./modes";
  import { THEMES } from "./themes";

  interface Props {
    view: SettingsView;
    /** The configured Spaces, for the startup Space and MCP access. */
    spaces: SpaceInfo[];
    onsave: (settings: Settings) => void;
    /** Saves new keys; resolves to the core's refusal, or null once saved. */
    onsavekeys?: (keys: Settings["keys"]) => Promise<string | null>;
    /** Sets what `slate mcp` may do in a Space (saved in the Spaces config). */
    onmcp: (space: string, access: McpAccess) => void;
    onclose: () => void;
  }

  let { view, spaces, onsave, onsavekeys, onmcp, onclose }: Props = $props();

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
</script>

<section aria-labelledby="settings-title" class="mx-auto max-w-xl space-y-6 p-8">
  <header class="flex items-center justify-between">
    <h1 id="settings-title" class="text-lg font-semibold">Settings</h1>
    <button class="rounded px-3 py-1 hover:bg-chrome-hover" onclick={onclose}>Done</button>
  </header>

  <fieldset class="space-y-3">
    <legend class="mb-2 text-xs font-semibold uppercase tracking-wide text-chrome-muted">Appearance</legend>

    <label class="flex items-center justify-between gap-4">
      <span>Theme</span>
      <select
        class="field"
        value={s.appearance.theme}
        onchange={(e) => save((n) => (n.appearance.theme = e.currentTarget.value as ThemeId))}
      >
        {#each THEMES as theme (theme.id)}
          <option value={theme.id}>{theme.label}</option>
        {/each}
      </select>
    </label>

    <label class="flex items-center justify-between gap-4">
      <span>Font</span>
      <select
        class="field max-w-64"
        value={s.appearance.font_family ?? ""}
        onchange={(e) => save((n) => (n.appearance.font_family = e.currentTarget.value || null))}
      >
        <option value="">Default ({fontLabel(view.default_font)})</option>
        <option value={SYSTEM_MONOSPACE}>System monospace</option>
        {#each view.fonts as font (font)}
          <option value={font}>{font}</option>
        {/each}
      </select>
    </label>

    <label class="flex items-center justify-between gap-4">
      <span>Font size</span>
      <input
        class="field w-20"
        type="number"
        min="8"
        max="48"
        value={s.appearance.font_size}
        onchange={(e) =>
          save((n) => (n.appearance.font_size = clamp(e.currentTarget.valueAsNumber, 8, 48, 14)))}
      />
    </label>
  </fieldset>

  <fieldset class="space-y-3">
    <legend class="mb-2 text-xs font-semibold uppercase tracking-wide text-chrome-muted">Editor</legend>

    <label class="flex items-center justify-between gap-4">
      <span>Vim keybindings</span>
      <input
        type="checkbox"
        checked={s.editor.vim}
        onchange={(e) => save((n) => (n.editor.vim = e.currentTarget.checked))}
      />
    </label>

    <div class="flex items-center justify-between gap-4">
      <label for="wrap-at-column">Wrap at a column (otherwise full width)</label>
      <span class="flex items-center gap-2">
        <input
          id="wrap-at-column"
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
      </span>
    </div>

    <label class="flex items-center justify-between gap-4">
      <span>Line numbers</span>
      <select
        class="field"
        value={s.editor.line_numbers}
        onchange={(e) => save((n) => (n.editor.line_numbers = e.currentTarget.value as LineNumbers))}
      >
        <option value="relative">Relative</option>
        <option value="absolute">Absolute</option>
        <option value="off">Off</option>
      </select>
    </label>
  </fieldset>

  <fieldset class="space-y-3">
    <legend class="mb-2 text-xs font-semibold uppercase tracking-wide text-chrome-muted">Preview</legend>

    <label class="flex items-center justify-between gap-4">
      <span>Layout</span>
      <select
        class="field"
        value={s.preview.layout}
        onchange={(e) => save((n) => (n.preview.layout = e.currentTarget.value as PreviewLayout))}
      >
        <option value="side-by-side">Side by side</option>
        <option value="hidden">Hidden</option>
        <option value="preview-only">Preview only</option>
      </select>
    </label>

    <label class="flex items-center justify-between gap-4">
      <span>Scroll sync with the editor</span>
      <input
        type="checkbox"
        checked={s.preview.scroll_sync}
        onchange={(e) => save((n) => (n.preview.scroll_sync = e.currentTarget.checked))}
      />
    </label>
  </fieldset>

  <fieldset class="space-y-3">
    <legend class="mb-2 text-xs font-semibold uppercase tracking-wide text-chrome-muted">Startup</legend>

    <label class="flex items-center justify-between gap-4">
      <span>Open first</span>
      <select
        class="field"
        value={s.startup.space ?? ""}
        onchange={(e) => save((n) => (n.startup.space = e.currentTarget.value || null))}
      >
        <option value="">The default Space ({defaultSpace})</option>
        {#each spaces as space (space.name)}
          <option value={space.name}>{space.name}</option>
        {/each}
      </select>
    </label>

    <label class="flex items-center justify-between gap-4">
      <span>Start in</span>
      <select
        class="field"
        value={s.startup.mode ?? "today"}
        onchange={(e) => save((n) => (n.startup.mode = e.currentTarget.value as AppMode))}
      >
        {#each MODES as m (m.id)}
          <option value={m.id}>{m.label}</option>
        {/each}
      </select>
    </label>

    <label class="flex items-center justify-between gap-4">
      <span>Reopen last session's windows and Pages</span>
      <input
        type="checkbox"
        checked={s.startup.restore_session}
        onchange={(e) => save((n) => (n.startup.restore_session = e.currentTarget.checked))}
      />
    </label>
  </fieldset>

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

  <fieldset class="space-y-3">
    <legend class="mb-2 text-xs font-semibold uppercase tracking-wide text-chrome-muted">Spaces: Claude's access (MCP)</legend>

    {#each spaces as space (space.name)}
      <div class="flex items-center justify-between gap-4">
        <span class="min-w-0">
          <span class="block">{space.name}</span>
          <span class="block truncate text-xs text-chrome-muted">{space.path}</span>
        </span>
        <select
          class="field"
          aria-label="MCP access for {space.name}"
          value={space.mcp}
          onchange={(e) => onmcp(space.name, e.currentTarget.value as McpAccess)}
        >
          <option value="read-write">Read-write</option>
          <option value="read-only">Read-only</option>
        </select>
      </div>
    {/each}
  </fieldset>
</section>
