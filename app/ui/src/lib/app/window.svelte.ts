// One window's state and its core moves: the Space it shows, the open
// Page (a `PageSession`), the app mode, the sidebar, zen, the overlays'
// flags, the stores every view shares, and opening Pages (in place, from a
// view with <C-o> back, from a link). `App.svelte` makes one per window and
// binds its panes into it; the other `lib/app/` modules act on it:
// `leaderHandlers.ts` (what the leader and global shortcuts do), `menus.ts`,
// `keyRouting.ts`, `overlays.ts`, `spaces.ts`, `commands.ts`,
// `contexts.ts` (the sidebar's and mode views' contexts), `pageInfo.svelte.ts`
// (the open Page's git, counts, grill round and backlinks) and `mount.ts`.
import type { BoardViewState } from "../modes";
import { tick, untrack } from "svelte";
import {
  api,
  type AppMode,
  type PageChanges,
  type PreviewLayout,
  type Settings as SettingsData,
  type SettingsView,
  type SpaceInfo,
  type SpaceView,
} from "../api";
import type Editor from "../Editor.svelte";
import type Preview from "../Preview.svelte";
import type GrillForm from "../grill/GrillForm.svelte";
import type Settings from "../Settings.svelte";
import { loadSettings } from "../views";
import type { SettingsSection } from "../Settings.svelte";
import type Sidebar from "../sidebar/Sidebar.svelte";
import type AgentPanel from "../agent/AgentPanel.svelte";
import { createFileOps } from "../fileOps";
import { TodoStore } from "../todoStore.svelte";
import type { EditorStatus } from "../editor";
import { type AppKeys, type LeaderState, createAppKeys } from "../keys";
import { type LeaderHandlers, leaderLabels, leaderStep } from "../leader";
import { Harpoon } from "../harpoon.svelte";
import { type Ask, createPickers } from "../picker/commands";
import type { PickerSource } from "../picker/source";
import { createCopyActions } from "../copy";
import { type ModeViewExports, modeOf } from "../modes";
import { PageSession, message } from "../pageSession.svelte";
import { applyFont, applyTheme } from "../themes";
import { AgentStore } from "../agent/agents.svelte";
import { Toasts } from "../toasts.svelte";
import { Updates } from "../updates.svelte";
import { closeCompare, keepMyEdits, reloadFromDisk } from "./conflict";
import { ReviewStore } from "../review/reviewStore.svelte";
import { CodeStore } from "../review/code/codeStore.svelte";
import { InsightsStore } from "../insights/insightsStore.svelte";
import type { GlobalAction, NextStep, Project, RunOptions, RunPlace } from "../api";
import type { MenuItem } from "../actions";
import { PageInfo } from "./pageInfo.svelte";
import { createGlobalHandlers, createLeaderHandlers } from "./leaderHandlers";
import { extraCommands, weeklyReview } from "./commands";
import { focusPane, panes } from "./keyRouting";

/** How many modes <C-o> remembers. */
const MAX_JUMPS = 20;

/** A menu the window shows (the title and status bars', WRITE's header, the editor's), and where. */
export interface AppMenu {
  label: string;
  items: MenuItem[];
  x: number;
  y: number;
  back: HTMLElement | null;
}

