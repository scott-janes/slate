<script lang="ts">
  // The app shell: the default Space's file tree, the editor on the open
  // Page (saving as you type) with its preview, and the Settings screen.
  import { onMount } from "svelte";
  import {
    api,
    type PreviewLayout,
    type Settings as SettingsData,
    type SettingsView,
    type SpaceView,
  } from "./lib/api";
  import { SAVE_DELAY_MS, createAutosave } from "./lib/autosave";
  import Editor from "./lib/Editor.svelte";
  import FileTree from "./lib/FileTree.svelte";
  import Preview from "./lib/Preview.svelte";
  import Settings from "./lib/Settings.svelte";
  import { applyFont, applyTheme } from "./lib/themes";

  let space = $state<SpaceView | null>(null);
  let settings = $state<SettingsView | null>(null);
  let page = $state<{ path: string; text: string } | null>(null);
  /** The open Page's text as it is in the editor now (the preview shows it). */
  let liveText = $state("");
  let editorPane = $state<ReturnType<typeof Editor>>();
  let previewPane = $state<ReturnType<typeof Preview>>();
  let showFrontmatter = $state(false);
  let settingsOpen = $state(false);
  let saveState = $state<"saved" | "unsaved" | "saving">("saved");
  let error = $state<string | null>(null);

  const message = (e: unknown) => (typeof e === "string" ? e : e instanceof Error ? e.message : String(e));

  const autosave = createAutosave(
    async (path, text) => {
      saveState = "saving";
      await api.savePage(path, text);
      saveState = "saved";
      error = null;
    },
    SAVE_DELAY_MS,
    (e) => {
      saveState = "unsaved";
      error = `Couldn't save: ${message(e)}`;
    },
  );

  onMount(() => {
    api.settings().then((v) => (settings = v), (e) => (error = message(e)));
    api.space().then((v) => (space = v), (e) => (error = message(e)));
    const beforeUnload = () => void autosave.flush();
    window.addEventListener("beforeunload", beforeUnload);
    return () => {
      window.removeEventListener("beforeunload", beforeUnload);
      void autosave.flush();
    };
  });

  $effect(() => {
    if (!settings) return;
    const root = document.documentElement;
    applyTheme(root, settings.settings.appearance.theme);
    applyFont(root, settings.font, settings.settings.appearance.font_size);
  });

  async function open(path: string) {
    if (page?.path === path) return;
    await autosave.flush();
    try {
      page = { path, text: await api.readPage(path) };
      liveText = page.text;
      settingsOpen = false;
      error = null;
    } catch (e) {
      error = message(e);
    }
  }

  function changed(path: string, text: string) {
    saveState = "unsaved";
    liveText = text;
    autosave.change(path, text);
  }

  /** Ticks a task from the preview through the core, then shows its text. */
  async function toggleTask(line: number, lineText: string) {
    if (!page) return;
    const path = page.path;
    await autosave.flush();
    try {
      const toggled = await api.toggleTask(path, line, lineText);
      if (page?.path !== path) return;
      editorPane?.replaceText(toggled.text);
      liveText = toggled.text;
      error = null;
    } catch (e) {
      error = `Couldn't tick the task: ${message(e)}`;
    }
  }

  const layout = $derived(settings?.settings.preview.layout ?? "side-by-side");
  const LAYOUTS: { id: PreviewLayout; label: string }[] = [
    { id: "hidden", label: "Editor" },
    { id: "side-by-side", label: "Split" },
    { id: "preview-only", label: "Preview" },
  ];

  function setLayout(next: PreviewLayout) {
    if (!settings || next === layout) return;
    const changed = $state.snapshot(settings.settings) as SettingsData;
    changed.preview.layout = next;
    void saveSettings(changed);
  }

  function scrolled(line: number) {
    if (settings?.settings.preview.scroll_sync && layout === "side-by-side") previewPane?.scrollToLine(line);
  }

  async function saveSettings(next: SettingsData) {
    try {
      settings = await api.saveSettings(next);
      error = null;
    } catch (e) {
      error = `Couldn't save settings: ${message(e)}`;
    }
  }

  function keydown(e: KeyboardEvent) {
    if (e.metaKey && e.key === ",") {
      e.preventDefault();
      settingsOpen = !settingsOpen;
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<div class="flex h-full">
  <aside class="flex w-64 shrink-0 flex-col border-r border-chrome-border bg-chrome-sidebar">
    <header class="px-3 py-2 text-xs font-semibold uppercase tracking-wide text-chrome-muted">
      {space?.name ?? "…"}
    </header>
    <div class="flex-1 overflow-y-auto px-1 pb-2">
      {#if space}
        <FileTree pages={space.pages} selected={page?.path ?? null} onopen={open} />
      {/if}
    </div>
    <footer class="border-t border-chrome-border p-1">
      <button
        class="w-full rounded px-2 py-1 text-left text-sm text-chrome-muted hover:bg-chrome-hover"
        aria-pressed={settingsOpen}
        onclick={() => (settingsOpen = !settingsOpen)}
      >
        Settings
      </button>
    </footer>
  </aside>

  <main class="flex min-w-0 flex-1 flex-col">
    {#if error}
      <p role="alert" class="border-b border-chrome-border px-4 py-1 text-sm text-chrome-danger">{error}</p>
    {/if}

    {#if settingsOpen && settings}
      <div class="flex-1 overflow-y-auto">
        <Settings view={settings} onsave={saveSettings} onclose={() => (settingsOpen = false)} />
      </div>
    {:else if page && settings}
      <header class="flex items-center gap-3 border-b border-chrome-border px-4 py-1 text-sm">
        <span class="truncate" title={page.path}>{page.path}</span>
        <span class="text-chrome-muted" aria-live="polite">{saveState === "saved" ? "Saved" : saveState === "saving" ? "Saving…" : "Edited"}</span>
        <div class="ml-auto flex rounded border border-chrome-border" role="group" aria-label="Layout">
          {#each LAYOUTS as l (l.id)}
            <button
              class="px-2 py-0.5 text-chrome-muted hover:bg-chrome-hover aria-pressed:bg-chrome-selected aria-pressed:text-chrome-fg"
              aria-pressed={layout === l.id}
              onclick={() => setLayout(l.id)}
            >
              {l.label}
            </button>
          {/each}
        </div>
        <button
          class="rounded px-2 py-0.5 text-chrome-muted hover:bg-chrome-hover"
          aria-pressed={showFrontmatter}
          onclick={() => (showFrontmatter = !showFrontmatter)}
        >
          {showFrontmatter ? "Hide frontmatter" : "Show frontmatter"}
        </button>
      </header>
      <div class="flex min-h-0 flex-1">
        <!-- Hidden, not removed, under "preview only": it holds the Page's text. -->
        <div class="min-w-0 flex-1" hidden={layout === "preview-only"} data-testid="editor-pane">
          <Editor
            bind:this={editorPane}
            {page}
            editor={settings.settings.editor}
            {showFrontmatter}
            onchange={changed}
            onscrollline={scrolled}
          />
        </div>
        {#if layout !== "hidden"}
          <div class={["min-w-0 flex-1 border-chrome-border", layout === "side-by-side" && "border-l"]}>
            <Preview
              bind:this={previewPane}
              text={liveText}
              theme={settings.settings.appearance.theme}
              font={settings.font}
              ontoggle={toggleTask}
            />
          </div>
        {/if}
      </div>
    {:else}
      <p class="m-auto text-chrome-muted">Open a Page from the tree.</p>
    {/if}
  </main>
</div>
