// The window's floats beyond the picker and prompt (`AppWindow`): quick
// capture, filing a plan to a project, the Harpoon menu and pins, and the
// Space switcher.
import { tick } from "svelte";
import { api, type Capture, type CaptureTarget } from "../api";
import { message } from "../pageSession.svelte";
import type { AppWindow } from "./window.svelte";

/** Opens quick capture (⌘⇧Space, here or from any app), over anything else open. */
export function openCapture(w: AppWindow) {
  w.keys.cancel();
  w.harpoonOpen = false;
  w.prompt = null;
  w.picker = null;
  w.capturing = true;
}

/** Quick capture saved: says where, and shows it if it is this Space. */
export function captured(w: AppWindow, target: CaptureTarget, kind: Capture["kind"]) {
  w.capturing = false;
  const where = target.space === w.space?.name ? target.path : `${target.space}/${target.path}`;
  w.toasts.info(kind === "todo" ? `Added to ${where}` : `Saved ${where}`);
  if (target.space === w.space?.name) {
    void w.reloadSpace();
    void w.todos.load();
  }
  void tick().then(() => w.focusMain());
}

/** SPC h m: the Harpoon menu. */
export function openHarpoon(w: AppWindow) {
  w.keys.cancel();
  w.picker = null;
  w.harpoonOpen = true;
}

export function jumpToPin(w: AppWindow, n: number) {
  const path = w.harpoon.at(n);
  if (!path) w.toasts.error(`No pin ${n}: SPC h a pins the open Page`);
  else w.openLink(path);
}

/** A plan `f` can file: a plan.md, or a Page in the Inbox. */
const fileable = (path: string) => path.endsWith("/plan.md") || /^[iI]nbox\//.test(path);

/** `f`: asks which project to file the plan at `path` to. */
export function fileToProject(w: AppWindow, path: string | null) {
  const name = w.space?.name;
  if (!name) return;
  if (!path || !fileable(path)) {
    w.toasts.error("f files a plan to a project: a plan.md, or a plan or note in the Inbox");
    return;
  }
  w.keys.cancel();
  w.picker = null;
  w.filing = { plan: path, projects: null };
  api.projects(name).then(
    (projects) => {
      if (w.filing?.plan === path) w.filing = { plan: path, projects };
    },
    (e) => w.toasts.error(message(e)),
  );
}

export async function fileTo(w: AppWindow, project: string) {
  const plan = w.filing?.plan;
  w.filing = null;
  if (!plan) return;
  const to = await w.files.filePlan(plan, project);
  if (to) w.filed++;
  await tick();
  w.focusMain();
}

export function openSwitcher(w: AppWindow) {
  w.loadSpaces();
  w.switcherOpen = true;
}

/** Run's project picker answered (`ok`: written, the run goes on) or cancelled. */
export function answerRunProject(w: AppWindow, ok: boolean) {
  const asked = w.runProject;
  w.runProject = null;
  asked?.done(ok);
  if (!ok) void tick().then(() => w.focusMain());
}
