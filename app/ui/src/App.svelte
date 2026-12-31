<script lang="ts">
  // The app shell, one per window. The window is in an app mode (WRITE,
  // BOARD, REVIEW, INSIGHTS or TODAY: `lib/modes.ts`), switched with SPC 1-4
  // and kept in the session; WRITE is the editor on the open Page (saving
  // as you type) with its preview, the others are their views (an empty
  // state naming their ticket until built). The open Page and its editor
  // stay mounted across modes. On the left the expanding sidebar
  // (`lib/sidebar`): a rail, or with SPC e the mode's sidebar (WRITE: Files,
  // Buffers, Git). SPC z is zen. Also the Settings screen and the ⌘⇧O Space
  // switcher. A Space whose folder is missing (first run: ~/chalk) gets an
  // offer to create it as a git repo. The open Page is recorded for the
  // next session, and reopened from it. The Page itself (saves, outside
  // changes, conflicts, ticks) is a `PageSession`; changes made outside
  // slate also refresh the tree. With Vim on, Space is the leader (a
  // which-key panel of the bindings from the [keys] settings) and
  // <C-h/j/k/l> move focus between the panes (`lib/keys.ts`), as in the
  // user's Neovim setup. A lualine-style status bar runs along the bottom.
  // A mode's view opens Pages at a line in WRITE; <C-o> there goes back to
  // the mode it came from (a small jump list). The Telescope-style picker
  // (`lib/picker`) is the quick switcher (SPC f f, ⌘P), open/recent Pages
  // (SPC f b), the command palette (SPC :, ⌘⇧P) and "New from template";
  // Harpoon pins (SPC h …) jump between up to four Pages; wiki links and
  // relative .md links open their Page from the preview or with `gd`, and
  // the open Page's backlinks follow every change in the Space. The global
  // shortcuts come from `[keys.shortcuts]`.
  //
  // The window's state and moves are an `AppWindow` (`lib/app/window.svelte.ts`);
  // the rest of `lib/app/` is what acts on it (see that file's header).
  import { compareConflict, conflictKey, keepMyEdits, reloadFromDisk } from "./lib/app/conflict";
  import { onMount, tick } from "svelte";
  import { api, type Settings as SettingsData } from "./lib/api";
  import Editor from "./lib/Editor.svelte";
  import HarpoonMenu from "./lib/HarpoonMenu.svelte";
  import Picker from "./lib/picker/Picker.svelte";
  import Prompt from "./lib/picker/Prompt.svelte";
  import { message } from "./lib/pageSession.svelte";
  import GrillForm from "./lib/grill/GrillForm.svelte";
  import Preview from "./lib/Preview.svelte";
  import { loadSettings } from "./lib/views";
  import FileToProject from "./lib/FileToProject.svelte";
  import RunProject from "./lib/agent/RunProject.svelte";
  import RunOptions from "./lib/agent/RunOptions.svelte";
  import Sidebar from "./lib/sidebar/Sidebar.svelte";
  import StatusBar from "./lib/StatusBar.svelte";
  import TitleBar from "./lib/TitleBar.svelte";
  import Switcher from "./lib/Switcher.svelte";
  import WhichKey from "./lib/WhichKey.svelte";
  import { NOT_CONNECTED } from "./lib/agent/agents.svelte";
  import AgentPanel from "./lib/agent/AgentPanel.svelte";
  import Sessions from "./lib/agent/Sessions.svelte";
  import QuickCapture from "./lib/QuickCapture.svelte";
  import ToastStack from "./lib/ToastStack.svelte";
  import ContextMenu from "./lib/ContextMenu.svelte";
  import { AppWindow } from "./lib/app/window.svelte";
  import { saveImage } from "./lib/app/commands";
  import { modeContext, sidebarContext } from "./lib/app/contexts";
  import { keydown, keydownFirst } from "./lib/app/keyRouting";
  import { run } from "./lib/app/leaderHandlers";
  import { branchItems, closeMenu, editorMenu, findItems, modeItems, showMenu } from "./lib/app/menus";
  import { mountWindow } from "./lib/app/mount";
  import { answerRunProject, captured, fileTo, openSwitcher } from "./lib/app/overlays";
  import { chooseSpace, setMcpAccess, spaceAdded } from "./lib/app/spaces";
  import MissingSpace from "./lib/app/MissingSpace.svelte";
  import WriteHeader from "./lib/app/WriteHeader.svelte";

  const w = new AppWindow();
  const { session, agents, review, toasts } = w;
  const sidebarCtx = sidebarContext(w);
  const modeCtx = modeContext(w);
  const space = $derived(w.space);
  const grillRound = $derived(w.info.grillRound);
  const current = $derived(w.current);

  onMount(() => mountWindow(w));
