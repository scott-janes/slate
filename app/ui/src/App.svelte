<script lang="ts">
  // The app shell, one per window. The window is in an app mode (WRITE,
  // PLAN, REVIEW, INSIGHTS or TODAY: `lib/modes.ts`), switched with SPC 1-5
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
  import { onMount, tick, untrack } from "svelte";
  import {
    api,
    type AgentKind,
    type RunMode,
    type NextStep,
    type AppMode,
    type Backlink,
    type Capture,
    type CaptureTarget,
    type GitState,
    type GrillRound,
    type McpAccess,
    type OpenCounts,
    type Project,
    type PageChanges,
    type PreviewLayout,
    type GlobalAction,
    type Settings as SettingsData,
    type SettingsView,
    type SpaceInfo,
    type SpaceView,
  } from "./lib/api";
  import Editor from "./lib/Editor.svelte";
  import { createFileOps } from "./lib/fileOps";
  import { TodoStore } from "./lib/todoStore.svelte";
  import type { EditorStatus } from "./lib/editor";
  import { type LeaderState, type Pane, createAppKeys, routeKey } from "./lib/keys";
  import { type LeaderHandlers, leaderLabels, leaderStep } from "./lib/leader";
  import { Harpoon } from "./lib/harpoon.svelte";
  import HarpoonMenu from "./lib/HarpoonMenu.svelte";
  import Picker from "./lib/picker/Picker.svelte";
  import Prompt from "./lib/picker/Prompt.svelte";
  import { type Ask, createPickers, windowCommands } from "./lib/picker/commands";
  import type { Command } from "./lib/picker/sources";
  import type { PickerSource } from "./lib/picker/source";
  import { createCopyActions } from "./lib/copy";
  import { base64Of } from "./lib/images";
  import { globalActionOf, showShortcut } from "./lib/shortcuts";
  import { MODES, type ModeContext, type ModeViewExports, modeOf } from "./lib/modes";
  import { PageSession, message } from "./lib/pageSession.svelte";
  import GrillForm from "./lib/grill/GrillForm.svelte";
  import { latest } from "./lib/latest";
  import Preview from "./lib/Preview.svelte";
  import Settings, { type SettingsSection } from "./lib/Settings.svelte";
  import FileToProject from "./lib/FileToProject.svelte";
  import Sidebar from "./lib/sidebar/Sidebar.svelte";
  import type { SidebarContext } from "./lib/sidebar/types";
  import StatusBar from "./lib/StatusBar.svelte";
  import TitleBar from "./lib/TitleBar.svelte";
  import Switcher from "./lib/Switcher.svelte";
  import { applyFont, applyTheme } from "./lib/themes";
  import WhichKey from "./lib/WhichKey.svelte";
  import { AgentStore, NOT_CONNECTED } from "./lib/agent/agents.svelte";
  import AgentPanel from "./lib/agent/AgentPanel.svelte";
  import RunButton from "./lib/agent/RunButton.svelte";
  import { frontmatterEnd } from "./lib/frontmatter";
  import SessionChip from "./lib/agent/SessionChip.svelte";
  import Sessions from "./lib/agent/Sessions.svelte";
  import PresenceBadge from "./lib/agent/PresenceBadge.svelte";
  import QuickCapture from "./lib/QuickCapture.svelte";
  import ToastStack from "./lib/ToastStack.svelte";
  import { Toasts } from "./lib/toasts.svelte";
  import { fuzzySource } from "./lib/picker/source";
  import { ReviewStore } from "./lib/review/reviewStore.svelte";
  import { InsightsStore } from "./lib/insights/insightsStore.svelte";
  import type { GitInfo } from "./lib/gitsigns";
  import ContextMenu from "./lib/ContextMenu.svelte";
  import { type MenuItem, runAction, scopedItem } from "./lib/actions";
  import ArrowLeftIcon from "@lucide/svelte/icons/arrow-left";
  import CopyIcon from "@lucide/svelte/icons/copy";
  import EllipsisIcon from "@lucide/svelte/icons/ellipsis";
  import FocusIcon from "@lucide/svelte/icons/focus";
  import PinIcon from "@lucide/svelte/icons/pin";
  import XIcon from "@lucide/svelte/icons/x";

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
  let grillForm = $state<ReturnType<typeof GrillForm>>();
  /** The open Page's grill round (as its text reads now), shown as a form; null when it isn't one. */
  let grillRound = $state<{ path: string; round: GrillRound } | null>(null);
  const grillReads = latest();
  let showFrontmatter = $state(false);
  let settingsOpen = $state(false);
  /** The section Settings opens at, and the Help topic. */
  let settingsSection = $state<SettingsSection>("appearance");
  let settingsPane = $state<ReturnType<typeof Settings>>();
  /** The plan `f` is filing, and the projects it may go to (null while read). */
  let filing = $state<{ plan: string; projects: Project[] | null } | null>(null);
  /** Bumped after each filing, so the views and sidebars read again. */
  let filed = $state(0);
  /** Errors and notices, as stacked toasts. */
  const toasts = new Toasts();
  /** Quick capture's float is open. */
  let capturing = $state(false);
  /** This window's app mode (kept in the session). */
  let mode = $state<AppMode>("write");
  /** The sidebar expanded (else its rail). */
  let sidebarOpen = $state(true);
  /** Zen: the sidebar down to its rail and the buffer centred, alone. */
  let zen = $state(false);
  /** Whether the sidebar was expanded before zen. */
  let sidebarBeforeZen = true;
  /** The picker's source while it is open. */
  // Raw: a source keeps its own memory (a search to resume), which a proxy would copy.
  let picker = $state.raw<PickerSource | null>(null);
  /** A one-line question (a new Page's title, a template's name) while it is asked. */
  let prompt = $state<Ask | null>(null);
  let harpoonOpen = $state(false);
  /** The Pages linking to the open Page. */
  let backlinks = $state<Backlink[]>([]);
  const backlinkReads = latest();
  /** Pages opened in this window, most recent first. */
  let recent = $state<string[]>([]);
  let leader = $state<LeaderState>({ prefix: null, shown: false });
  /** The layout to go back to when the preview is toggled on again. */
  let shownLayout: PreviewLayout = "side-by-side";
  let editorStatus = $state<EditorStatus | null>(null);
  let git = $state<GitState | null>(null);
  let counts = $state<OpenCounts | null>(null);
  let sidebar = $state<ReturnType<typeof Sidebar>>();
  let previewHost = $state<HTMLElement>();
  let viewHost = $state<HTMLElement>();
  let modeView = $state<ModeViewExports>();
  /** The modes a view opened a Page in WRITE from, most recent last: <C-o> goes back. */
  let jumps = $state<AppMode[]>([]);
  const MAX_JUMPS = 20;

  /** The agent runner: runs, their output, presence (an alternative to Copy for Claude). */
  const agents = new AgentStore({
    report: (e) => toasts.error(e),
    notice: (text) => toasts.info(text),
    wrote: (run, pages) => {
      if (run.space !== space?.name || run.mode !== "headless") return;
      // A grill round the run wrote opens to answer; other Pages open when
      // you are on the Page the run is for.
      const round = [...pages].reverse().find((p) => /\/grill\/[^/]+\.md$/.test(p));
      if (round) void openFromView(round);
      else if (session.page?.path === run.page || session.page?.path === run.plan) void openFromView(pages[pages.length - 1]);
    },
  });
  let agentPanel = $state<ReturnType<typeof AgentPanel>>();

  const session = new PageSession({
    space: () => space?.name ?? null,
    editor: () => editorPane,
    report: (e) => toasts.error(e),
    notice: (text) => toasts.info(text),
    wrote: () => refreshGit(),
  });

  /** REVIEW's state, shared by its view and sidebar. */
  const review = new ReviewStore({
    space: () => space?.name ?? null,
    coreEdit: (paths, run) => session.coreEdit(paths, run),
    report: (e) => toasts.error(e),
    notice: (text) => toasts.info(text),
  });

  /** INSIGHTS' range, Space and tile, shared by its view and sidebar. */
  const insights = new InsightsStore({
    report: (e) => toasts.error(e),
    openItem: (item) => {
      if (item.space === space?.name) void openFromView(item.path, item.line ?? undefined);
      else {
        const link = `slate://${item.space}/open/${item.path.split("/").map(encodeURIComponent).join("/")}`;
        api.openLink(link).catch((e) => toasts.error(message(e)));
      }
    },
    toPlan: () => void setMode("plan"),
    weeklyReview: () => void weeklyReview(),
  });

  /**
   * SPC t w (and INSIGHTS' Weekly review): writes this week's review page
   * through the core, never over one that is there, and opens it in WRITE.
   */
  async function weeklyReview() {
    const name = space?.name;
    if (!name) return;
    try {
      const review = await api.weeklyReview(name);
      if (review.created) await reloadSpace();
      await openFromView(review.path);
      toasts.info(review.created ? `Wrote this week's review: ${review.path}` : `This week's review is already there: opened it as it is`);
    } catch (e) {
      toasts.error(message(e));
    }
  }

  /** The open Page's last commit and blame, for the editor's gitsigns. */
  let gitInfo = $state<GitInfo | null>(null);
  const gitReads = latest();

  function loadGitInfo() {
    const name = space?.name;
    const path = session.page?.path;
    const newest = gitReads.start();
    if (!name || !path || !space?.exists) {
      gitInfo = null;
      return;
    }
    Promise.all([api.pageHead(name, path), api.pageBlame(name, path)]).then(
      ([base, blame]) => {
        if (newest() && session.page?.path === path) gitInfo = { base, blame };
      },
      () => {
        if (newest()) gitInfo = null;
      },
    );
  }

  $effect(() => {
    void session.page?.path;
    void space?.name;
    untrack(loadGitInfo);
  });

  /** SPC g d: REVIEW's diff side by side or inline (in REVIEW). */
  function toggleInline() {
    if (mode !== "review") {
      void setMode("review");
      return;
    }
    review.inline = !review.inline;
  }

  /** SPC g g: the Space's full log, in REVIEW's sidebar. */
  async function showHistory() {
    await setMode("review");
    sidebarOpen = true;
    await tick();
    sidebar?.showSource("history");
    void tick().then(() => sidebar?.focus());
  }

  /** The Board's review action: REVIEW on that Page. */
  async function reviewPage(path: string) {
    await setMode("review");
    await review.select(path);
  }

  onMount(() => {
    api.settings().then((v) => (settings = v), (e) => toasts.error(message(e)));
    api.space().then(
      (v) => {
        space = v;
        mode = v.mode;
        refreshGit();
        if (v.page && v.pages.includes(v.page)) void open(v.page);
      },
      (e) => toasts.error(message(e)),
    );
    loadSpaces();
    const beforeUnload = () => void session.flush();
    window.addEventListener("beforeunload", beforeUnload);
    window.addEventListener("focus", refreshGit);
    const unlisten = api.onPageChanges((changes) => outsideChanges(changes));
    // slate committed: the status bar, gitsigns and REVIEW follow.
    const unlistenHistory = api.onHistory((name) => {
      if (name !== space?.name) return;
      refreshGit();
      loadGitInfo();
    });
    const stopAgents = agents.start();
    // The system-wide quick-capture shortcut brought this window forward.
    const unlistenCapture = api.onQuickCapture(openCapture);
    // Presence fades on its own: look again now and then.
    const presenceTimer = window.setInterval(() => void agents.refreshPresence(), 15_000);
    // A slate:// link for this Space was followed elsewhere: open its Page here.
    const unlistenLinks = api.onOpenLink((path) => void openFollowed(path));
    // The links graph follows every change in the Space, slate's own too.
    const unlistenAll = api.onSpaceChanges((batch) => {
      if (batch.changes.some((c) => c.origin === "outside")) void agents.refreshPresence();
      if (batch.space !== space?.name) return;
      loadBacklinks();
      // A pinned Page gone outside slate is no longer listed.
      if (batch.changes.some((c) => c.kind === "removed" && harpoon.pins.includes(c.path))) void harpoon.load(space.name);
    });
    return () => {
      keys.cancel();
      window.removeEventListener("beforeunload", beforeUnload);
      window.removeEventListener("focus", refreshGit);
      // The window is going away: nothing to do if stopping fails.
      unlisten.then((stop) => stop()).catch(() => {});
      unlistenHistory.then((stop) => stop()).catch(() => {});
      unlistenAll.then((stop) => stop()).catch(() => {});
      unlistenLinks.then((stop) => stop()).catch(() => {});
      stopAgents.then((stop) => stop()).catch(() => {});
      unlistenCapture.then((stop) => stop()).catch(() => {});
      window.clearInterval(presenceTimer);
      void session.flush();
    };
  });

  function loadSpaces() {
    api.spaces().then((v) => (spaces = v), (e) => toasts.error(message(e)));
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

  // A grill round Page previews as a form; it follows the text as typed.
  $effect(() => {
    const path = session.page?.path;
    const text = session.liveText;
    if (!path) {
      grillRound = null;
      return;
    }
    const newest = grillReads.start();
    api.grillRound(text).then(
      (round) => {
        if (newest() && session.page?.path === path) grillRound = round ? { path, round } : null;
      },
      () => {},
    );
  });

  /** Reads the open Page's backlinks, keeping only the newest answer. */
  function loadBacklinks() {
    const name = space?.name;
    const path = session.page?.path;
    const newest = backlinkReads.start();
    if (!name || !path || !space?.exists) {
      backlinks = [];
      return;
    }
    api.backlinks(name, path).then(
      (b) => {
        if (newest()) backlinks = b;
      },
      () => {
        if (newest()) backlinks = [];
      },
    );
  }

  $effect(() => {
    void session.page?.path;
    void space?.name;
    loadBacklinks();
  });

  // The pins are the Space's: read again when the window shows another.
  $effect(() => {
    const name = space?.exists ? space.name : null;
    if (name !== harpoon.space) void harpoon.load(name);
  });

  /** Reads the Space again (its Pages and folders), unless the window has moved on. */
  async function reloadSpace() {
    const name = space?.name;
    try {
      const v = await api.space();
      if (space?.name === name) space = v;
    } catch (e) {
      toasts.error(message(e));
    }
  }

  /** Pages changed outside slate: refresh the tree, and let the open Page follow. */
  function outsideChanges(batch: PageChanges) {
    if (batch.space !== space?.name) return;
    refreshGit();
    const changes = batch.changes.filter((c) => c.origin === "outside");
    if (changes.some((c) => c.kind !== "changed")) void reloadSpace();
    void session.outside(batch.space, changes);
  }

  // The mode's colour: the tab underline, lualine's block and the focus ring.
  $effect(() => {
    document.documentElement.style.setProperty("--mode", `var(--modes-${mode})`);
  });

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
      toasts.error(message(e));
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
    toasts.error(null);
    skippedCreate = false;
    editorStatus = null;
    recent = [];
    pickers.forgetSearch();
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
      toasts.error(null);
    } catch (e) {
      toasts.error(`Couldn't create the Space: ${message(e)}`);
    }
  }

  async function setMcpAccess(name: string, access: McpAccess) {
    try {
      spaces = await api.setMcpAccess(name, access);
      toasts.error(null);
    } catch (e) {
      toasts.error(`Couldn't change MCP access: ${message(e)}`);
    }
  }

  const layout = $derived(settings?.settings.preview.layout ?? "side-by-side");
  /** The preview shows beside (or instead of) the editor; zen hides it. */
  const showPreview = $derived(layout !== "hidden" && !zen);
  /** The open Page is a grill round (its preview is the grill form). */
  const onGrillRound = $derived(!!grillRound && grillRound.path === session.page?.path);
  /** The open grill round's open questions: while there are some, there is nothing to run, only to answer. */
  const roundOpen = $derived(onGrillRound ? (grillRound?.round.questions.filter((q) => q.state === "open").length ?? 0) : 0);
  /** A grill round shows its raw markdown beside the form (the Raw toggle); else the form fills WRITE. */
  let grillRaw = $state(false);
  const grillFull = $derived(onGrillRound && showPreview && !grillRaw);

  // A grill round's form fills WRITE: it takes the focus from the hidden editor.
  $effect(() => {
    if (!grillFull || mode !== "write") return;
    untrack(() => void tick().then(() => grillForm?.focus()));
  });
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

  /** Shows `next` in this window, keeping the open Page, and records it for the session. */
  async function setMode(next: AppMode) {
    if (next === mode) return;
    mode = next;
    // Only for the next session: nothing to show if it isn't recorded.
    api.setMode(next).catch(() => {});
    await tick();
    if (next === "write" && session.page) editorPane?.focus();
    else if (next !== "write") viewHost?.focus();
  }

  function toggleSidebar() {
    const host = document.querySelector("[aria-label=Sidebar]");
    if (sidebarOpen && host?.contains(document.activeElement)) focusMain();
    sidebarOpen = !sidebarOpen;
    if (sidebarOpen) void tick().then(() => sidebar?.focus());
  }

  function toggleZen() {
    if (zen) {
      zen = false;
      sidebarOpen = sidebarBeforeZen;
    } else {
      sidebarBeforeZen = sidebarOpen;
      zen = true;
      sidebarOpen = false;
      focusMain();
    }
  }

  /** Focuses what the mode shows: the editor (or a grill round's form) in WRITE, else the mode's view. */
  function focusMain() {
    if (mode === "write" && grillFull) grillForm?.focus();
    else if (mode === "write") editorPane?.focus();
    else viewHost?.focus();
  }

  /** <C-o> in WRITE: back to the mode a view opened the Page from. True if taken. */
  function jumpBack(e: KeyboardEvent): boolean {
    if (!e.ctrlKey || e.metaKey || e.altKey || e.shiftKey || e.key !== "o") return false;
    return goBack();
  }

  /** Back to the mode a view opened the Page from (<C-o>, and WRITE's back button). */
  function goBack(): boolean {
    if (mode !== "write" || !jumps.length) return false;
    const back = jumps[jumps.length - 1];
    jumps = jumps.slice(0, -1);
    void setMode(back);
    return true;
  }

  /** Opens a Page from a mode's view (at `line`) in WRITE, remembering where it came from. */
  async function openFromView(path: string, line?: number) {
    if (mode !== "write") jumps = [...jumps, mode].slice(-MAX_JUMPS);
    await open(path);
    if (session.page?.path !== path) return;
    await setMode("write");
    if (line) {
      await tick();
      editorPane?.goToLine(line);
    }
  }

  /** Opens a Page from the picker, a pin or a link: in place in WRITE, else in WRITE with <C-o> back; at `line` if given. */
  async function openAnywhere(path: string, line?: number) {
    if (mode !== "write") return openFromView(path, line);
    await open(path);
    await tick();
    if (line && session.page?.path === path) editorPane?.goToLine(line);
    editorPane?.focus();
  }

  /** The picker's <c-q>: `paths` become this window's Buffers list, shown in WRITE's sidebar, and the first opens. */
  async function openAsBuffers(paths: string[]) {
    await openAnywhere(paths[0]);
    if (session.page?.path !== paths[0]) return;
    recent = [...paths];
    sidebarOpen = true;
    await tick();
    sidebar?.showSource("buffers");
  }

  /** A link to `path` was followed (the preview, or `gd`). */
  function openLink(path: string) {
    if (!space?.pages.includes(path)) {
      toasts.error(`There's no Page ${path} yet`);
      return;
    }
    void openAnywhere(path);
  }

  /** A `slate://` link to `path` in this Space was followed outside the window: open it in WRITE. */
  async function openFollowed(path: string) {
    if (!space?.pages.includes(path)) await reloadSpace();
    await openAnywhere(path);
  }

  const copy = createCopyActions({
    session,
    space: () => space?.name ?? null,
    mode: () => mode,
    report: (e) => toasts.error(e),
    notice: (text) => toasts.info(text),
    root: () => space?.path ?? null,
    takeSelection: () => editorPane?.takeSelection() ?? null,
  });

  /** A pasted or dropped image: saved beside the open Page through the core; its link, or null (and why). */
  async function saveImage(file: File): Promise<string | null> {
    const name = space?.name;
    const path = session.page?.path;
    if (!name || !path) return null;
    const subtype = file.type.replace(/^image\//, "").toLowerCase();
    const ext = subtype === "jpeg" ? "jpg" : subtype;
    try {
      const link = await api.saveImage(name, path, ext, await base64Of(file));
      toasts.error(null);
      return link;
    } catch (e) {
      toasts.error(message(e));
      return null;
    }
  }

  /** Opens quick capture (⌘⇧Space, here or from any app), over anything else open. */
  function openCapture() {
    keys.cancel();
    harpoonOpen = false;
    prompt = null;
    picker = null;
    capturing = true;
  }

  /** Quick capture saved: says where, and shows it if it is this Space. */
  function captured(target: CaptureTarget, kind: Capture["kind"]) {
    capturing = false;
    const where = target.space === space?.name ? target.path : `${target.space}/${target.path}`;
    toasts.info(kind === "todo" ? `Added to ${where}` : `Saved ${where}`);
    if (target.space === space?.name) {
      void reloadSpace();
      void todos.load();
    }
    void tick().then(focusMain);
  }

  function showPicker(source: PickerSource) {
    keys.cancel();
    harpoonOpen = false;
    prompt = null;
    picker = source;
  }

  function closePicker() {
    picker = null;
    void tick().then(() => {
      if (!picker && !prompt && !harpoonOpen && !filing) focusMain();
    });
  }

  /** Asks a one-line question; `submit` gets the answer. */
  function ask(next: Ask) {
    keys.cancel();
    picker = null;
    prompt = next;
  }

  function closePrompt() {
    prompt = null;
    void tick().then(() => {
      if (!picker && !prompt && !harpoonOpen && !filing) focusMain();
    });
  }

  function jumpToPin(n: number) {
    const path = harpoon.at(n);
    if (!path) toasts.error(`No pin ${n}: SPC h a pins the open Page`);
    else openLink(path);
  }

  /** What the global shortcuts do (`[keys.shortcuts]`). */
  const globalHandlers: Record<GlobalAction, () => void> = {
    "quick-switcher": () => pickers.quickSwitcher(),
    "command-palette": () => pickers.commandPalette(),
    "quick-capture": openCapture,
    "toggle-preview": togglePreview,
    "run-agent": () => void runAgent(null),
  };

  /** Runs the open Page's next sw step with `agent` (else the default), in `mode` (else the step's): SPC a a, ⌘↵, SPC a s, the header's Run button. */
  async function runAgent(agent: AgentKind | null, mode: RunMode | null = null) {
    const name = space?.name;
    const path = session.page?.path;
    if (!name || !path) {
      toasts.error("Open a Page to run an agent on it");
      return;
    }
    await session.flush();
    await agents.run(name, path, agent, mode);
  }

  /** A Page's frontmatter: the run button reads the next step again when it changes. */
  const frontmatterOf = (text: string) => text.slice(0, frontmatterEnd(text) ?? 0);

  /** SPC a s: pick the agent (a Telescope list), then run. */
  function pickAgent() {
    showPicker(
      fuzzySource({
        title: "Run with",
        noun: "agents",
        placeholder: "Agent",
        items: () => [
          { id: "claude", text: "Claude Code", detail: "claude" },
          { id: "opencode", text: "OpenCode", detail: "opencode" },
        ],
        open: (item) => void runAgent(item.id as AgentKind),
      }),
    );
  }

  function toggleAgentPanel() {
    agents.open = !agents.open;
    void tick().then(() => (agents.open ? agentPanel?.focus() : focusMain()));
  }

  /** Opens Settings at `section` (focused, so its keys work); closes it if it shows that already. */
  async function openSettings(section: SettingsSection, toggle = true) {
    if (settingsOpen && toggle && settingsSection === section) {
      settingsOpen = false;
      void tick().then(focusMain);
      return;
    }
    keys.cancel();
    settingsSection = section;
    settingsOpen = true;
    await tick();
    await settingsPane?.show(section);
    settingsPane?.focus();
  }

  /** Opens Settings at the Keybindings screen. */
  function openKeybindings() {
    void openSettings("keybindings", false);
  }

  function toggleSettings() {
    if (settingsOpen) {
      settingsOpen = false;
      void tick().then(focusMain);
    } else void openSettings("appearance", false);
  }

  /** A plan `f` can file: a plan.md, or a Page in the Inbox. */
  const fileable = (path: string) => path.endsWith("/plan.md") || /^[iI]nbox\//.test(path);

  /** `f`: asks which project to file the plan at `path` to. */
  function fileToProject(path: string | null) {
    const name = space?.name;
    if (!name) return;
    if (!path || !fileable(path)) {
      toasts.error("f files a plan to a project: a plan.md, or a plan or note in the Inbox");
      return;
    }
    keys.cancel();
    picker = null;
    filing = { plan: path, projects: null };
    api.projects(name).then(
      (projects) => {
        if (filing?.plan === path) filing = { plan: path, projects };
      },
      (e) => toasts.error(message(e)),
    );
  }

  async function fileTo(project: string) {
    const plan = filing?.plan;
    filing = null;
    if (!plan) return;
    const to = await files.filePlan(plan, project);
    if (to) filed++;
    await tick();
    focusMain();
  }

  /** The open Page's next step, as its Run button says it (null: none). */
  let openStep = $state<NextStep | null>(null);

  /** The palette's run commands: the Run button's label (slate-core's) with SPC a a's keys, and the plan's Sessions. */
  function runCommands(): Command[] {
    const keys = settings?.settings.keys;
    const leader = keys?.leader === "space" ? "SPC" : (keys?.leader ?? "SPC");
    const bound = keys?.leader_bindings["agent-run"];
    const list: Command[] = [];
    if (openStep)
      list.push({
        id: "run-next-step",
        label: `Run ▸ ${openStep.label}`,
        keys: bound ? [`${leader} ${[...bound].join(" ")}`] : [],
        ready: true,
        run: () => void runAgent(null),
      });
    const page = session.page?.path;
    if (space && page && /(^|\/)plan\.md$/.test(page))
      list.push({ id: "plan-sessions", label: "Sessions of this plan", keys: [], ready: true, run: () => agents.openSessions(space!.name, page) });
    return list;
  }

  const extraCommands = () => [
    ...runCommands(),
    ...windowCommands({
      openKeybindings,
      fileToProject: () => fileToProject(session.page?.path ?? null),
      openSwitcher,
      toggleFrontmatter: () => (showFrontmatter = !showFrontmatter),
      newPage: () => pickers.newPage(),
      page: () => session.page?.path ?? null,
      files,
      runGrill: (action) => mode === "write" && !!grillRound && !!grillForm?.run(action),
      ask,
      closePrompt,
      report: (e) => toasts.error(e),
    }),
  ];

  const pickers = createPickers({
    current: () => picker,
    show: showPicker,
    close: closePicker,
    ask,
    closePrompt,
    space: () => space?.name ?? null,
    pages: () => space?.pages ?? [],
    recent: () => pageList,
    read: (path) => (space ? api.readPage(space.name, path) : Promise.resolve("")),
    open: (path, line) => void openAnywhere(path, line),
    openList: (paths) => void openAsBuffers(paths),
    reload: reloadSpace,
    report: (e) => toasts.error(e),
    notice: (text) => toasts.info(text),
    settings: () => settings?.settings ?? null,
    labels: () => labels,
    get leaderHandlers() {
      return leaderHandlers;
    },
    extra: extraCommands,
  });

  /** The leader actions' and groups' labels, from slate-core. */
  const labels = $derived(leaderLabels(settings));

  /** What each built leader action does (the actions are slate-core's `LeaderAction`s). */
  const leaderHandlers: LeaderHandlers = {
    board: () => void setMode("plan"),
    today: () => void setMode("today"),
    "toggle-tree": toggleSidebar,
    "quick-switcher": () => pickers.quickSwitcher(),
    "recent-pages": () => pickers.recentPages(),
    search: () => pickers.search(),
    "resume-search": () => pickers.resumeSearch(),
    "command-palette": () => pickers.commandPalette(),
    "new-from-template": () => pickers.newFromTemplate(),
    "new-template": () => pickers.newTemplate(),
    "harpoon-add": () => void harpoon.add(session.page?.path ?? null),
    "harpoon-menu": () => {
      keys.cancel();
      picker = null;
      harpoonOpen = true;
    },
    "harpoon-1": () => jumpToPin(1),
    "harpoon-2": () => jumpToPin(2),
    "harpoon-3": () => jumpToPin(3),
    "harpoon-4": () => jumpToPin(4),
    "close-page": () => void closePage(),
    "toggle-preview": togglePreview,
    "copy-link": () => void copy.copyLink(),
    "copy-file-ref": () => void copy.copyFileRef(),
    "copy-code": () => void copy.copyCode(),
    "copy-for-claude": () => void copy.copyForClaude(),
    zen: toggleZen,
    settings: () => void openSettings("appearance"),
    help: () => void openSettings("help"),
    "agent-run": () => void runAgent(null),
    "agent-pick": pickAgent,
    "agent-panel": toggleAgentPanel,
    "diff-inline": toggleInline,
    "weekly-review": () => void weeklyReview(),
    history: () => void showHistory(),
    ...Object.fromEntries(MODES.map((m) => [m.action, () => void setMode(m.id)])),
  };

  /**
   * Runs action `id` (the registry's, `lib/actions.ts`): a leader action's
   * handler, a global one's, or a view's key pressed from `from`. What the
   * title and status bars, the WRITE header and the menus call.
   */
  function run(id: string, from?: EventTarget | null): boolean {
    return runAction(id, { leader: leaderHandlers, global: globalHandlers, from });
  }

  /** A leader action's keys as hints write them (`SPC f f`), "" when unbound. */
  function leaderKeysOf(id: string): string {
    const k = settings?.settings.keys;
    const bound = k?.leader_bindings[id];
    if (!bound) return "";
    return `${k?.leader === "space" ? "SPC" : k?.leader} ${[...bound].join(" ")}`;
  }

  /** A menu item for leader action `id`: slate-core's label, its keys, its handler. */
  const leaderItem = (id: string, more: Partial<MenuItem> = {}): MenuItem => ({
    action: id,
    label: labels.actions[id] ?? id,
    keys: leaderKeysOf(id),
    disabled: !(id in leaderHandlers),
    run: () => run(id),
    ...more,
  });

  /** A menu the window shows (the title and status bars', WRITE's header, the editor's), and where. */
  let appMenu = $state<{ label: string; items: MenuItem[]; x: number; y: number; back: HTMLElement | null } | null>(null);

  /** Shows a menu under `el` (a button), or at the pointer. */
  function showMenu(label: string, items: MenuItem[], at: HTMLElement | { x: number; y: number }) {
    keys.cancel();
    const back = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const where = at instanceof HTMLElement ? at.getBoundingClientRect() : null;
    appMenu = where ? { label, items, x: where.left, y: where.bottom + 4, back } : { label, items, ...(at as { x: number; y: number }), back };
  }

  function closeMenu() {
    const back = appMenu?.back;
    appMenu = null;
    if (back?.isConnected) back.focus();
  }

  /** The title bar's Find menu: the pickers. */
  const findItems = () => ["quick-switcher", "search", "recent-pages", "resume-search", "command-palette"].map((id) => leaderItem(id));
  /** The status bar's mode block: the modes, then the window's panels. */
  const modeItems = (): MenuItem[] => [
    ...MODES.map((m) => leaderItem(m.action, { disabled: false })),
    leaderItem("command-palette", { separator: true }),
    leaderItem("toggle-tree"),
    leaderItem("agent-panel"),
    leaderItem("help"),
  ];
  /** The status bar's branch: the history. */
  const branchItems = (): MenuItem[] => [leaderItem("history"), leaderItem("mode-review"), leaderItem("diff-inline")];
  /** WRITE's Copy menu. */
  const copyItems = () => ["copy-link", "copy-file-ref", "copy-code", "copy-for-claude"].map((id) => leaderItem(id));
  /** WRITE's ⋯ menu: the rest of the open Page's actions. */
  const moreItems = (): MenuItem[] => [
    leaderItem("harpoon-add"),
    leaderItem("harpoon-menu"),
    leaderItem("agent-pick", { separator: true }),
    leaderItem("agent-panel"),
    leaderItem("new-from-template", { separator: true }),
    leaderItem("close-page", { separator: true }),
  ];

  /** The editor's right-click: its link (gd), the copies, pin, close. */
  function editorMenu(e: MouseEvent) {
    if (!editorPane) return;
    e.preventDefault();
    editorPane.pointAt(e.clientX, e.clientY, e.target);
    const items: MenuItem[] = [];
    if (editorPane.linkUnderCursor())
      items.push({ ...scopedItem("editor.follow-link", () => null), run: () => void editorPane?.followLinkAtCursor() });
    items.push(
      leaderItem("copy-file-ref", { separator: items.length > 0 }),
      leaderItem("copy-code"),
      leaderItem("copy-link"),
      leaderItem("copy-for-claude"),
      leaderItem("harpoon-add", { separator: true }),
      leaderItem("close-page"),
    );
    showMenu("Editor menu", items, { x: e.clientX, y: e.clientY });
  }

  const harpoon = new Harpoon({
    report: (e) => toasts.error(e),
    notice: (text) => toasts.info(text),
  });

  const todos = new TodoStore({
    coreEdit: (paths, run) => session.coreEdit(paths, run),
    report: (e) => toasts.error(e),
    root: (name) => (space?.name === name ? space.path : null),
  });

  const files = createFileOps({
    session,
    space: () => space?.name ?? null,
    refresh: async () => {
      await reloadSpace();
      refreshGit();
    },
    report: (e) => toasts.error(e),
    notice: (text) => toasts.info(text),
    open: (path) => open(path),
    moved: (from, to) => {
      recent = to === null ? recent.filter((p) => p !== from) : recent.map((p) => (p === from ? to : p));
      // The core moved or dropped the Page's pin with it.
      if (harpoon.pins.includes(from)) void harpoon.load(space?.name ?? null);
    },
    closed: () => {
      editorStatus = null;
      // Only for the next session: nothing to show if it isn't recorded.
      api.setOpenPage(null).catch(() => {});
    },
  });

  const sidebarCtx: SidebarContext = {
    get space() {
      return space;
    },
    agents,
    get git() {
      return git;
    },
    get buffers() {
      return recent;
    },
    get current() {
      return session.page?.path ?? null;
    },
    get backlinks() {
      return backlinks;
    },
    harpoon,
    // From another mode's sidebar, a Page opens in WRITE (and <C-o> comes back).
    open: async (path, line) => {
      if (mode !== "write") return openFromView(path, line);
      await open(path);
      if (line && session.page?.path === path) {
        await tick();
        editorPane?.goToLine(line);
      }
    },
    coreEdit: (paths, run) => session.coreEdit(paths, run),
    todos,
    report: (e) => toasts.error(e),
    files,
    fileToProject,
    copyLink: (path) => copy.linkOf(path),
    run: (id) => void run(id),
    leaderItem: (id, more) => leaderItem(id, more),
    openSettings: (section) => void openSettings(section, false),
    get filed() {
      return filed;
    },
    review,
    insights,
  };

  const modeCtx: ModeContext = {
    get space() {
      return space?.name ?? null;
    },
    get root() {
      return space?.path ?? null;
    },
    get pages() {
      return space?.pages ?? [];
    },
    get page() {
      return session.page?.path ?? null;
    },
    openPage: (path, line) => openFromView(path, line),
    createPage: (path) => sidebarCtx.files.createPage(path),
    setMode: (next) => void setMode(next),
    coreEdit: (paths, run) => session.coreEdit(paths, run),
    todos,
    harpoon,
    report: (e) => toasts.error(e),
    agents,
    fileToProject,
    copyLink: (path) => copy.linkOf(path),
    copyForClaude: (path) => copy.forClaudeOf(path),
    run: (id) => void run(id),
    shortcut: (action) => {
      const keys = settings?.settings.keys.shortcuts[action];
      return keys ? showShortcut(keys) : null;
    },
    get filed() {
      return filed;
    },
    review,
    reviewPage: (path) => void reviewPage(path),
    insights,
  };

  const current = $derived(modeOf(mode));

  const leaderOptions = $derived.by(() => {
    if (leader.prefix === null || !settings) return null;
    const step = leaderStep(settings.settings.keys, leader.prefix, leaderHandlers, labels);
    return step.kind === "pending" ? step.options : null;
  });

  /** The panes on screen: one row, left to right. */
  function panes(): Pane[][] {
    const page = session.page;
    const row: Pane[] = [];
    if (sidebarOpen) row.push("tree");
    if (mode !== "write") row.push("view");
    else {
      if (page && (layout !== "preview-only" || zen)) row.push("editor");
      if (page && showPreview) row.push("preview");
    }
    return [row];
  }

  function focusPane(pane: Pane) {
    if (pane === "editor") editorPane?.focus();
    else if (pane === "preview")
      previewHost?.querySelector<HTMLElement>("[data-testid=preview], [data-testid=grill-form]")?.focus();
    else if (pane === "view") viewHost?.focus();
    else sidebar?.focus();
  }

  const keys = createAppKeys({
    settings: () => settings?.settings ?? null,
    labels: () => labels,
    handlers: leaderHandlers,
    panes,
    focus: focusPane,
    onleader: (state) => (leader = state),
  });

  function scrolled(line: number) {
    if (settings?.settings.preview.scroll_sync && layout === "side-by-side") previewPane?.scrollToLine(line);
  }

  /** Saves the settings; returns the core's refusal, if any (also shown unless `quiet`). */
  async function saveSettings(next: SettingsData, quiet = false): Promise<string | null> {
    try {
      settings = await api.saveSettings(next);
      toasts.error(null);
      void agents.refreshConnected();
      return null;
    } catch (e) {
      if (!quiet) toasts.error(`Couldn't save settings: ${message(e)}`);
      return message(e);
    }
  }

  function keydown(e: KeyboardEvent) {
    routeKey(e, {
      toggleSettings,
      help: () => void openSettings("help"),
      toggleSwitcher: () => {
        if (!switcherOpen) loadSpaces();
        switcherOpen = !switcherOpen;
      },
      shortcut: (e) => {
        const action = settings ? globalActionOf(e, settings.settings.keys.shortcuts) : null;
        if (!action) return false;
        globalHandlers[action]();
        return true;
      },
      overlayOpen: () =>
        switcherOpen || !!picker || !!prompt || harpoonOpen || !!filing || capturing || !!agents.sessionsFor || !!appMenu,
      app: (e) => keys.key(e),
      jumpBack,
      sidebar: (e) => (sidebar?.key(e) ?? false) || helpKey(e),
      view:
        mode === "write"
          ? grillForm && grillRound
            ? { host: previewHost, key: (e) => !!grillForm?.has(e.target) && grillForm.key(e) }
            : null
          : !modeView
            ? null
            : { host: viewHost, key: (e) => (modeView?.key(e) ?? false) || helpKey(e) },
    });
  }

  /** `?` in a sidebar or view (not while typing): Help, where every key is listed (the hint footers show six). */
  function helpKey(e: KeyboardEvent): boolean {
    if (e.key !== "?" || e.metaKey || e.ctrlKey || e.altKey) return false;
    const t = e.target as HTMLElement | null;
    if (t?.closest("input, textarea, select, [contenteditable=true]")) return false;
    void openSettings("help");
    return true;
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

{#if picker}
  {#key picker}
    <Picker source={picker} onclose={closePicker} />
  {/key}
{/if}

{#if prompt}
  <Prompt
    title={prompt.title}
    label={prompt.label}
    hint={prompt.hint}
    initial={prompt.value}
    onsubmit={prompt.submit}
    onclose={closePrompt}
  />
{/if}

{#if capturing}
  <QuickCapture
    space={space?.name ?? null}
    onsaved={captured}
    onclose={() => {
      capturing = false;
      void tick().then(focusMain);
    }}
  />
{/if}

{#if filing}
  <FileToProject
    plan={filing.plan}
    projects={filing.projects}
    onfile={(project) => void fileTo(project)}
    onclose={() => {
      filing = null;
      void tick().then(focusMain);
    }}
  />
{/if}

{#if harpoonOpen}
  <HarpoonMenu
    {harpoon}
    onopen={(path) => {
      harpoonOpen = false;
      openLink(path);
    }}
    onclose={() => {
      harpoonOpen = false;
      void tick().then(focusMain);
    }}
  />
{/if}

{#if appMenu}
  <ContextMenu label={appMenu.label} items={appMenu.items} x={appMenu.x} y={appMenu.y} onclose={closeMenu} />
{/if}

{#if leader.shown && leaderOptions && settings}
  <WhichKey
    leader={settings.settings.keys.leader === "space" ? "Space" : settings.settings.keys.leader}
    prefix={leader.prefix ?? ""}
    options={leaderOptions}
  />
{/if}

<div class="flex h-full flex-col">
<TitleBar
  {mode}
  space={space?.name ?? null}
  screen={settingsOpen ? (settingsSection === "help" ? "Help" : "Settings") : null}
  screenKey={settingsSection === "help" ? "SPC ?" : "SPC ,"}
  onaction={(id) => void run(id)}
  onfind={(el) => showMenu("Find", findItems(), el)}
  onswitchspace={openSwitcher}
  onsettings={toggleSettings}
/>
<div class="flex min-h-0 flex-1">
  <!-- Settings and Help replace the whole window: the sidebar is hidden, not unmounted. -->
  <div class="contents" hidden={settingsOpen}>
    <Sidebar
      bind:this={sidebar}
      {mode}
      expanded={sidebarOpen}
      ctx={sidebarCtx}
      onexpand={(open) => {
        sidebarOpen = open;
        if (open) void tick().then(() => sidebar?.focus());
      }}
    />
  </div>

  <main class="flex min-w-0 flex-1 flex-col bg-chrome-bg" aria-label={current.label}>
    <ToastStack {toasts} />

    {#if settingsOpen && settings}
      <div class="min-h-0 flex-1">
        <Settings
          bind:this={settingsPane}
          section={settingsSection}
          onsection={(next) => (settingsSection = next)}
          view={settings}
          {spaces}
          onsave={saveSettings}
          onsavekeys={(keys) => {
            if (!settings) return Promise.resolve(null);
            const next = $state.snapshot(settings.settings) as SettingsData;
            next.keys = keys;
            return saveSettings(next, true);
          }}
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
            <button class="btn btn-primary" onclick={createSpace}>
              Create it (git init)
            </button>
            <button class="btn btn-quiet" onclick={() => (skippedCreate = true)}>
              Skip
            </button>
          </div>
        </div>
      {/if}
    {:else}
    <div class="flex min-h-0 flex-1 flex-col" hidden={mode !== "write"}>
    {#if session.page && settings}
      <header class="flex h-10 shrink-0 items-center gap-3 border-b border-chrome-border px-4 text-sm">
        {#if jumps.length}
          <button
            class="btn btn-quiet btn-sm"
            data-action="jump-back"
            title="Back to {modeOf(jumps[jumps.length - 1]).label} (<C-o>)"
            onclick={goBack}
          >
            <ArrowLeftIcon size={14} strokeWidth={1.5} aria-hidden="true" />{modeOf(jumps[jumps.length - 1]).label}
          </button>
        {/if}
        <!-- The folders give way first; the file name always shows whole. -->
        <span class="flex min-w-0 items-center gap-1 overflow-hidden font-mono text-xs" title={session.page.path} data-testid="breadcrumb">
          {#each session.page.path.split("/") as part, i (i)}
            {#if i > 0}<span class="shrink-0 text-chrome-muted" aria-hidden="true">›</span>{/if}
            <span class={i === session.page.path.split("/").length - 1 ? "shrink-0 whitespace-nowrap text-chrome-fg" : "min-w-0 truncate text-chrome-muted"}>{part}</span>
          {/each}
        </span>
        <PresenceBadge presence={agents.presence} space={space?.name ?? null} path={session.page.path} />
        {#if space && /(^|\/)plan\.md$/.test(session.page.path)}
          <SessionChip {agents} space={space.name} path={session.page.path} />
        {/if}
        {#if /^[iI]nbox\//.test(session.page.path)}
          <button class="badge hover:bg-chrome-hover" data-unfiled title="File to project (f in the Files list, or the palette)" onclick={() => fileToProject(session.page?.path ?? null)}>
            <span class="badge-dot" aria-hidden="true"></span>Unfiled
          </button>
        {/if}
        <span class="text-xs text-chrome-muted" aria-live="polite">{session.saveState === "saved" ? "Saved" : session.saveState === "saving" ? "Saving…" : "Edited"}</span>
        {#if zen}<span class="text-xs text-chrome-muted">zen <kbd>SPC z</kbd></span>{/if}
        <div class="ml-auto flex items-center">
          {#if space && roundOpen}
            <span class="text-xs whitespace-nowrap text-chrome-muted" data-testid="run-waiting" title="Answer the round's questions, then Send answers"
              >Answer {roundOpen} {roundOpen === 1 ? "question" : "questions"}</span
            >
          {:else if space}
            <RunButton
              {agents}
              space={space.name}
              path={session.page.path}
              revision={frontmatterOf(session.liveText)}
              onrun={(agent, mode) => void runAgent(agent, mode ?? null)}
              oncopy={() => void copy.copyForClaude()}
              onstep={(step) => (openStep = step)}
            />
          {/if}
        </div>
        <div class="segmented" role="group" aria-label="Layout">
          {#each LAYOUTS as l (l.id)}
            <button aria-pressed={layout === l.id} data-action={l.id === "side-by-side" ? "toggle-preview" : undefined} onclick={() => setLayout(l.id)}>
              {l.label}
            </button>
          {/each}
        </div>
        {#if onGrillRound}
          <div class="segmented">
            <button aria-pressed={grillRaw} onclick={() => (grillRaw = !grillRaw)}>Raw markdown</button>
          </div>
        {/if}
        <button class="btn btn-quiet btn-sm" aria-pressed={showFrontmatter} onclick={() => (showFrontmatter = !showFrontmatter)}>
          {showFrontmatter ? "Hide frontmatter" : "Show frontmatter"}
        </button>
        <span class="flex items-center gap-0.5" role="group" aria-label="Page actions">
          <button class="titlebar-icon" data-action="zen" aria-label="Zen" aria-pressed={zen} title="Zen ({leaderKeysOf('zen')})" onclick={() => run("zen")}>
            <FocusIcon size={14} strokeWidth={1.5} />
          </button>
          <button class="titlebar-icon" data-action="harpoon-add" aria-label="Pin this Page" title="Pin this Page ({leaderKeysOf('harpoon-add')})" onclick={() => run("harpoon-add")}>
            <PinIcon size={14} strokeWidth={1.5} />
          </button>
          <button
            class="titlebar-icon"
            aria-label="Copy"
            aria-haspopup="menu"
            title="Copy link, reference, code block, for Claude ({leaderKeysOf('copy-link')} …)"
            onclick={(e) => showMenu("Copy", copyItems(), e.currentTarget)}
          >
            <CopyIcon size={14} strokeWidth={1.5} />
          </button>
          <button class="titlebar-icon" aria-label="More Page actions" aria-haspopup="menu" title="Pin, agents, templates, close" onclick={(e) => showMenu("Page", moreItems(), e.currentTarget)}>
            <EllipsisIcon size={14} strokeWidth={1.5} />
          </button>
          <button class="titlebar-icon" data-action="close-page" aria-label="Close Page" title="Close Page ({leaderKeysOf('close-page')})" onclick={() => run("close-page")}>
            <XIcon size={14} strokeWidth={1.5} />
          </button>
        </span>
      </header>
      {#if session.conflict?.path === session.page.path}
        <div
          role="region"
          aria-label="Changed outside slate"
          class="flex items-center gap-3 border-b border-chrome-border bg-chrome-sidebar px-4 py-2 text-sm"
        >
          <span>{session.page.path} changed outside slate while you were editing. Your edits are kept here, not saved yet.</span>
          <button class="btn btn-secondary btn-sm ml-auto" onclick={() => void session.reloadFromDisk()}>Reload from disk</button>
          <button class="btn btn-secondary btn-sm" onclick={() => void session.keepMyEdits()}>Keep my edits</button>
        </div>
      {/if}
      <div class="flex min-h-0 flex-1">
        <!-- Hidden, not removed, under "preview only": it holds the Page's text. -->
        <div
          class={["min-w-0 flex-1", zen && "mx-auto max-w-[calc(80ch+6rem)]"]}
          hidden={(layout === "preview-only" && !zen) || grillFull}
          data-testid="editor-pane"
          data-pane="editor"
          data-zen={zen}
          role="presentation"
          oncontextmenu={editorMenu}
        >
          <Editor
            bind:this={editorPane}
            page={session.page}
            editor={zen ? { ...settings.settings.editor, line_width: 80 } : settings.settings.editor}
            {showFrontmatter}
            onchange={(path, text) => session.changed(path, text)}
            onscrollline={scrolled}
            onnormalkey={(e) => keys.key(e) || jumpBack(e)}
            onstatus={(s) => (editorStatus = s)}
            pages={space?.pages ?? []}
            onopenlink={openLink}
            onimage={saveImage}
            git={gitInfo}
          />
        </div>
        {#if showPreview}
          <div
            class={["min-w-0 flex-1 border-chrome-border", layout === "side-by-side" && !grillFull && "border-l"]}
            data-pane="preview"
            data-full={grillFull ? "true" : undefined}
            bind:this={previewHost}
          >
            {#if grillRound?.path === session.page.path && space}
              <GrillForm
                bind:this={grillForm}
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
              />
            {:else}
              <Preview
                bind:this={previewPane}
                text={session.liveText}
                theme={settings.settings.appearance.theme}
                font={settings.font}
                ontoggle={(line, text) => void session.toggleTask(line, text)}
                path={session.page.path}
                space={space?.name ?? null}
                pages={space?.pages ?? []}
                onopen={openLink}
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
    {#if mode !== "write"}
      <section class="flex min-h-0 flex-1 flex-col focus:outline-none" tabindex="-1" data-pane="view" bind:this={viewHost}>
        {#if current.view && current.view !== "editor"}
          <current.view bind:this={modeView} ctx={modeCtx} />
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
      void openFromView(path);
    }}
    onclose={() => {
      agents.closeSessions();
      void tick().then(focusMain);
    }}
  />
{/if}
{#if agents.open}
  <AgentPanel
    bind:this={agentPanel}
    {agents}
    onopen={(path) => void openFromView(path)}
    onclose={() => {
      agents.open = false;
      void tick().then(focusMain);
    }}
  />
{/if}
<StatusBar
  onmodemenu={(el) => showMenu("Modes", modeItems(), el)}
  onbranchmenu={(el) => showMenu("History", branchItems(), el)}
  mode={current}
  pending={leader.prefix === null || !settings
    ? null
    : [settings.settings.keys.leader === "space" ? "SPC" : settings.settings.keys.leader, ...leader.prefix].join(" ")}
  space={space?.name ?? null}
  {git}
  path={session.page?.path ?? null}
  counts={session.page ? counts : null}
  editor={session.page ? editorStatus : null}
  review={mode === "review" && review.loaded
    ? {
        pending: review.pending,
        reverted: review.reverted,
        file: review.index >= 0 ? [review.index + 1, review.entries.length] : null,
        hunk: review.diff?.hunks.length ? [review.hunk + 1, review.diff.hunks.length] : null,
      }
    : null}
/>
</div>
