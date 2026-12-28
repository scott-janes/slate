// The conflict banner's choices (TICK-010): the open Page changed on disk
// while it had unsaved edits. Compare (`gd`) opens REVIEW on the disk's
// text against the editor's, through slate-core's line diff; Reload from
// disk (`gR`) and Keep my edits (`gK`) run the session's own functions,
// from the banner or the diff (through `ReviewDeps.conflict`), and close
// the diff. A diff the disk has moved on from is shown again instead of
// acted on. The keys act only while the banner shows (`conflictKey`).
import { api } from "../api";
import type { ConflictAction } from "../editorKeys";
import { message } from "../pageSession.svelte";
import type { AppWindow } from "./window.svelte";

const CHOICES: Record<ConflictAction, (w: AppWindow) => Promise<void>> = {
  compare: compareConflict,
  reload: reloadFromDisk,
  keep: keepMyEdits,
};

/** `gd` `gR` `gK` in the editor: true when the banner took the key (it shows). */
export function conflictKey(w: AppWindow, action: ConflictAction): boolean {
  if (!w.session.conflictShown) return false;
  void CHOICES[action](w);
  return true;
}

/** Compare: REVIEW shows the disk's text (old) against the editor's (new). */
export async function compareConflict(w: AppWindow): Promise<void> {
  const conflict = w.session.conflict;
  if (!conflict || !w.session.conflictShown) return;
  const mine = w.session.bufferText;
  try {
    const hunks = await api.diffTexts(conflict.text, mine);
    w.review.comparing = { path: conflict.path, disk: conflict.text, mine, hunks };
    await w.setMode("review");
  } catch (e) {
    w.toasts.error(message(e));
  }
}

/** Reload from disk (the banner, the diff or `gR`). */
export async function reloadFromDisk(w: AppWindow): Promise<void> {
  if (await stale(w)) return;
  await closeCompare(w);
  await w.session.reloadFromDisk();
}

/** Keep my edits (the banner, the diff or `gK`). */
export async function keepMyEdits(w: AppWindow): Promise<void> {
  if (await stale(w)) return;
  await closeCompare(w);
  await w.session.keepMyEdits();
}

/** Back to WRITE from the diff, the conflict still waiting. */
export async function closeCompare(w: AppWindow): Promise<void> {
  if (!w.review.comparing) return;
  w.review.comparing = null;
  await w.setMode("write");
}

/** The diff shows a disk text that changed again: shown afresh, and nothing chosen. */
async function stale(w: AppWindow): Promise<boolean> {
  const shown = w.review.comparing;
  const conflict = w.session.conflict;
  if (!shown || !conflict || conflict.text === shown.disk) return false;
  await compareConflict(w);
  w.toasts.info(`${conflict.path} changed on disk again: the comparison shows it now`);
  return true;
}