export class AppWindow {
  space = $state<SpaceView | null>(null);
  /** The configured Spaces (for the switcher and Settings). */
  spaces = $state<SpaceInfo[]>([]);
  switcherOpen = $state(false);
  /** The user declined to create this window's missing Space folder. */
  skippedCreate = $state(false);
  settings = $state<SettingsView | null>(null);
  editorPane = $state<ReturnType<typeof Editor>>();
  previewPane = $state<ReturnType<typeof Preview>>();
  grillForm = $state<ReturnType<typeof GrillForm>>();
  /** The Frontmatter pill's (or `zf`'s) choice; null follows the `editor.show_frontmatter` setting. */
  #frontmatterShown = $state<boolean | null>(null);
  /** WRITE shows the raw frontmatter (else pills in the header). */
  get showFrontmatter(): boolean {
    return this.#frontmatterShown ?? this.settings?.settings.editor.show_frontmatter ?? false;
  }
  set showFrontmatter(show: boolean) {
    this.#frontmatterShown = show;
  }
  settingsOpen = $state(false);
  /** The section Settings opens at, and the Help topic. */
  settingsSection = $state<SettingsSection>("appearance");
  settingsPane = $state<ReturnType<typeof Settings>>();
  /** Run's project and repo picker, while a run waits on it (`done` goes on, or not). */
  runProject = $state<{ space: string; path: string; place: RunPlace; done: (ok: boolean) => void } | null>(null);
  /** Run with options… open on a plan: its Space, plan Page and options. */
  runOptions = $state<{ space: string; path: string; options: RunOptions } | null>(null);
  /** The plan `f` is filing, and the projects it may go to (null while read). */
  filing = $state<{ plan: string; projects: Project[] | null } | null>(null);
  /** Bumped after each filing, so the views and sidebars read again. */
  filed = $state(0);
  /** Quick capture's float is open. */
  capturing = $state(false);
  /** This window's app mode (kept in the session). */
  mode = $state<AppMode>("write");
  /** A Board column the Board selects when it next shows (the status bar's counts), then clears. */
  boardColumn = $state<"awaiting-you" | "doing" | null>(null);
  /** The Board's view state kept while the app runs (never on disk): the plans whose done lists are open. */
  boardView = $state<BoardViewState>({ doneShown: [], done: "this-week" });
  /** The sidebar expanded (else its rail). */
  sidebarOpen = $state(true);
  /** Zen: the sidebar down to its rail and the buffer centred, alone. */
  zen = $state(false);
  /** Whether the sidebar was expanded before zen. */
  sidebarBeforeZen = true;
  /** The picker's source while it is open. */
  // Raw: a source keeps its own memory (a search to resume), which a proxy would copy.
  picker = $state.raw<PickerSource | null>(null);
  /** A one-line question (a new Page's title, a template's name) while it is asked. */
  prompt = $state<Ask | null>(null);
  harpoonOpen = $state(false);
  /** Pages opened in this window, most recent first. */
  recent = $state<string[]>([]);
  leader = $state<LeaderState>({ prefix: null, shown: false });
  /** The layout to go back to when the preview is toggled on again. */
  shownLayout: PreviewLayout = "side-by-side";
  editorStatus = $state<EditorStatus | null>(null);
  sidebar = $state<ReturnType<typeof Sidebar>>();
  previewHost = $state<HTMLElement>();
  viewHost = $state<HTMLElement>();
  modeView = $state<ModeViewExports>();
  /** The modes a view opened a Page in WRITE from, most recent last: <C-o> goes back. */
  jumps = $state<AppMode[]>([]);
  agentPanel = $state<ReturnType<typeof AgentPanel>>();
  /** A grill round shows its raw markdown beside the form (the Raw toggle); else the form fills WRITE. */
  grillRaw = $state(false);
  /** The open Page's next step, as its Run button says it (null: none). */
  openStep = $state<NextStep | null>(null);
  appMenu = $state<AppMenu | null>(null);

  /** Errors and notices, as stacked toasts. */
  readonly toasts = new Toasts();

  /** The agent runner: runs, their output, presence (an alternative to Copy for agent). */
  readonly agents = new AgentStore({
    report: (e) => this.toasts.error(e),
    notice: (text) => this.toasts.info(text),
    wrote: (run, pages) => {
      if (run.space !== this.space?.name || run.mode !== "headless") return;
      // A grill round the run wrote opens to answer; other Pages open when
      // you are on the Page the run is for.
      const round = [...pages].reverse().find((p) => /\/grill\/[^/]+\.md$/.test(p));
      if (round) void this.openFromView(round);
      else if (this.session.page?.path === run.page || this.session.page?.path === run.plan)
        void this.openFromView(pages[pages.length - 1]);
    },
    askProject: (space, path, place) =>
      new Promise<boolean>((done) => {
        this.keys.cancel();
        this.picker = null;
        this.runProject = { space, path, place, done };
      }),
  });

  readonly session = new PageSession({
    space: () => this.space?.name ?? null,
    editor: () => this.editorPane,
    report: (e) => this.toasts.error(e),
    notice: (text) => this.toasts.info(text),
    wrote: () => this.info.refreshGit(),
  });

  /** A newer slate: its notice, Settings → Updates, and saving before the restart. */
  readonly updates = new Updates({
    toasts: this.toasts,
    save: async () => {
      await this.session.flush();
      const page = this.session.page?.path ?? null;
      return this.session.conflict || this.session.saveState !== "saved" ? page : null;
    },
  });

