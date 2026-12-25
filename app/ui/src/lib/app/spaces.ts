// Moving the window between Spaces: the switcher's choice (here, or in its
// own window), creating a missing Space folder, MCP access.
import { api, type McpAccess, type SpaceInfo } from "../api";
import { message } from "../pageSession.svelte";
import type { AppWindow } from "./window.svelte";

/**
 * Opens a Space chosen in the switcher. A window showing a Space opens
 * others in their own windows; one without (its folder missing), or
 * asked to with ⌘, switches to it, its watcher following.
 */
export async function chooseSpace(w: AppWindow, name: string, here: boolean) {
  w.switcherOpen = false;
  if (name === w.space?.name) return;
  try {
    if (here || !w.space?.exists) await switchHere(w, name);
    else await api.openSpace(name);
  } catch (e) {
    w.toasts.error(message(e));
  }
}

async function switchHere(w: AppWindow, name: string) {
  if (w.session.blockedByConflict()) return;
  // Saves land in the Space they were typed in before the window moves on.
  await w.session.flush();
  if (w.session.blockedByConflict()) return;
  const next = await api.switchSpace(name);
  if (!next) return; // Another window shows it, and came forward.
  w.session.clear();
  w.toasts.error(null);
  w.skippedCreate = false;
  w.editorStatus = null;
  w.recent = [];
  w.pickers.forgetSearch();
  w.space = next;
  w.info.refreshGit();
}

export function spaceAdded(w: AppWindow, list: SpaceInfo[], name: string) {
  w.spaces = list;
  void chooseSpace(w, name, false);
}

export async function createSpace(w: AppWindow) {
  try {
    w.space = await api.createSpace();
    w.loadSpaces();
    w.info.refreshGit();
    w.toasts.error(null);
  } catch (e) {
    w.toasts.error(`Couldn't create the Space: ${message(e)}`);
  }
}

export async function setMcpAccess(w: AppWindow, name: string, access: McpAccess) {
  try {
    w.spaces = await api.setMcpAccess(name, access);
    w.toasts.error(null);
  } catch (e) {
    w.toasts.error(`Couldn't change MCP access: ${message(e)}`);
  }
}
