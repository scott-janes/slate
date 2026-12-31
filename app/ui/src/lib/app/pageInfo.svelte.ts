// What the window reads about its Space and open Page, each following the
// Page and Space as they change: the Space's git state (the status bar),
// the open Page's last commit and blame (the editor's gitsigns), its open
// Cards and questions (the status bar, once typing pauses), its grill round
// (WRITE's grill form, as the text is typed), its backlinks and, for a
// ticket, its wave (WRITE's header); and the
// Space's Board counts (the status bar's `N awaiting · M doing`). Each read
// keeps only the newest answer (`latest`).
import { untrack } from "svelte";
import { api, type Backlink, type GitState, type GrillRound, type HistoryInfo, type OpenCounts } from "../api";
import { frontmatterFields } from "../frontmatter";
import type { GitInfo } from "../gitsigns";
import { latest } from "../latest";
import { type WaveChip, waveChip } from "../plan/waves";
import type { AppWindow } from "./window.svelte";

/** How long after the last edit the status bar recounts the Page's open Cards. */
const COUNTS_DELAY_MS = 200;

export class PageInfo {
  git = $state<GitState | null>(null);
  /** The Space's repository info (remote, upstream, ahead/behind) for the status bar's sync badge. */
  history = $state<HistoryInfo | null>(null);
  /** The open Page's last commit and blame, for the editor's gitsigns. */
  gitInfo = $state<GitInfo | null>(null);
  counts = $state<OpenCounts | null>(null);
  /** The open Page's grill round (as its text reads now) and its `page:` (the Page a skill works on), shown as a form; null when it isn't one. */
  grillRound = $state<{ path: string; round: GrillRound; page: string | null } | null>(null);
  /** The Pages linking to the open Page. */
  backlinks = $state<Backlink[]>([]);
  /** The open ticket's wave chip (its plan's stack), or null when it isn't an open ticket of a plan. */
  wave = $state<WaveChip | null>(null);
  /** The Space's Board (Agent view): how many cards await you and how many are doing (TODAY's read). */
  work = $state<{ awaiting: number; doing: number } | null>(null);

  private readonly w: AppWindow;
  private readonly gitReads = latest();
  private readonly grillReads = latest();
  private readonly backlinkReads = latest();
  private readonly workReads = latest();
  private readonly waveReads = latest();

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
          if (newest() && w.session.page?.path === path)
            this.grillRound = round ? { path, round, page: frontmatterFields(text).page?.value || null } : null;
        },
        () => {},
      );
    });

    $effect(() => {
      void w.session.page?.path;
      void w.space?.name;
      this.loadBacklinks();
    });

    // A ticket's wave follows the Page, and is read again on each mode switch (the Board may have moved its blockers).
    $effect(() => {
      void w.session.page?.path;
      void w.space?.name;
      void w.mode;
      untrack(() => this.loadWave());
    });

    // The Board counts follow the Space, and are read again on each mode switch.
    $effect(() => {
      void w.space?.name;
      void w.mode;
      untrack(() => this.loadWork());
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
      this.history = null;
      return;
    }
    const name = space.name;
    api.gitState().then(
      (g) => {
        if (this.w.space?.name !== name) return;
        this.git = g;
        if (g) {
          api.historyInfo(name).then(
            (h) => {
              if (this.w.space?.name === name) this.history = h;
            },
            () => {
              if (this.w.space?.name === name) this.history = null;
            },
          );
        } else {
          this.history = null;
        }
      },
      () => {
        if (this.w.space?.name !== name) return;
        this.git = null;
        this.history = null;
      },
    );
  }

  /** Reads the Space's Board counts for the status bar (null when there is no Space to read). */
  loadWork() {
    const space = this.w.space;
    const newest = this.workReads.start();
    if (!space?.exists) {
      this.work = null;
      return;
    }
    const name = space.name;
    // TODAY's read: its Page cards are the Board's Awaiting you and Doing (Agent view).
    api.today().then(
      (groups) => {
        const g = groups.find((g) => g.space === name);
        if (newest() && this.w.space?.name === name) this.work = g ? { awaiting: g.pages.length, doing: g.pages_in_progress.length } : null;
      },
      () => {
        if (newest()) this.work = null;
      },
    );
  }

  /** Reads the open ticket's wave from its plan's stack (nothing for a Page that isn't a ticket). */
  loadWave() {
    const { space, session } = this.w;
    const name = space?.name;
    const path = session.page?.path;
    const newest = this.waveReads.start();
    if (!name || !path || !space?.exists || frontmatterFields(session.liveText).type?.value !== "ticket") {
      this.wave = null;
      return;
    }
    api.planStack(name, path).then(
      (stack) => {
        const t = stack.find((t) => t.path === path);
        if (newest()) this.wave = t ? waveChip(t.wave, t.wave_issue) : null;
      },
      () => {
        if (newest()) this.wave = null;
      },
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