  /** REVIEW's state, shared by its view and sidebar. */
  readonly review = new ReviewStore({
    space: () => this.space?.name ?? null,
    flush: () => this.session.flush(),
    coreEdit: (paths, run) => this.session.coreEdit(paths, run),
    report: (e) => this.toasts.error(e),
    notice: (text) => this.toasts.info(text),
    conflict: {
      reload: () => void reloadFromDisk(this),
      keep: () => void keepMyEdits(this),
      close: () => void closeCompare(this),
    },
    refreshGit: () => this.info.refreshGit(),
  });

  /** REVIEW's code reviews, shared by its view and sidebar. */
  readonly code = new CodeStore({
    space: () => this.space?.name ?? null,
    byCommit: () => this.settings?.settings.code_review?.view === "by-commit",
    setByCommit: (on) => void this.changeSettings((s) => (s.code_review = { ...s.code_review, view: on ? "by-commit" : "by-file" })),
    opensIn: () => {
      const { open_in = "hunks", last_style = "hunks" } = this.settings?.settings.code_review ?? {};
      return open_in === "last" ? last_style : open_in;
    },
    tourOver: () => {
      const { large_in_tour = true, large = 300 } = this.settings?.settings.code_review ?? {};
      return large_in_tour ? large : null;
    },
    styleUsed: (style) => {
      if (style !== (this.settings?.settings.code_review?.last_style ?? "hunks"))
        void this.changeSettings((s) => (s.code_review = { view: "by-file", ...s.code_review, last_style: style }));
    },
    tourWriter: () => {
      const { agents, code_review } = this.settings?.settings ?? {};
      return !!agents?.steps?.tour && code_review?.tour !== false;
    },
    coreEdit: (paths, run) => this.session.coreEdit(paths, run),
    report: (e) => this.toasts.error(e),
    notice: (text) => this.toasts.info(text),
  });

  /** REVIEW shows a code review: one is open, and neither a commit nor Conflict Compare is over it. */
  readonly codeShown = $derived(!!this.code.selected && !this.review.showing && !this.review.comparing);

  /** INSIGHTS' range, Space and tile, shared by its view and sidebar. */
  readonly insights = new InsightsStore({
    report: (e) => this.toasts.error(e),
    openItem: (item) => {
      if (item.space === this.space?.name) void this.openFromView(item.path, item.line ?? undefined);
      else {
        const link = `slate://${item.space}/open/${item.path.split("/").map(encodeURIComponent).join("/")}`;
        api.openLink(link).catch((e) => this.toasts.error(message(e)));
      }
    },
    toPlan: () => void this.setMode("plan"),
    weeklyReview: () => void weeklyReview(this),
  });

  readonly harpoon = new Harpoon({
    report: (e) => this.toasts.error(e),
    notice: (text) => this.toasts.info(text),
  });

  readonly todos = new TodoStore({
    coreEdit: (paths, run) => this.session.coreEdit(paths, run),
    report: (e) => this.toasts.error(e),
    root: (name) => (this.space?.name === name ? this.space.path : null),
  });

  readonly files = createFileOps({
    session: this.session,
    space: () => this.space?.name ?? null,
    refresh: async () => {
      await this.reloadSpace();
      this.info.refreshGit();
    },
    report: (e) => this.toasts.error(e),
    notice: (text) => this.toasts.info(text),
    open: (path) => this.open(path),
    moved: (from, to) => {
      this.recent = to === null ? this.recent.filter((p) => p !== from) : this.recent.map((p) => (p === from ? to : p));
      // The core moved or dropped the Page's pin with it.
      if (this.harpoon.pins.includes(from)) void this.harpoon.load(this.space?.name ?? null);
    },
    closed: () => {
      this.editorStatus = null;
      // Only for the next session: nothing to show if it isn't recorded.
      api.setOpenPage(null).catch(() => {});
    },
  });

  /** The open Page's git state, last commit and blame, counts, grill round and backlinks. */
  readonly info: PageInfo = new PageInfo(this);

  readonly copy = createCopyActions({
    session: this.session,
    space: () => this.space?.name ?? null,
    mode: () => this.mode,
    report: (e) => this.toasts.error(e),
    notice: (text) => this.toasts.info(text),
    root: () => this.space?.path ?? null,
    takeSelection: () => this.editorPane?.takeSelection() ?? null,
  });

  /** What each built leader action does (the actions are slate-core's `LeaderAction`s). */
  readonly leaderHandlers: LeaderHandlers;
  /** What the global shortcuts do (`[keys.shortcuts]`). */
  readonly globalHandlers: Record<GlobalAction, () => void>;
  readonly pickers: ReturnType<typeof createPickers>;
  readonly keys: AppKeys;

