// The sidebar's Page files (create, move, delete a Page; make a folder)
// for one window: each goes through slate-core, then the window reads its
// Space and git state again. A move or delete of the open Page saves its
// edits first and is refused while they can't be saved (a conflict waits,
// or the save failed); the open Page then follows the move, or closes.
// Each acts on the Space the window showed when it was asked, even if the
// window switches while the open Page saves.
import { api } from "./api";
import { message, type PageSession } from "./pageSession.svelte";
import type { SidebarContext } from "./sidebar/types";

/** What the file commands need from the window. */
export interface FileOpsHost {
  session: PageSession;
  /** This window's Space now; null until loaded. */
  space(): string | null;
  /** Reads the Space (its Pages and folders) and git state again. */
  refresh(): Promise<void>;
  /** Shows an error, or clears it with null. */
  report(error: string | null): void;
  /** Says what a change left to say (where a deleted Page's copy is), or clears it. */
  notice(text: string | null): void;
  /** Opens a Page in WRITE. */
  open(path: string): Promise<void>;
  /** A Page moved: from `from` to `to` (null: deleted); the window's lists follow. */
  moved(from: string, to: string | null): void;
  /** The open Page was deleted, and is closed. */
  closed(): void;
}

export function createFileOps(host: FileOpsHost): SidebarContext["files"] {
  const { session } = host;

  /** Runs a change through slate-core on `space`, then reads the Space and git state again. */
  async function change(run: () => Promise<unknown>): Promise<boolean> {
    host.notice(null);
    try {
      await run();
      host.report(null);
      return true;
    } catch (e) {
      host.report(message(e));
      return false;
    } finally {
      await host.refresh();
    }
  }

  /** The open Page is about to be moved or deleted: its edits saved first. False if they couldn't be. */
  async function settle(path: string): Promise<boolean> {
    if (session.page?.path !== path) return true;
    await session.flush();
    return !session.blockedByConflict() && session.saveState === "saved";
  }

  return {
    createPage: async (path) => {
      const space = host.space();
      return !!space && change(() => api.createPage(space, path));
    },
    createFolder: async (path) => {
      const space = host.space();
      return !!space && change(() => api.createFolder(space, path));
    },
    movePage: async (from, to) => {
      const space = host.space();
      if (!space || !(await settle(from))) return false;
      const wasOpen = session.page?.path === from;
      if (!(await change(() => api.movePage(space, from, to)))) return false;
      host.moved(from, to);
      if (wasOpen && host.space() === space) {
        session.clear();
        await host.open(to);
      }
      return true;
    },
    deletePage: async (path) => {
      const space = host.space();
      if (!space || !(await settle(path))) return false;
      const wasOpen = session.page?.path === path;
      let copy = "";
      if (!(await change(async () => (copy = await api.deletePage(space, path))))) return false;
      host.notice(`Deleted ${path}; a copy is kept at ${copy}`);
      host.moved(path, null);
      if (wasOpen && host.space() === space) {
        session.clear();
        host.closed();
      }
      return true;
    },
  };
}
