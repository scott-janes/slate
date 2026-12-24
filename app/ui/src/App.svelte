<script lang="ts">
  // The app shell: the default Space's file tree, the editor on the open
  // Page (saving as you type), and the Settings screen.
  import { onMount } from "svelte";
  import { api, type Settings as SettingsData, type SettingsView, type SpaceView } from "./lib/api";
  import { SAVE_DELAY_MS, createAutosave } from "./lib/autosave";
  import Editor from "./lib/Editor.svelte";
  import FileTree from "./lib/FileTree.svelte";
  import Settings from "./lib/Settings.svelte";
  import { applyFont, applyTheme } from "./lib/themes";

  let space = $state<SpaceView | null>(null);
  let settings = $state<SettingsView | null>(null);
  let page = $state<{ path: string; text: string } | null>(null);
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
      settingsOpen = false;
      error = null;
    } catch (e) {
      error = message(e);
    }
  }

  function changed(path: string, text: string) {
    saveState = "unsaved";
    autosave.change(path, text);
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
        <button
          class="ml-auto rounded px-2 py-0.5 text-chrome-muted hover:bg-chrome-hover"
          aria-pressed={showFrontmatter}
          onclick={() => (showFrontmatter = !showFrontmatter)}
        >
          {showFrontmatter ? "Hide frontmatter" : "Show frontmatter"}
        </button>
      </header>
      <div class="min-h-0 flex-1">
        <Editor {page} editor={settings.settings.editor} {showFrontmatter} onchange={changed} />
      </div>
    {:else}
      <p class="m-auto text-chrome-muted">Open a Page from the tree.</p>
    {/if}
  </main>
</div>
