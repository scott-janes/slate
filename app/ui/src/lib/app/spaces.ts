// Moving the window between Spaces: the switcher's choice (here, or in its
// own window), creating a missing Space folder, MCP access.
import { api, type McpAccess, type ServerLogin, type SpaceInfo, type SpaceView } from "../api";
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
    show(w, await api.createSpace());
  } catch (e) {
    w.toasts.error(`Couldn't create the Space: ${message(e)}`);
  }
}

/** A Space on a server slate set up: the server's address, and its name there. */
export interface OnServer {
  address: string;
  from: string;
}

/** Where `url` is, when it has the form of the ones slate gives its servers' Spaces. */
export function onOwnServer(url: string): OnServer | null {
  const found = /^ssh:\/\/git@(\[[^\]]+\]|[^/:]+):\d+\/slate\/([^/]+?)(?:\.git)?\/?$/.exec(url);
  return found ? { address: found[1]!, from: found[2]! } : null;
}

/**
 * Clones the remote `url` as this window's missing Space folder. A server
 * slate set up lets in only computers slate gave a key, so a clone from one
 * that fails says where it is: to be got with the server's login instead.
 */
export async function cloneMissingSpace(w: AppWindow, url: string): Promise<OnServer | null> {
  try {
    show(w, await api.cloneMissingSpace(url));
  } catch (e) {
    const server = onOwnServer(url);
    if (server) return server;
    w.toasts.error(`Couldn't get the Space: ${message(e)}`);
  }
  return null;
}

/** Gets `from` off the user's own server as this window's missing Space, and keeps it synced; throws why not. */
export async function getFromServer(w: AppWindow, login: ServerLogin, from: string) {
  show(w, await api.getFromServer(from, login));
  await w.autoSync(w.space?.name ?? "");
}

function show(w: AppWindow, space: SpaceView) {
  w.space = space;
  w.loadSpaces();
  w.info.refreshGit();
  w.toasts.error(null);
}

export async function setMcpAccess(w: AppWindow, name: string, access: McpAccess) {
  try {
    w.spaces = await api.setMcpAccess(name, access);
    w.toasts.error(null);
  } catch (e) {
    w.toasts.error(`Couldn't change MCP access: ${message(e)}`);
  }
}
