// A window's start (App's `onMount`): reads the settings, the Space (its
// open Page reopened) and the Spaces, and listens for outside changes,
// slate's commits, agent runs, quick capture, followed links and every
// change in the Space; the returned function undoes it all and saves.
import { api } from "../api";
import { message } from "../pageSession.svelte";
import { openCapture } from "./overlays";
import type { AppWindow } from "./window.svelte";

export function mountWindow(w: AppWindow): () => void {
  const { toasts, session, agents, harpoon } = w;
  const refreshGit = () => w.info.refreshGit();
  api.settings().then((v) => (w.settings = v), (e) => toasts.error(message(e)));
  // The sw plugin, once per app: a failed copy, or Claude Code's at another
  // version. After the first Page opens, which clears the errors shown.
  const swNotices = () =>
    api.swPluginNotices().then(
      (notices) => notices.forEach((n) => (n.kind === "error" ? toasts.error(n.text) : toasts.info(n.text))),
      (e) => toasts.error(message(e)),
    );
  api.space().then(
    (v) => {
      w.space = v;
      w.mode = v.mode;
      refreshGit();
      const opened = v.page && v.pages.includes(v.page) ? w.open(v.page) : Promise.resolve();
      void opened.finally(swNotices);
      // Started by `slate capture`.
      void opened
        .then(() => api.takeCapture())
        .then(
          (asked) => asked && openCapture(w),
          (e) => toasts.error(message(e)),
        );
    },
    (e) => {
      toasts.error(message(e));
      void swNotices();
    },
  );
  w.loadSpaces();
  const beforeUnload = () => void session.flush();
  window.addEventListener("beforeunload", beforeUnload);
  window.addEventListener("focus", refreshGit);
  const unlisten = api.onPageChanges((changes) => w.outsideChanges(changes));
  // slate committed: the status bar, gitsigns and REVIEW follow.
  const unlistenHistory = api.onHistory((name) => {
    if (name !== w.space?.name) return;
    refreshGit();
    w.info.loadGitInfo();
  });
  const stopAgents = agents.start();
  const stopUpdates = w.updates.start();
  // The system-wide quick-capture shortcut brought this window forward.
  const unlistenCapture = api.onQuickCapture(() => openCapture(w));
  // Presence fades on its own, and Claude's hooks change agent activity
  // from outside: look again every few seconds.
  const presenceTimer = window.setInterval(() => void agents.refreshPresence(), 5_000);
  // A slate:// link for this Space was followed elsewhere: open its Page here.
  const unlistenLinks = api.onOpenLink((path) => void w.openFollowed(path));
  // The links graph follows every change in the Space, slate's own too.
  const unlistenAll = api.onSpaceChanges((batch) => {
    if (batch.changes.some((c) => c.origin === "outside")) void agents.refreshPresence();
    const space = w.space;
    if (batch.space !== space?.name) return;
    w.info.loadBacklinks();
    w.info.loadWork();
    // A pinned Page gone outside slate is no longer listed.
    if (batch.changes.some((c) => c.kind === "removed" && harpoon.pins.includes(c.path))) void harpoon.load(space.name);
  });
  return () => {
    w.keys.cancel();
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
    stopUpdates();
    void session.flush();
  };
}
