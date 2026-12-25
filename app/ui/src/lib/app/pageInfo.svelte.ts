// What the window reads about its Space and open Page, each following the
// Page and Space as they change: the Space's git state (the status bar),
// the open Page's last commit and blame (the editor's gitsigns), its open
// Cards and questions (the status bar, once typing pauses), its grill round
// (WRITE's grill form, as the text is typed) and its backlinks. Each read
// keeps only the newest answer (`latest`).
import { untrack } from "svelte";
import { api, type Backlink, type GitState, type GrillRound, type OpenCounts } from "../api";
import type { GitInfo } from "../gitsigns";
import { latest } from "../latest";
import type { AppWindow } from "./window.svelte";

/** How long after the last edit the status bar recounts the Page's open Cards. */
const COUNTS_DELAY_MS = 200;

export class PageInfo {
  git = $state<GitState | null>(null);
  /** The open Page's last commit and blame, for the editor's gitsigns. */
  gitInfo = $state<GitInfo | null>(null);
  counts = $state<OpenCounts | null>(null);
  /** The open Page's grill round (as its text reads now), shown as a form; null when it isn't one. */
  grillRound = $state<{ path: string; round: GrillRound } | null>(null);
  /** The Pages linking to the open Page. */
  backlinks = $state<Backlink[]>([]);

  private readonly w: AppWindow;
  private readonly gitReads = latest();
  private readonly grillReads = latest();
  private readonly backlinkReads = latest();

  constructor(w: AppWindow) {
    this.w = w;

    $effect(() => {
      void w.session.page?.path;
      void w.space?.name;
      untrack(() => this.loadGitInfo());
    });

    // The status bar's open Cards and questions follow the text, once typing pauses.
    $effect(() => {
      const path = w.session.page?.path;
      const text = w.session.liveText;
      if (!path) {
        this.counts = null;
        return;
      }
      const timer = setTimeout(() => {
        api.pageCounts(path, text).then(
          (c) => {
            if (w.session.page?.path === path) this.counts = c;
          },
          () => {},
        );
      }, COUNTS_DELAY_MS);
      return () => clearTimeout(timer);
    });

    // A grill round Page previews as a form; it follows the text as typed.
    $effect(() => {
      const path = w.session.page?.path;
      const text = w.session.liveText;
      if (!path) {
        this.grillRound = null;
        return;
      }
      const newest = this.grillReads.start();
      api.grillRound(text).then(
        (round) => {
          if (newest() && w.session.page?.path === path) this.grillRound = round ? { path, round } : null;
        },
        () => {},
      );
    });

    $effect(() => {
      void w.session.page?.path;
      void w.space?.name;
      this.loadBacklinks();
    });
  }

  loadGitInfo() {
    const { space, session } = this.w;
    const name = space?.name;
    const path = session.page?.path;
    const newest = this.gitReads.start();
    if (!name || !path || !space?.exists) {
      this.gitInfo = null;
      return;
    }
    Promise.all([api.pageHead(name, path), api.pageBlame(name, path)]).then(
      ([base, blame]) => {
        if (newest() && this.w.session.page?.path === path) this.gitInfo = { base, blame };
      },
      () => {
        if (newest()) this.gitInfo = null;
      },
    );
  }

  /** The Space's git branch and uncommitted Pages, for the status bar. */
  refreshGit() {
    const space = this.w.space;
    if (!space?.exists) {
      this.git = null;
      return;
    }
    const name = space.name;
    api.gitState().then(
      (g) => {
        if (this.w.space?.name === name) this.git = g;
      },
      () => (this.git = null),
    );
  }

  /** Reads the open Page's backlinks, keeping only the newest answer. */
  loadBacklinks() {
    const { space, session } = this.w;
    const name = space?.name;
    const path = session.page?.path;
    const newest = this.backlinkReads.start();
    if (!name || !path || !space?.exists) {
      this.backlinks = [];
      return;
    }
    api.backlinks(name, path).then(
      (b) => {
        if (newest()) this.backlinks = b;
      },
      () => {
        if (newest()) this.backlinks = [];
      },
    );
  }
}
