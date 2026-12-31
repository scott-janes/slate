// History and REVIEW (slate-core `git`, `history`, `review`): git state,
// commits, diffs, blame and review entries; and a Page's open counts.
// Types only, as the app's commands send them; `lib/api.ts` re-exports them.

/** A Space's git state (slate-core `git::GitState`). */
export interface GitState {
  branch: string;
  /** Pages changed, new, deleted or renamed since the last commit. */
  uncommitted: number;
  /** Those Pages, Space-relative, sorted by path. */
  pages: GitPage[];
}

/** `[history]`: Pages are committed once no change has come for `quiet_seconds` (at least 5), except in the Spaces in `off`. */
export interface HistorySettings {
  quiet_seconds: number;
  off: string[];
  /** Spaces slate syncs with their remotes by itself. */
  auto_sync_spaces: string[];
  /** `slate mcp` syncs them itself, where no app runs (a server). */
  sync_without_app?: boolean;
}

/** Who made a change, as slate's commit subjects say (slate-core `history::By`). */
export type ChangedBy = "you" | "claude" | "outside";

/** A commit (slate-core `history::Commit`); `time` in seconds since the epoch. */
export interface Commit {
  hash: string;
  short: string;
  by: ChangedBy;
  author: string;
  subject: string;
  time: number;
}

/** A commit in the Space's log, with the Pages it changed (slate-core `history::LogEntry`). */
export interface LogEntry extends Commit {
  pages: string[];
}

/** One run of changed lines (slate-core `diff::Hunk`): 0-based line indexes, lines without endings. */
export interface Hunk {
  old_start: number;
  old: string[];
  new_start: number;
  new: string[];
}

/** What a commit changed in one Page. */
export interface CommitDiff {
  commit: Commit;
  before: string;
  after: string;
  hunks: Hunk[];
}

/** Who last changed a line, outside slate (slate-core `history::LineBlame`); `line` 1-based. */
export interface LineBlame {
  line: number;
  by: ChangedBy;
  who: string;
  time: number;
  short: string;
}

export type ReviewState = "pending" | "accepted" | "reverted";

/** A Page changed outside slate, in REVIEW's list (slate-core `review::ReviewEntry`). */
export interface ReviewEntry {
  path: string;
  by: ChangedBy;
  /** `Claude`, an author's name, or `outside slate`. */
  who: string;
  time: number;
  added: number;
  removed: number;
  state: ReviewState;
  /** The `plan.md` of the plan the Page sits in (REVIEW groups by it), or null. */
  plan: string | null;
  /** That plan's title: its first heading, else its folder's name. */
  plan_title: string | null;
}

/** A Page's change to review: what you last reviewed (`base`), the text now and the hunks between. */
export interface ReviewDiff {
  entry: ReviewEntry;
  /** `HEAD a5bed79`, `a5bed79` or `last reviewed`. */
  base_label: string;
  base: string;
  current: string;
  hunks: Hunk[];
}

/** The Space's repository, as REVIEW and History need it. */
export interface HistoryInfo {
  repo: boolean;
  remote: boolean;
  auto_commit: boolean;
  /** The branch tracks an upstream (`ahead`/`behind` are known then). */
  upstream: boolean;
  /** Commits only on the branch, as last fetched. */
  ahead: number;
  /** Commits only on the upstream, as last fetched. */
  behind: number;
}

/** What a sync did (slate-core `history::SyncOutcome`). */
export interface SyncOutcome {
  pulled: boolean;
  pushed: boolean;
  ahead: number;
  behind: number;
}

/** An uncommitted Page (slate-core `git::GitPage`). */
export interface GitPage {
  path: string;
  status: "modified" | "new" | "deleted" | "renamed";
}

/** What is still open on a Page (slate-core `cards::OpenCounts`). */
export interface OpenCounts {
  /** Cards with an unticked box. */
  cards: number;
  /** A grill round's unticked questions. */
  questions: number;
}

/** A login on the user's own server, whose `fingerprint` they confirmed. */
export interface ServerLogin {
  address: string;
  user: string;
  /** Used once, never kept; empty: the user's SSH keys. */
  password: string;
  fingerprint: string;
}

/** The fingerprint a server shows, and the one trusted before (null: not met). */
export interface ServerKey {
  fingerprint: string;
  trusted: string | null;
}

/** A project, and whether it stays on this computer. */
export interface ProjectPrivacy {
  name: string;
  private: boolean;
  /** Pages of it have been synced: making it private takes them off the other computers. */
  synced: boolean;
}
