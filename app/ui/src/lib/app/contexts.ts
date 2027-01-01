// What a window hands its sidebar (`SidebarContext`) and its mode views
// (`ModeContext`): live getters over the `AppWindow`, and its actions.
import { tick } from "svelte";
import type { ModeContext } from "../modes";
import { showShortcut } from "../shortcuts";
import type { SidebarContext } from "../sidebar/types";
import { reviewCode, reviewPage, reviewPlan } from "./commands";
import { run } from "./leaderHandlers";
import { leaderItem } from "./menus";
import { fileToProject } from "./overlays";
import type { AppWindow } from "./window.svelte";

export function sidebarContext(w: AppWindow): SidebarContext {
  return {
    get space() {
      return w.space;
    },
    agents: w.agents,
    get git() {
      return w.info.git;
    },
    get buffers() {
      return w.recent;
    },
    get current() {
      return w.session.page?.path ?? null;
    },
    get backlinks() {
      return w.info.backlinks;
    },
    refreshBacklinks: () => w.info.loadBacklinks(),
    harpoon: w.harpoon,
    // From another mode's sidebar, a Page opens in WRITE (and <C-o> comes back).
    open: async (path, line) => {
      if (w.mode !== "write") return w.openFromView(path, line);
      await w.open(path);
      if (line && w.session.page?.path === path) {
        await tick();
        w.editorPane?.goToLine(line);
      }
    },
    coreEdit: (paths, edit) => w.session.coreEdit(paths, edit),
    todos: w.todos,
    report: (e) => w.toasts.error(e),
    files: w.files,
    fileToProject: (path) => fileToProject(w, path),
    copyLink: (path) => w.copy.linkOf(path),
    run: (id) => void run(w, id),
    leaderItem: (id, more) => leaderItem(w, id, more),
    openSettings: (section) => void w.openSettings(section, false),
    get filed() {
      return w.filed;
    },
    review: w.review,
    code: w.code,
    reviewCode: (path) => void reviewCode(w, path),
    insights: w.insights,
    boardView: w.boardView,
  };
}

export function modeContext(w: AppWindow): ModeContext {
  return {
    get space() {
      return w.space?.name ?? null;
    },
    get root() {
      return w.space?.path ?? null;
    },
    get pages() {
      return w.space?.pages ?? [];
    },
    get page() {
      return w.session.page?.path ?? null;
    },
    openPage: (path, line) => w.openFromView(path, line),
    createPage: (path) => w.files.createPage(path),
    setMode: (next) => void w.setMode(next),
    coreEdit: (paths, edit) => w.session.coreEdit(paths, edit),
    todos: w.todos,
    harpoon: w.harpoon,
    report: (e) => w.toasts.error(e),
    agents: w.agents,
    fileToProject: (path) => fileToProject(w, path),
    copyLink: (path) => w.copy.linkOf(path),
    copyForClaude: (path) => w.copy.forClaudeOf(path),
    run: (id) => void run(w, id),
    shortcut: (action) => {
      const keys = w.settings?.settings.keys.shortcuts[action];
      return keys ? showShortcut(keys) : null;
    },
    get filed() {
      return w.filed;
    },
    review: w.review,
    code: w.code,
    reviewPage: (path) => void reviewPage(w, path),
    reviewCode: (path) => void reviewCode(w, path),
    reviewPlan: (path) => void reviewPlan(w, path),
    insights: w.insights,
    get boardColumn() {
      return w.boardColumn;
    },
    clearBoardColumn: () => (w.boardColumn = null),
    boardView: w.boardView,
    notify: (text, action) => w.toasts.info(text, action),
    openToWrite: (path, heading) => w.openToWrite(path, heading),
  };
}