  /** The theme and font the previews draw with; undefined until the settings are read. */
  readonly look = $derived(this.settings ? { theme: this.settings.settings.appearance.theme, font: this.settings.font } : undefined);
  readonly layout = $derived(this.settings?.settings.preview.layout ?? "side-by-side");
  /** The preview shows beside (or instead of) the editor; zen hides it. */
  readonly showPreview = $derived(this.layout !== "hidden" && !this.zen);
  /** The open Page is a grill round (its preview is the grill form). */
  readonly onGrillRound = $derived(!!this.info.grillRound && this.info.grillRound.path === this.session.page?.path);
  /** The open grill round's open questions: while there are some, there is nothing to run, only to answer. */
  readonly roundOpen = $derived(
    this.onGrillRound ? (this.info.grillRound?.round.questions.filter((q) => q.state === "open").length ?? 0) : 0,
  );
  readonly grillFull = $derived(this.onGrillRound && this.showPreview && !this.grillRaw);
  /** The Pages for "open or recent": this window's recent ones first, then the rest. */
  readonly pageList = $derived.by(() => {
    const pages = this.space?.pages ?? [];
    const mine = this.recent.filter((p) => pages.includes(p));
    return [...mine, ...pages.filter((p) => !mine.includes(p))];
  });
  /** The leader actions' and groups' labels, from slate-core. */
  readonly labels = $derived(leaderLabels(this.settings));
  readonly current = $derived(modeOf(this.mode));
  readonly leaderOptions = $derived.by(() => {
    if (this.leader.prefix === null || !this.settings) return null;
    const step = leaderStep(this.settings.settings.keys, this.leader.prefix, this.leaderHandlers, this.labels);
    return step.kind === "pending" ? step.options : null;
  });

  constructor() {
    this.leaderHandlers = createLeaderHandlers(this);
    this.globalHandlers = createGlobalHandlers(this);
    this.pickers = createPickers({
      current: () => this.picker,
      show: (source) => this.showPicker(source),
      close: () => this.closePicker(),
      ask: (next) => this.ask(next),
      closePrompt: () => this.closePrompt(),
      space: () => this.space?.name ?? null,
      pages: () => this.space?.pages ?? [],
      recent: () => this.pageList,
      read: (path) => (this.space ? api.readPage(this.space.name, path) : Promise.resolve("")),
      open: (path, line) => void this.openAnywhere(path, line),
      openList: (paths) => void this.openAsBuffers(paths),
      reload: () => this.reloadSpace(),
      report: (e) => this.toasts.error(e),
      notice: (text) => this.toasts.info(text),
      settings: () => this.settings?.settings ?? null,
      labels: () => this.labels,
      leaderHandlers: this.leaderHandlers,
      extra: () => extraCommands(this),
    });
    this.keys = createAppKeys({
      settings: () => this.settings?.settings ?? null,
      labels: () => this.labels,
      handlers: this.leaderHandlers,
      panes: () => panes(this),
      focus: (pane) => focusPane(this, pane),
      onleader: (state) => (this.leader = state),
    });

    // The pins are the Space's: read again when the window shows another.
    $effect(() => {
      const name = this.space?.exists ? this.space.name : null;
      if (name !== this.harpoon.space) void this.harpoon.load(name);
    });

    // The mode's colour: the tab underline, lualine's block and the focus ring.
    $effect(() => {
      document.documentElement.style.setProperty("--mode", `var(--modes-${this.mode})`);
    });

    $effect(() => {
      if (!this.settings) return;
      const root = document.documentElement;
      applyTheme(root, this.settings.settings.appearance.theme);
      applyFont(root, this.settings.font, this.settings.settings.appearance.font_size);
    });

    // A grill round's form fills WRITE: it takes the focus from the hidden editor.
    $effect(() => {
      if (!this.grillFull || this.mode !== "write") return;
      untrack(() => void tick().then(() => this.grillForm?.focus()));
    });
  }

  loadSpaces() {
    api.spaces().then((v) => (this.spaces = v), (e) => this.toasts.error(message(e)));
  }

  /** Reads the Space again (its Pages and folders), unless the window has moved on. */
  async reloadSpace() {
    const name = this.space?.name;
    try {
      const v = await api.space();
      if (this.space?.name === name) this.space = v;
    } catch (e) {
      this.toasts.error(message(e));
    }
  }