</script>

<svelte:window onkeydowncapture={(e) => keydownFirst(w, e)} onkeydown={(e) => keydown(w, e)} />

{#if w.switcherOpen}
  <Switcher
    spaces={w.spaces}
    current={w.space?.name ?? null}
    onchoose={(name, here) => void chooseSpace(w, name, here)}
    onadded={(list, name) => spaceAdded(w, list, name)}
    onclose={() => (w.switcherOpen = false)}
  />
{/if}

{#if w.picker}
  {#key w.picker}
    <Picker
      source={w.picker}
      onclose={() => w.closePicker()}
      look={w.look}
      space={w.space?.name ?? null}
    />
  {/key}
{/if}

{#if w.prompt}
  <Prompt
    title={w.prompt.title}
    label={w.prompt.label}
    hint={w.prompt.hint}
    initial={w.prompt.value}
    onsubmit={w.prompt.submit}
    onclose={() => w.closePrompt()}
  />
{/if}

{#if w.capturing}
  <QuickCapture
    space={w.space?.name ?? null}
    onsaved={(target, kind) => captured(w, target, kind)}
    onclose={() => {
      w.capturing = false;
      void tick().then(() => w.focusMain());
    }}
  />
{/if}

{#if w.filing}
  <FileToProject
    plan={w.filing.plan}
    projects={w.filing.projects}
    onfile={(project) => void fileTo(w, project)}
    onclose={() => {
      w.filing = null;
      void tick().then(() => w.focusMain());
    }}
  />
{/if}

{#if w.runProject}
  <RunProject
    space={w.runProject.space}
    path={w.runProject.path}
    place={w.runProject.place}
    report={(e) => w.toasts.error(e)}
    onsaved={() => answerRunProject(w, true)}
    onclose={() => answerRunProject(w, false)}
  />
{/if}

{#if w.runOptions}
  <RunOptions
    options={w.runOptions.options}
    onrun={(run) => w.agents.runOptions(w.runOptions?.space ?? "", run)}
    onclose={() => {
      w.runOptions = null;
      w.focusMain();
    }}
  />
{/if}

{#if w.harpoonOpen}
  <HarpoonMenu
    harpoon={w.harpoon}
    onopen={(path) => {
      w.harpoonOpen = false;
      w.openLink(path);
    }}
    onclose={() => {
      w.harpoonOpen = false;
      void tick().then(() => w.focusMain());
    }}
  />
{/if}

{#if w.appMenu}
  <ContextMenu label={w.appMenu.label} items={w.appMenu.items} x={w.appMenu.x} y={w.appMenu.y} onclose={() => closeMenu(w)} />
{/if}

{#if w.leader.shown && w.leaderOptions && w.settings}
  <WhichKey
    leader={w.settings.settings.keys.leader === "space" ? "Space" : w.settings.settings.keys.leader}
    prefix={w.leader.prefix ?? ""}
    options={w.leaderOptions}
  />
{/if}

<div class="flex h-full flex-col">
<TitleBar
  mode={w.mode}
  space={w.space?.name ?? null}
  screen={w.settingsOpen ? (w.settingsSection === "help" ? "Help" : "Settings") : null}
  screenKey={w.settingsSection === "help" ? "SPC ?" : "SPC ,"}
  onaction={(id) => void run(w, id)}
  onfind={(el) => showMenu(w, "Find", findItems(w), el)}
  onswitchspace={() => openSwitcher(w)}
  onsettings={() => w.toggleSettings()}
/>
<div class="flex min-h-0 flex-1">
  <!-- Settings and Help replace the whole window: the sidebar is hidden, not unmounted. -->
  <div class="contents" hidden={w.settingsOpen}>
    <Sidebar
      bind:this={w.sidebar}
      mode={w.mode}
      expanded={w.sidebarOpen}
      ctx={sidebarCtx}
      onexpand={(open) => {
        w.sidebarOpen = open;
        if (open) void tick().then(() => w.sidebar?.focus());
      }}
    />
  </div>

  <main class="flex min-w-0 flex-1 flex-col bg-chrome-bg" aria-label={current.label}>
    <ToastStack {toasts} />

    {#if w.settingsOpen && w.settings}
      <div class="min-h-0 flex-1">
        {#await loadSettings() then Settings}
        <Settings
          bind:this={w.settingsPane}
          section={w.settingsSection}
          onsection={(next) => (w.settingsSection = next)}
          view={w.settings}
          updates={w.updates}
          spaces={w.spaces}
          space={w.space?.name ?? null}
          onsave={(next) => void w.saveSettings(next)}
          onsavekeys={(keys) => {
            if (!w.settings) return Promise.resolve(null);
            const next = $state.snapshot(w.settings.settings) as SettingsData;
            next.keys = keys;
            return w.saveSettings(next, true);
          }}
          onmcp={(name, access) => setMcpAccess(w, name, access)}
          onspaces={(list) => (w.spaces = list)}
          onprivate={() => {
            void w.reloadSpace();
            w.info.refreshGit();
          }}
          report={(e) => toasts.error(e)}
          notice={(text) => toasts.info(text)}
          onclose={() => (w.settingsOpen = false)}
          onrun={(id) => {
            w.settingsOpen = false;
            void run(w, id);
          }}
        />
        {/await}
      </div>
    {:else if w.space && !w.space.exists}
      <MissingSpace {w} name={w.space.name} path={w.space.path} />
    {:else}
    <div class="flex min-h-0 flex-1 flex-col" hidden={w.mode !== "write"}>
    {#if session.page && w.settings}
      <WriteHeader {w} path={session.page.path} />
      {#if session.conflictShown}
        <div
          role="region"
          aria-label="Changed outside slate"
          class="flex items-center gap-3 border-b border-chrome-border bg-chrome-sidebar px-4 py-2 text-sm"
        >
          <span>{session.page.path} changed outside slate while you were editing. Your edits are kept here, not saved yet.</span>
          <button class="btn btn-secondary btn-sm ml-auto" data-action="conflict.compare" title="See what differs: the disk against your edits" onclick={() => void compareConflict(w)}>Compare <kbd>gd</kbd></button>
          <button class="btn btn-secondary btn-sm" data-action="conflict.reload" onclick={() => void reloadFromDisk(w)}>Reload from disk <kbd>gR</kbd></button>
          <button class="btn btn-secondary btn-sm" data-action="conflict.keep" onclick={() => void keepMyEdits(w)}>Keep my edits <kbd>gK</kbd></button>
        </div>
      {/if}
      <div class="flex min-h-0 flex-1">
        <!-- Hidden, not removed, under "preview only": it holds the Page's text. -->
        <div
          class={["min-w-0 flex-1", w.zen && "mx-auto max-w-[calc(80ch+6rem)]"]}
          hidden={(w.layout === "preview-only" && !w.zen) || w.grillFull}
          data-testid="editor-pane"
          data-pane="editor"
          data-zen={w.zen}
          role="presentation"
          oncontextmenu={(e) => editorMenu(w, e)}
        >
          <Editor
            bind:this={w.editorPane}
            page={session.page}
            editor={w.zen ? { ...w.settings.settings.editor, line_width: 80 } : w.settings.settings.editor}
            showFrontmatter={w.showFrontmatter}
            onchange={(path, text) => session.changed(path, text)}
            onconflictkey={(action) => conflictKey(w, action)}
            onscrollline={(line) => w.scrolled(line)}
            onnormalkey={(e) => w.keys.key(e) || w.jumpBack(e)}
            onstatus={(s) => (w.editorStatus = s)}
            pages={w.space?.pages ?? []}
            onopenlink={(path) => w.openLink(path)}
            ontogglefrontmatter={() => (w.showFrontmatter = !w.showFrontmatter)}
            onimage={(file) => saveImage(w, file)}
            git={w.info.gitInfo}
          />
        </div>
        {#if w.showPreview}
          <div
            class={["min-w-0 flex-1 border-chrome-border", w.layout === "side-by-side" && !w.grillFull && "border-l"]}
            data-pane="preview"
            data-full={w.grillFull ? "true" : undefined}
            bind:this={w.previewHost}
          >
            {#if grillRound?.path === session.page.path && space}
              <GrillForm
                bind:this={w.grillForm}
                space={space.name}
                root={space.path}
                pages={space.pages}
                path={grillRound.path}
                view={grillRound.round}
                report={(e) => toasts.error(e)}
                coreEdit={(paths, run) => session.coreEdit(paths, run)}
                onsendanswers={() => {
                  if (space && grillRound) void agents.sendAnswers(space.name, grillRound.path);
                }}
                sendDisabled={agents.connected === false ? NOT_CONNECTED : null}
                carryingOn={agents.carryingOn(space.name, grillRound.path, grillRound.page)}
              />
            {:else}
              <Preview
                bind:this={w.previewPane}
                text={session.liveText}
                theme={w.settings.settings.appearance.theme}
                font={w.settings.font}
                ontoggle={(line, text) => void session.toggleTask(line, text)}
                path={session.page.path}
                space={w.space?.name ?? null}
                pages={w.space?.pages ?? []}
                onopen={(path) => w.openLink(path)}
                onslate={(link) => api.openLink(link).catch((e) => toasts.error(message(e)))}
                onexternal={(url) => api.openExternal(url).catch((e) => toasts.error(message(e)))}
              />
            {/if}
          </div>
        {/if}
      </div>
    {:else}
      <p class="m-auto text-chrome-muted">Open a Page from the tree.</p>
    {/if}
    </div>
    {#if w.mode !== "write"}
      <section class="flex min-h-0 flex-1 flex-col focus:outline-none" tabindex="-1" data-pane="view" bind:this={w.viewHost}>
        {#if current.view && current.view !== "editor"}
          <current.view bind:this={w.modeView} ctx={modeCtx} />
        {:else if current.load}
          {#await current.load() then View}
            <View bind:this={w.modeView} ctx={modeCtx} />
          {/await}
        {:else}
          <div class="m-auto max-w-md space-y-2 text-center">
            <p>
              <span
                class="rounded px-2 py-0.5 text-sm font-semibold tracking-wide"
                style:background={`var(--modes-${current.id})`}
                style:color="var(--modes-fg)">{current.label}</span
              >
            </p>
            <p>{current.about}</p>
            <p class="text-sm text-chrome-muted">Comes with {current.ticket}. <kbd>SPC 1</kbd> goes back to WRITE.</p>
          </div>
        {/if}
      </section>
    {/if}
    {/if}
  </main>
</div>
{#if agents.sessionsFor}
  <Sessions
    {agents}
    space={agents.sessionsFor.space}
    path={agents.sessionsFor.path}
    onopen={(path) => {
      agents.closeSessions();
      void w.openFromView(path);
    }}
    onclose={() => {
      agents.closeSessions();
      void tick().then(() => w.focusMain());
    }}
  />
{/if}
{#if agents.open}
  <AgentPanel
    bind:this={w.agentPanel}
    {agents}
    onopen={(path) => void w.openFromView(path)}
    onclose={() => {
      agents.open = false;
      void tick().then(() => w.focusMain());
    }}
  />
{/if}
<StatusBar
  onmodemenu={(el) => showMenu(w, "Modes", modeItems(w), el)}
  onbranchmenu={(el) => showMenu(w, "History", branchItems(w), el)}
  mode={current}
  pending={w.leader.prefix === null || !w.settings
    ? null
    : [w.settings.settings.keys.leader === "space" ? "SPC" : w.settings.settings.keys.leader, ...w.leader.prefix].join(" ")}
  space={w.space?.name ?? null}
  git={w.info.git}
  history={w.info.history}
  path={session.page?.path ?? null}
  counts={session.page ? w.info.counts : null}
  editor={session.page ? w.editorStatus : null}
  review={w.mode === "review" && review.loaded
    ? {
        pending: review.pending,
        reverted: review.reverted,
        file: review.index >= 0 ? [review.index + 1, review.entries.length] : null,
        hunk: review.diff?.hunks.length ? [review.hunk + 1, review.diff.hunks.length] : null,
      }
    : null}
  work={w.info.work}
  onwork={(column) => {
    w.boardColumn = column;
    void w.setMode("plan");
  }}
/>
</div>
