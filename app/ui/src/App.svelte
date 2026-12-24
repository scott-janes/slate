<script lang="ts">
  // The app shell, one per window: this window's Space as a file tree, the
  // editor on the open Page (saving as you type) with its preview, the
  // Settings screen, and the ⌘⇧O Space switcher. A Space whose folder is
  // missing (first run: ~/chalk) gets an offer to create it as a git repo.
  // The open Page is recorded for the next session, and reopened from it.
  // The Page itself (saves, outside changes, conflicts, ticks) is a
  // `PageSession`; changes made outside slate also refresh the tree.
  // With Vim on, Space is the leader (a which-key popup of the bindings from
  // the [keys] settings) and <C-h/j/k/l> move focus between the panes
  // (`lib/keys.ts`), as in the user's Neovim setup. A lualine-style status
  // bar runs along the bottom.
  import { onMount } from "svelte";
  import {
    api,
    type GitState,
    type McpAccess,
    type OpenCounts,
    type PageChanges,
    type PreviewLayout,
    type Settings as SettingsData,
    type SettingsView,
    type SpaceInfo,
    type SpaceView,
  } from "./lib/api";
  import Editor from "./lib/Editor.svelte";
  import type { EditorStatus } from "./lib/editor";
  import FileTree from "./lib/FileTree.svelte";
  import { type LeaderState, type Pane, createAppKeys } from "./lib/keys";
  import { type LeaderHandlers, leaderStep } from "./lib/leader";
  import { PageSession, message } from "./lib/pageSession.svelte";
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
  let editorPane = $state<ReturnType<typeof Editor>>();
  let previewPane = $state<ReturnType<typeof Preview>>();
  let showFrontmatter = $state(false);
  let settingsOpen = $state(false);
  let error = $state<string | null>(null);
  let treeOpen = $state(true);
  let pageListOpen = $state(false);
  /** Pages opened in this window, most recent first. */
  let recent = $state<string[]>([]);
  let leader = $state<LeaderState>({ prefix: null, shown: false });
  /** The layout to go back to when the preview is toggled on again. */
  let shownLayout: PreviewLayout = "side-by-side";
  let editorStatus = $state<EditorStatus | null>(null);
  let git = $state<GitState | null>(null);
  let counts = $state<OpenCounts | null>(null);
  let treeHost = $state<HTMLElement>();
  let previewHost = $state<HTMLElement>();

  const session = new PageSession({
    space: () => space?.name ?? null,
    editor: () => editorPane,
    report: (e) => (error = e),
    wrote: () => refreshGit(),
  });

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
    const beforeUnload = () => void session.flush();
    window.addEventListener("beforeunload", beforeUnload);
    window.addEventListener("focus", refreshGit);
    const unlisten = api.onPageChanges((changes) => outsideChanges(changes));
    return () => {
      keys.cancel();
      window.removeEventListener("beforeunload", beforeUnload);
      window.removeEventListener("focus", refreshGit);
      // The window is going away: nothing to do if stopping fails.
      unlisten.then((stop) => stop()).catch(() => {});
      void session.flush();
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
    const path = session.page?.path;
    const text = session.liveText;
    if (!path) {
      counts = null;
      return;
    }
    const timer = setTimeout(() => {
      api.pageCounts(path, text).then(
        (c) => {
          if (session.page?.path === path) counts = c;
        },
        () => {},
      );
    }, COUNTS_DELAY_MS);
    return () => clearTimeout(timer);
  });

  /** Pages changed outside slate: refresh the tree, and let the open Page follow. */
  function outsideChanges(batch: PageChanges) {
    if (batch.space !== space?.name) return;
    refreshGit();
    const changes = batch.changes.filter((c) => c.origin === "outside");
    if (changes.some((c) => c.kind !== "changed")) {
      const name = space.name;
      api.space().then(
        (v) => {
          if (space?.name === name) space = v;
        },
        (e) => (error = message(e)),
      );
    }
    void session.outside(batch.space, changes);
  }

  $effect(() => {
    if (!settings) return;
    const root = document.documentElement;
    applyTheme(root, settings.settings.appearance.theme);
    applyFont(root, settings.font, settings.settings.appearance.font_size);
  });

  async function open(path: string) {
    if (!(await session.open(path))) return;
    settingsOpen = false;
    recent = [path, ...recent.filter((p) => p !== path)];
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
    } catch (e) {
      error = message(e);
    }
  }

  async function switchHere(name: string) {
    if (session.blockedByConflict()) return;
    // Saves land in the Space they were typed in before the window moves on.
    await session.flush();
    if (session.blockedByConflict()) return;
    const next = await api.switchSpace(name);
    if (!next) return; // Another window shows it, and came forward.
    session.clear();
    error = null;
    skippedCreate = false;
    editorStatus = null;
    recent = [];
    space = next;
    refreshGit();
  }

  /** Closes the open Page (leader q), saving it first. */
  async function closePage() {
    if (!(await session.close())) return;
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

  /** What each built leader action does (see `LEADER_ACTIONS`). */
  const leaderHandlers: LeaderHandlers = {
    "toggle-tree": () => {
      if (treeOpen && treeHost?.contains(document.activeElement)) editorPane?.focus();
      treeOpen = !treeOpen;
    },
    "recent-pages": () => (pageListOpen = true),
    "close-page": () => void closePage(),
    "toggle-preview": togglePreview,
  };

  const leaderOptions = $derived.by(() => {
    if (leader.prefix === null || !settings) return null;
    const step = leaderStep(settings.settings.keys, leader.prefix, leaderHandlers);
    return step.kind === "pending" ? step.options : null;
  });

  /** The panes on screen: one row, left to right. */
  function panes(): Pane[][] {
    const page = session.page;
    const row: Pane[] = [];
    if (treeOpen) row.push("tree");
    if (page && layout !== "preview-only") row.push("editor");
    if (page && layout !== "hidden") row.push("preview");
    return [row];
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

  const keys = createAppKeys({
    settings: () => settings?.settings ?? null,
    handlers: leaderHandlers,
    panes,
    focus: focusPane,
    onleader: (state) => (leader = state),
  });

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
      if (keys.key(e)) e.preventDefault();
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

{#if leader.shown && leaderOptions && settings}
  <WhichKey
    leader={settings.settings.keys.leader === "space" ? "Space" : settings.settings.keys.leader}
    prefix={leader.prefix ?? ""}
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
        <FileTree pages={space.pages} selected={session.page?.path ?? null} onopen={open} />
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
    {:else if session.page && settings}
      <header class="flex items-center gap-3 border-b border-chrome-border px-4 py-1 text-sm">
        <span class="truncate" title={session.page.path}>{session.page.path}</span>
        <span class="text-chrome-muted" aria-live="polite">{session.saveState === "saved" ? "Saved" : session.saveState === "saving" ? "Saving…" : "Edited"}</span>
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
      {#if session.notice}
        <p role="status" class="border-b border-chrome-border px-4 py-1 text-sm text-chrome-muted">{session.notice}</p>
      {/if}
      {#if session.conflict?.path === session.page.path}
        <div
          role="region"
          aria-label="Changed outside slate"
          class="flex items-center gap-3 border-b border-chrome-border bg-chrome-sidebar px-4 py-1 text-sm"
        >
          <span>{session.page.path} changed outside slate while you were editing. Your edits are kept here, not saved yet.</span>
          <button class="ml-auto rounded px-2 py-0.5 hover:bg-chrome-hover" onclick={() => void session.reloadFromDisk()}>Reload from disk</button>
          <button class="rounded px-2 py-0.5 hover:bg-chrome-hover" onclick={() => void session.keepMyEdits()}>Keep my edits</button>
        </div>
      {/if}
      <div class="flex min-h-0 flex-1">
        <!-- Hidden, not removed, under "preview only": it holds the Page's text. -->
        <div class="min-w-0 flex-1" hidden={layout === "preview-only"} data-testid="editor-pane" data-pane="editor">
          <Editor
            bind:this={editorPane}
            page={session.page}
            editor={settings.settings.editor}
            {showFrontmatter}
            onchange={(path, text) => session.changed(path, text)}
            onscrollline={scrolled}
            onnormalkey={keys.key}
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
              text={session.liveText}
              theme={settings.settings.appearance.theme}
              font={settings.font}
              ontoggle={(line, text) => void session.toggleTask(line, text)}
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
  path={session.page?.path ?? null}
  counts={session.page ? counts : null}
  editor={session.page ? editorStatus : null}
/>
</div>