  /** Pages changed outside slate: refresh the tree, and let the open Page follow. */
  outsideChanges(batch: PageChanges) {
    if (batch.space !== this.space?.name) return;
    this.info.refreshGit();
    const changes = batch.changes.filter((c) => c.origin === "outside");
    if (changes.some((c) => c.kind !== "changed")) void this.reloadSpace();
    void this.session.outside(batch.space, changes);
  }

  async open(path: string) {
    if (!(await this.session.open(path))) return;
    this.settingsOpen = false;
    this.recent = [path, ...this.recent.filter((p) => p !== path)];
    // Only for the next session: nothing to show if it isn't recorded.
    api.setOpenPage(path).catch(() => {});
  }

  /** Closes the open Page (leader q), saving it first. */
  async closePage() {
    if (!(await this.session.close())) return;
    this.editorStatus = null;
    // Only for the next session: nothing to show if it isn't recorded.
    api.setOpenPage(null).catch(() => {});
  }

  setLayout(next: PreviewLayout) {
    if (next !== this.layout) void this.changeSettings((s) => (s.preview.layout = next));
  }

  togglePreview() {
    if (this.layout === "hidden") {
      this.setLayout(this.shownLayout);
    } else {
      this.shownLayout = this.layout;
      this.setLayout("hidden");
    }
  }

  /** Shows `next` in this window, keeping the open Page, and records it for the session. */
  async setMode(next: AppMode) {
    if (next === this.mode) return;
    // A comparison shows only until you leave REVIEW.
    if (this.mode === "review") this.review.comparing = null;
    this.mode = next;
    // Only for the next session: nothing to show if it isn't recorded.
    api.setMode(next).catch(() => {});
    // REVIEW and INSIGHTS load the first time they open (`views.ts`).
    const view = modeOf(next).load;
    if (view) await view().catch((e: unknown) => this.toasts.error(`${modeOf(next).label} didn't load: ${message(e)}`));
    await tick();
    if (next === "write" && this.session.page) this.editorPane?.focus();
    else if (next !== "write") this.viewHost?.focus();
  }

  toggleSidebar() {
    const host = document.querySelector("[aria-label=Sidebar]");
    if (this.sidebarOpen && host?.contains(document.activeElement)) this.focusMain();
    this.sidebarOpen = !this.sidebarOpen;
    if (this.sidebarOpen) void tick().then(() => this.sidebar?.focus());
  }

  toggleZen() {
    if (this.zen) {
      this.zen = false;
      this.sidebarOpen = this.sidebarBeforeZen;
    } else {
      this.sidebarBeforeZen = this.sidebarOpen;
      this.zen = true;
      this.sidebarOpen = false;
      this.focusMain();
    }
  }

  /** Focuses what the mode shows: the editor (or a grill round's form) in WRITE, else the mode's view. */
  focusMain() {
    if (this.mode === "write" && this.grillFull) this.grillForm?.focus();
    else if (this.mode === "write") this.editorPane?.focus();
    else this.viewHost?.focus();
  }

  /** <C-o> in WRITE: back to the mode a view opened the Page from. True if taken. */
  jumpBack(e: KeyboardEvent): boolean {
    if (!e.ctrlKey || e.metaKey || e.altKey || e.shiftKey || e.key !== "o") return false;
    return this.goBack();
  }

  /** Back to the mode a view opened the Page from (<C-o>, and WRITE's back button). */
  goBack(): boolean {
    if (this.mode !== "write" || !this.jumps.length) return false;
    const back = this.jumps[this.jumps.length - 1];
    this.jumps = this.jumps.slice(0, -1);
    void this.setMode(back);
    return true;
  }

  /** Opens a Page from a mode's view (at `line`) in WRITE, remembering where it came from. */
  async openFromView(path: string, line?: number) {
    if (this.mode !== "write") this.jumps = [...this.jumps, this.mode].slice(-MAX_JUMPS);
    await this.open(path);
    if (this.session.page?.path !== path) return;
    await this.setMode("write");
    if (line) {
      await tick();
      this.editorPane?.goToLine(line);
    }
  }

  /**
   * Opens a Page from a mode's view in WRITE, typing below `heading`
   * (`## Problem` for a new plan: on the blank line the template leaves
   * under it), else at its end.
   */
  async openToWrite(path: string, heading: string) {
    await this.openFromView(path);
    if (this.session.page?.path !== path) return;
    const lines = this.session.page.text.split("\n");
    const at = lines.indexOf(heading);
    await tick();
    this.editorPane?.goToLine(at >= 0 ? at + 2 : lines.length);
    this.editorPane?.startInsert();
  }

