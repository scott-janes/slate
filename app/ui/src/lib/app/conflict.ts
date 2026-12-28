// The conflict banner's choices (TICK-010): the open Page changed on disk
// while it had unsaved edits. Compare (`gd`) opens REVIEW on the disk's
// text against the editor's, through slate-core's line diff; Reload from
// disk (`gR`) and Keep my edits (`gK`) run the session's own functions,
// from the banner or the diff, and close the diff. The keys act only while
// the banner shows (`conflictKey`).
import { api } from "../api";
import type { ConflictAction } from "../editorKeys";
import { message } from "../pageSession.svelte";
import type { AppWindow } from "./window.svelte";

/** The banner shows: the open Page has a conflict waiting. */
export function conflictShown(w: AppWindow): boolean {
  const s = w.session;
  return !!s.page && s.conflict?.path === s.page.path;
}

/** `gd` `gR` `gK` in the editor: true when the banner took the key. */
export function conflictKey(w: AppWindow, action: ConflictAction): boolean {
  if (!conflictShown(w)) return false;
  void { compare: compareConflict, reload: reloadFromDisk, keep: keepMyEdits }[action](w);
  return true;
}

/** Compare: REVIEW shows the disk's text (old) against the editor's (new). */
export async function compareConflict(w: AppWindow): Promise<void> {
  const conflict = w.session.conflict;
  if (!conflict || !conflictShown(w)) return;
  const mine = w.session.liveText;
  try {
    const hunks = await api.diffTexts(conflict.text, mine);
    w.review.comparing = {
      path: conflict.path,
      disk: conflict.text,
      mine,
      hunks,
      reload: () => void reloadFromDisk(w),
      keep: () => void keepMyEdits(w),
      close: () => void w.setMode("write"),
    };
    await w.setMode("review");
  } catch (e) {
    w.toasts.error(message(e));
  }
}

/** Reload from disk (the banner, the diff or `gR`): the diff closes first. */
export async function reloadFromDisk(w: AppWindow): Promise<void> {
  await closeCompare(w);
  await w.session.reloadFromDisk();
}

/** Keep my edits (the banner, the diff or `gK`): the diff closes first. */
export async function keepMyEdits(w: AppWindow): Promise<void> {
  await closeCompare(w);
  await w.session.keepMyEdits();
}

async function closeCompare(w: AppWindow) {
  if (!w.review.comparing) return;
  w.review.comparing = null;
  await w.setMode("write");
}
