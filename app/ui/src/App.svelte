<script lang="ts">
  // The app shell, one per window: this window's Space as a file tree, the
  // editor on the open Page (saving as you type) with its preview, the
  // Settings screen, and the ⌘⇧O Space switcher. A Space whose folder is
  // missing (first run: ~/chalk) gets an offer to create it as a git repo.
  // The open Page is recorded for the next session, and reopened from it.
  // Changes made outside slate (Claude, git, another editor) come in as
  // events: the tree follows, and the open Page reloads in place, unless it
  // has unsaved edits: then those are kept, saving waits, and a notice
  // offers "Reload from disk" or "Keep my edits".
  // With Vim on, Space is the leader (a which-key popup of the bindings from
  // the [keys] settings) and <C-h/j/k/l> move focus between the tree, the
  // editor and the preview, as in the user's Neovim setup. A lualine-style
  // status bar runs along the bottom.
  import { onMount } from "svelte";
  import {
    api,
    type GitState,
    type LeaderAction,
    type McpAccess,
    type OpenCounts,
    type PageChanges,
    type PreviewLayout,
    type Settings as SettingsData,
    type SettingsView,
    type SpaceInfo,
    type SpaceView,
  } from "./lib/api";
  import { SAVE_DELAY_MS, createAutosave } from "./lib/autosave";
  import Editor from "./lib/Editor.svelte";
  import type { EditorStatus } from "./lib/editor";
  import FileTree from "./lib/FileTree.svelte";
  import { LEADER_POPUP_MS, isLeaderKey, leaderStep } from "./lib/leader";
  import PageList from "./lib/PageList.svelte";
  import Preview from "./lib/Preview.svelte";
  import Settings from "./lib/Settings.svelte";
  import StatusBar from "./lib/StatusBar.svelte";
  import Switcher from "./lib/Switcher.svelte";
  import { applyFont, applyTheme } from "./lib/themes";
  import WhichKey from "./lib/WhichKey.svelte";

  /** How long after the last edit the status bar recounts the Page's open Cards. */
  const COUNTS_DELAY_MS = 200;

  let space = $state<SpaceView | null>(null);
  /** The configured Spaces (for the switcher and Settings). */
  let spaces = $state<SpaceInfo[]>([]);
  let switcherOpen = $state(false);
  /** The user declined to create this window's missing Space folder. */
  let skippedCreate = $state(false);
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
  /** The open Page changed on disk while it had unsaved edits: the disk's text. */
  let conflict = $state<{ path: string; text: string } | null>(null);
  /** The open Page's text as the app last knew it on disk (read, saved or written by the core). */
  let synced: { path: string; text: string } | null = null;
  let treeOpen = $state(true);
  let pageListOpen = $state(false);
  /** Pages opened in this window, most recent first. */
  let recent = $state<string[]>([]);
  /** The keys typed after the leader so far; null when the leader isn't pressed. */
  let leaderPrefix = $state<string | null>(null);
  let leaderShown = $state(false);
  let leaderTimer: ReturnType<typeof setTimeout> | undefined;
  /** The layout to go back to when the preview is toggled on again. */
  let shownLayout: PreviewLayout = "side-by-side";
  let editorStatus = $state<EditorStatus | null>(null);
  let git = $state<GitState | null>(null);
  let counts = $state<OpenCounts | null>(null);
  let treeHost = $state<HTMLElement>();
  let previewHost = $state<HTMLElement>();

  const message = (e: unknown) => (typeof e === "string" ? e : e instanceof Error ? e.message : String(e));

  const autosave = createAutosave(
    async (path, text) => {
      // Held while the outside change is unresolved; the edits stay in the editor.
      if (conflict?.path === path) return;
      saveState = "saving";
      await api.savePage(path, text);
      synced = { path, text };
      saveState = "saved";
      error = null;
      refreshGit();
    },
    SAVE_DELAY_MS,
    (e) => {
      saveState = "unsaved";
      error = `Couldn't save: ${message(e)}`;
    },
  );

  onMount(() => {
    api.settings().then((v) => (settings = v), (e) => (error = message(e)));
    api.space().then(
      (v) => {
        space = v;
        refreshGit();
        if (v.page && v.pages.includes(v.page)) void open(v.page);
      },
      (e) => (error = message(e)),
    );
    loadSpaces();
    const beforeUnload = () => void autosave.flush();
    window.addEventListener("beforeunload", beforeUnload);
    window.addEventListener("focus", refreshGit);
    const unlisten = api.onPageChanges((changes) => void outsideChanges(changes));
    return () => {
      clearTimeout(leaderTimer);
      window.removeEventListener("beforeunload", beforeUnload);
      window.removeEventListener("focus", refreshGit);
      // The window is going away: nothing to do if stopping fails.
      unlisten.then((stop) => stop()).catch(() => {});
      void autosave.flush();
    };
  });

  function loadSpaces() {
    api.spaces().then((v) => (spaces = v), (e) => (error = message(e)));
  }

  /** The Space's git branch and uncommitted Pages, for the status bar. */
  function refreshGit() {
    if (!space?.exists) {
      git = null;
      return;
    }
    const name = space.name;
    api.gitState().then(
      (g) => {
        if (space?.name === name) git = g;
      },
      () => (git = null),
    );
  }

  // The status bar's open Cards and questions follow the text, once typing pauses.
  $effect(() => {
    const path = page?.path;
    const text = liveText;
    if (!path) {
      counts = null;
      return;
    }
    const timer = setTimeout(() => {
      api.pageCounts(path, text).then(
        (c) => {
          if (page?.path === path) counts = c;
        },
        () => {},
      );
    }, COUNTS_DELAY_MS);
    return () => clearTimeout(timer);
  });

  /** Pages changed outside slate: refresh the tree, reload the open Page. */
  async function outsideChanges(batch: PageChanges) {
    if (batch.space !== space?.name) return;
    refreshGit();
    const changes = batch.changes.filter((c) => c.origin === "outside");
    if (changes.some((c) => c.kind !== "changed")) {
      api.space().then((v) => (space = v), (e) => (error = message(e)));
    }
    const path = page?.path;
    const mine = changes.find((c) => c.path === path);
    if (!path || !mine) return;
    if (mine.kind === "removed") {
      error = `${path} was deleted or moved outside slate; its text is still here, and typing saves it again`;
      return;
    }
    let disk: string;
    try {
      disk = await api.readPage(path);
    } catch (e) {
      error = message(e);
      return;
    }
    if (page?.path !== path) return;
    const editor = editorPane?.text() ?? liveText;
    // Already showing it, or it's slate's own write coming back.
    if (disk === editor || (synced?.path === path && synced.text === disk && !conflict)) {
      synced = { path, text: disk };
      if (disk === editor) conflict = null;
      return;
    }
    if (saveState !== "saved" || conflict) {
      conflict = { path, text: disk };
      return;
    }
    editorPane?.reload(disk);
    liveText = disk;
    synced = { path, text: disk };
  }

  /** Takes the disk's text over the unsaved edits. */
  function reloadFromDisk() {
    if (!conflict || page?.path !== conflict.path) return;
    autosave.cancel();
    editorPane?.reload(conflict.text);
    liveText = conflict.text;
    synced = { ...conflict };
    conflict = null;
    saveState = "saved";
  }

  /** Saves the unsaved edits over the outside change. */
  function keepMyEdits() {
    if (!conflict || page?.path !== conflict.path) return;
    const path = conflict.path;
    conflict = null;
    autosave.change(path, editorPane?.text() ?? liveText);
    void autosave.flush();
  }

  $effect(() => {
    if (!settings) return;
    const root = document.documentElement;
    applyTheme(root, settings.settings.appearance.theme);
    applyFont(root, settings.font, settings.settings.appearance.font_size);
  });

  async function open(path: string) {
    if (page?.path === path) return;
    if (conflict) {
      error = `First choose "Reload from disk" or "Keep my edits" for ${conflict.path}`;
      return;
    }
    await autosave.flush();
    try {
      page = { path, text: await api.readPage(path) };
      liveText = page.text;
      synced = { ...page };
      settingsOpen = false;
      error = null;
      recent = [path, ...recent.filter((p) => p !== path)];
    } catch (e) {
      error = message(e);
      return;
    }
    // Only for the next session: nothing to show if it isn't recorded.
    api.setOpenPage(path).catch(() => {});
  }

  /**
   * Opens a Space chosen in the switcher. A window showing a Space opens
   * others in their own windows; one without (its folder missing), or
   * asked to with ⌘, switches to it, its watcher following.
   */
  async function chooseSpace(name: string, here: boolean) {
    switcherOpen = false;
    if (name === space?.name) return;
    try {
      if (here || !space?.exists) await switchHere(name);
      else await api.openSpace(name);
      error = null;
    } catch (e) {
      error = message(e);
    }
  }

  async function switchHere(name: string) {
    if (conflict) {
      error = `First choose "Reload from disk" or "Keep my edits" for ${conflict.path}`;
      return;
    }
    await autosave.flush();
    const next = await api.switchSpace(name);
    if (!next) return; // Another window shows it, and came forward.
    page = null;
    synced = null;
    liveText = "";
    saveState = "saved";
    skippedCreate = false;
    editorStatus = null;
    recent = [];
    space = next;
    refreshGit();
  }

  /** Closes the open Page (leader q), saving it first. */
  async function closePage() {
    if (!page) return;
    if (conflict) {
      error = `First choose "Reload from disk" or "Keep my edits" for ${conflict.path}`;
      return;
    }
    await autosave.flush();
    page = null;
    synced = null;
    liveText = "";
    saveState = "saved";
    editorStatus = null;
    // Only for the next session: nothing to show if it isn't recorded.
    api.setOpenPage(null).catch(() => {});
  }

  function spaceAdded(list: SpaceInfo[], name: string) {
    spaces = list;
    void chooseSpace(name, false);
  }

  async function createSpace() {
    try {
      space = await api.createSpace();
      loadSpaces();
      refreshGit();
      error = null;
    } catch (e) {
      error = `Couldn't create the Space: ${message(e)}`;
    }
  }

  async function setMcpAccess(name: string, access: McpAccess) {
    try {
      spaces = await api.setMcpAccess(name, access);
      error = null;
    } catch (e) {
      error = `Couldn't change MCP access: ${message(e)}`;
    }
  }

  function changed(path: string, text: string) {
    saveState = "unsaved";
    liveText = text;
    autosave.change(path, text);
  }

  /**
   * Ticks a task from the preview through the core, then shows its text,
   * merged with anything typed while the tick was in flight. If the task's
   * own line was edited meanwhile, the tick is refused (and the typed text
   * saved over it).
   */
  async function toggleTask(line: number, lineText: string) {
    if (!page || !editorPane) return;
    const path = page.path;
    await autosave.flush();
    const edit = editorPane.startCoreEdit();
    try {
      const toggled = await api.toggleTask(path, line, lineText);
      if (page?.path !== path || !editorPane) return;
      synced = { path, text: toggled.text };
      const merged = editorPane.finishCoreEdit(edit, toggled.text, line);
      const now = editorPane.text();
      liveText = now;
      if (now !== toggled.text) changed(path, now);
      error = merged ? null : "Didn't tick the task: its line was edited while it was being ticked; tick it again";
    } catch (e) {
      editorPane?.finishCoreEdit(edit, edit.before);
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

  function togglePreview() {
    if (layout === "hidden") {
      setLayout(shownLayout);
    } else {
      shownLayout = layout;
      setLayout("hidden");
    }
  }

  /** The Pages for "open or recent": this window's recent ones first, then the rest. */
  const pageList = $derived.by(() => {
    const pages = space?.pages ?? [];
    const mine = recent.filter((p) => pages.includes(p));
    return [...mine, ...pages.filter((p) => !mine.includes(p))];
  });

  function runLeader(action: LeaderAction) {
    switch (action) {
      case "toggle-tree":
        if (treeOpen && treeHost?.contains(document.activeElement)) editorPane?.focus();
        treeOpen = !treeOpen;
        break;
      case "recent-pages":
        pageListOpen = true;
        break;
      case "close-page":
        void closePage();
        break;
      case "toggle-preview":
        togglePreview();
        break;
      // The rest aren't built yet (see LEADER_ACTIONS).
    }
  }

  function cancelLeader() {
    clearTimeout(leaderTimer);
    leaderPrefix = null;
    leaderShown = false;
  }

  const leaderOptions = $derived.by(() => {
    if (leaderPrefix === null || !settings) return null;
    const step = leaderStep(settings.settings.keys, leaderPrefix);
    return step.kind === "pending" ? step.options : null;
  });

  type Pane = "tree" | "editor" | "preview";

  /** The panes on screen, left to right. */
  function panes(): Pane[] {
    const shown: Pane[] = [];
    if (treeOpen) shown.push("tree");
    if (page && layout !== "preview-only") shown.push("editor");
    if (page && layout !== "hidden") shown.push("preview");
    return shown;
  }

  function focusPane(pane: Pane) {
    if (pane === "editor") editorPane?.focus();
    else if (pane === "preview") previewHost?.querySelector<HTMLElement>("[data-testid=preview]")?.focus();
    else
      (
        treeHost?.querySelector<HTMLElement>("[aria-selected=true] > button") ??
        treeHost?.querySelector<HTMLElement>("button")
      )?.focus();
  }

  /** <C-h>/<C-k> focus the pane to the left, <C-l>/<C-j> the one to the right. */
  function moveFocus(key: string) {
    const shown = panes();
    const here = (document.activeElement as HTMLElement | null)?.closest("[data-pane]")?.getAttribute("data-pane");
    const at = shown.indexOf(here as Pane);
    const step = key === "h" || key === "k" ? -1 : 1;
    const next = shown[at === -1 ? 0 : Math.min(shown.length - 1, Math.max(0, at + step))];
    if (next) focusPane(next);
  }

  /**
   * A key for the app rather than the editor, with Vim on: the leader and
   * the keys after it, and <C-h/j/k/l>. True if it was taken.
   */
  function appKey(e: KeyboardEvent): boolean {
    if (!settings?.settings.editor.vim) return false;
    const keys = settings.settings.keys;
    if (leaderPrefix !== null) {
      if (["Shift", "Control", "Alt", "Meta"].includes(e.key)) return true;
      if (e.key === "Escape" || e.metaKey || e.ctrlKey || e.altKey) {
        cancelLeader();
        return true;
      }
      if (e.key === "Backspace") {
        if (leaderPrefix === "") cancelLeader();
        else leaderPrefix = leaderPrefix.slice(0, -1);
        return true;
      }
      const step = leaderStep(keys, leaderPrefix + e.key);
      if (step.kind === "pending") {
        leaderPrefix = step.prefix;
        return true;
      }
      cancelLeader();
      if (step.kind === "run" && step.ready) runLeader(step.action);
      return true;
    }
    if (isLeaderKey(e, keys.leader)) {
      leaderPrefix = "";
      leaderTimer = setTimeout(() => (leaderShown = true), LEADER_POPUP_MS);
      return true;
    }
    if (e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && ["h", "j", "k", "l"].includes(e.key)) {
      moveFocus(e.key);
      return true;
    }
    return false;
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
    } else if (e.metaKey && e.shiftKey && e.key.toLowerCase() === "o") {
      e.preventDefault();
      if (!switcherOpen) loadSpaces();
      switcherOpen = !switcherOpen;
    } else if (!e.defaultPrevented && !switcherOpen && !pageListOpen) {
      // The editor passes its own keys (in Vim normal mode); text fields keep theirs.
      const target = e.target as HTMLElement | null;
      if (target?.closest?.(".cm-editor, input, textarea, select, [contenteditable=true]")) return;
      if (appKey(e)) e.preventDefault();
    }
  }

  function openSwitcher() {
    loadSpaces();
    switcherOpen = true;
  }
</script>

<svelte:window onkeydown={keydown} />

{#if switcherOpen}
  <Switcher
    {spaces}
    current={space?.name ?? null}
    onchoose={(name, here) => void chooseSpace(name, here)}
    onadded={spaceAdded}
    onclose={() => (switcherOpen = false)}
  />
{/if}

{#if pageListOpen}
  <PageList
    pages={pageList}
    onopen={(path) => {
      pageListOpen = false;
      void open(path).then(() => editorPane?.focus());
    }}
    onclose={() => {
      pageListOpen = false;
      editorPane?.focus();
    }}
  />
{/if}

{#if leaderShown && leaderOptions && settings}
  <WhichKey
    leader={settings.settings.keys.leader === "space" ? "Space" : settings.settings.keys.leader}
    prefix={leaderPrefix ?? ""}
    options={leaderOptions}
  />
{/if}

<div class="flex h-full flex-col">
<div class="flex min-h-0 flex-1">
  {#if treeOpen}
  <aside class="flex w-64 shrink-0 flex-col border-r border-chrome-border bg-chrome-sidebar" data-pane="tree" bind:this={treeHost}>
    <header class="px-1 py-1">
      <button
        class="w-full rounded px-2 py-1 text-left text-xs font-semibold uppercase tracking-wide text-chrome-muted hover:bg-chrome-hover"
        aria-label="Switch Space (⌘⇧O): {space?.name ?? ''}"
        title="Switch Space (⌘⇧O)"
        onclick={openSwitcher}
      >
        {space?.name ?? "…"}
      </button>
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
  {/if}

  <main class="flex min-w-0 flex-1 flex-col">
    {#if error}
      <p role="alert" class="border-b border-chrome-border px-4 py-1 text-sm text-chrome-danger">{error}</p>
    {/if}

    {#if settingsOpen && settings}
      <div class="flex-1 overflow-y-auto">
        <Settings
          view={settings}
          {spaces}
          onsave={saveSettings}
          onmcp={setMcpAccess}
          onclose={() => (settingsOpen = false)}
        />
      </div>
    {:else if space && !space.exists}
      {#if skippedCreate}
        <p class="m-auto max-w-md text-center text-chrome-muted">
          There's no folder at {space.path}. Press ⌘⇧O to open another Space, or add a folder as one.
        </p>
      {:else}
        <div role="region" aria-label="Create Space" class="m-auto max-w-md space-y-4 text-center">
          <p>The Space <strong>{space.name}</strong> lives at {space.path}, which doesn't exist yet.</p>
          <p class="text-sm text-chrome-muted">slate can create the folder and make it a git repository, so its history is kept.</p>
          <div class="flex justify-center gap-2">
            <button class="rounded border border-chrome-border px-3 py-1 hover:bg-chrome-hover" onclick={createSpace}>
              Create it (git init)
            </button>
            <button class="rounded px-3 py-1 text-chrome-muted hover:bg-chrome-hover" onclick={() => (skippedCreate = true)}>
              Skip
            </button>
          </div>
        </div>
      {/if}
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
      {#if conflict?.path === page.path}
        <div
          role="region"
          aria-label="Changed outside slate"
          class="flex items-center gap-3 border-b border-chrome-border bg-chrome-sidebar px-4 py-1 text-sm"
        >
          <span>{page.path} changed outside slate while you were editing. Your edits are kept here, not saved yet.</span>
          <button class="ml-auto rounded px-2 py-0.5 hover:bg-chrome-hover" onclick={reloadFromDisk}>Reload from disk</button>
          <button class="rounded px-2 py-0.5 hover:bg-chrome-hover" onclick={keepMyEdits}>Keep my edits</button>
        </div>
      {/if}
      <div class="flex min-h-0 flex-1">
        <!-- Hidden, not removed, under "preview only": it holds the Page's text. -->
        <div class="min-w-0 flex-1" hidden={layout === "preview-only"} data-testid="editor-pane" data-pane="editor">
          <Editor
            bind:this={editorPane}
            {page}
            editor={settings.settings.editor}
            {showFrontmatter}
            onchange={changed}
            onscrollline={scrolled}
            onnormalkey={appKey}
            onstatus={(s) => (editorStatus = s)}
          />
        </div>
        {#if layout !== "hidden"}
          <div
            class={["min-w-0 flex-1 border-chrome-border", layout === "side-by-side" && "border-l"]}
            data-pane="preview"
            bind:this={previewHost}
          >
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
<StatusBar
  space={space?.name ?? null}
  {git}
  path={page?.path ?? null}
  counts={page ? counts : null}
  editor={page ? editorStatus : null}
/>
</div>