  /** Opens a Page from the picker, a pin or a link: in place in WRITE, else in WRITE with <C-o> back; at `line` if given. */
  async openAnywhere(path: string, line?: number) {
    if (this.mode !== "write") return this.openFromView(path, line);
    await this.open(path);
    await tick();
    if (line && this.session.page?.path === path) this.editorPane?.goToLine(line);
    this.editorPane?.focus();
  }

  /** The picker's <c-q>: `paths` become this window's Buffers list, shown in WRITE's sidebar, and the first opens. */
  async openAsBuffers(paths: string[]) {
    await this.openAnywhere(paths[0]);
    if (this.session.page?.path !== paths[0]) return;
    this.recent = [...paths];
    this.sidebarOpen = true;
    await tick();
    this.sidebar?.showSource("buffers");
  }

  /** A link to `path` was followed (the preview, or `gd`). */
  openLink(path: string) {
    if (!this.space?.pages.includes(path)) {
      this.toasts.error(`There's no Page ${path} yet`);
      return;
    }
    void this.openAnywhere(path);
  }

  /** A `slate://` link to `path` in this Space was followed outside the window: open it in WRITE. */
  async openFollowed(path: string) {
    if (!this.space?.pages.includes(path)) await this.reloadSpace();
    await this.openAnywhere(path);
  }

  showPicker(source: PickerSource) {
    this.keys.cancel();
    this.harpoonOpen = false;
    this.prompt = null;
    this.picker = source;
  }

  closePicker() {
    this.picker = null;
    void tick().then(() => {
      if (!this.picker && !this.prompt && !this.harpoonOpen && !this.filing && !this.runProject && !this.runOptions) this.focusMain();
    });
  }

  /** Asks a one-line question; `submit` gets the answer. */
  ask(next: Ask) {
    this.keys.cancel();
    this.picker = null;
    this.prompt = next;
  }

  closePrompt() {
    this.prompt = null;
    void tick().then(() => {
      if (!this.picker && !this.prompt && !this.harpoonOpen && !this.filing && !this.runProject && !this.runOptions) this.focusMain();
    });
  }

  /** Opens Settings at `section` (and Help at `topic`), focused so its keys work; closes it if it shows that already. */
  async openSettings(section: SettingsSection, toggle = true, topic?: string) {
    if (this.settingsOpen && toggle && this.settingsSection === section) {
      this.settingsOpen = false;
      void tick().then(() => this.focusMain());
      return;
    }
    this.keys.cancel();
    this.settingsSection = section;
    this.settingsOpen = true;
    // Settings loads the first time it opens (`views.ts`).
    try {
      await loadSettings();
    } catch (e) {
      this.settingsOpen = false;
      this.toasts.error(`Settings didn't load: ${message(e)}`);
      return;
    }
    await tick();
    await this.settingsPane?.show(section, topic);
    this.settingsPane?.focus();
  }

  toggleSettings() {
    if (this.settingsOpen) {
      this.settingsOpen = false;
      void tick().then(() => this.focusMain());
    } else void this.openSettings("appearance", false);
  }

  /** Turns auto-sync on for `space` (`[history] auto_sync_spaces`). */
  async autoSync(space: string) {
    await this.changeSettings((next) => {
      const history = (next.history ??= { quiet_seconds: 60, off: [], auto_sync_spaces: [] });
      history.auto_sync_spaces = [...history.auto_sync_spaces.filter((s) => s !== space), space];
    });
  }

  /** Changes something of the settings, and saves them. */
  private async changeSettings(change: (next: SettingsData) => void) {
    if (!this.settings) return;
    const next = $state.snapshot(this.settings.settings) as SettingsData;
    change(next);
    await this.saveSettings(next);
  }

  /** Saves the settings; returns the core's refusal, if any (also shown unless `quiet`). */
  async saveSettings(next: SettingsData, quiet = false): Promise<string | null> {
    try {
      this.settings = await api.saveSettings(next);
      this.toasts.error(null);
      void this.agents.refreshConnected();
      return null;
    } catch (e) {
      if (!quiet) this.toasts.error(`Couldn't save settings: ${message(e)}`);
      return message(e);
    }
  }

  scrolled(line: number) {
    if (this.settings?.settings.preview.scroll_sync && this.layout === "side-by-side") this.previewPane?.scrollToLine(line);
  }
}
