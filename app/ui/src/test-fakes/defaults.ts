// The fake backend's defaults and options: settings, the leader catalog,
// the Spaces, insights, semantic search, history and conflicts (`FakeOptions`).
import { type Activity, type AgentKind, type AgentSessionInfo, type AgentsSettings, type AppMode, type Board, type Density, type ChangedBy, type CodeAnchor, type CodeComment, type CodeFile, type CodeServers, type Commit, type Definition, type GitState, type Guard, type HoverPart, type Insights, type LineBlame, type LiveSession, type Plan, type Presence, type ProjectPrivacy, type ProjectRepo, type RepoStatus, type ReviewState, type ReviewPage, type RunChoice, type RunPlace, type Settings, type SettingsView, type SpaceInfo, type StartNotice, type TicketRun, type TourStep, type TourView, type TranscriptTurn, defaultNotifications } from "../lib/api";
import { linesOf, type Hunk } from "../lib/diff";
import type { FakeUpdate } from "./updates";

function splice(text: string, start: number, len: number, put: string[]): string {
  const lines = linesOf(text);
  lines.splice(start, len, ...put);
  return lines.length ? `${lines.join("\n")}\n` : "";
}

/** Stand-in for slate-core's `diff::revert`: `next` with `hunk` put back as it was. */
export const revertHunk = (next: string, hunk: Hunk) => splice(next, hunk.new_start, hunk.new.length, hunk.old);

/** Stand-in for slate-core's `diff::apply`: `old` with `hunk` taken as it is now. */
export const applyHunk = (old: string, hunk: Hunk) => splice(old, hunk.old_start, hunk.old.length, hunk.new);

export interface Call {
  cmd: string;
  args: Record<string, unknown>;
}

export const defaultSettings = (): Settings => ({
  appearance: { theme: "tokyo-night-moon", font_size: 14 },
  editor: { vim: true, line_width: "full", line_numbers: "relative", show_frontmatter: false },
  preview: { layout: "side-by-side", scroll_sync: true },
  startup: { restore_session: true },
  keys: {
    leader: "space",
    leader_bindings: {
      "toggle-tree": "e",
      "quick-switcher": "ff",
      search: "fg",
      "recent-pages": "fb",
      "resume-search": "fr",
      history: "gg",
      sync: "gs",
      "close-page": "q",
      board: "bb",
      today: "bt",
      "toggle-preview": "p",
      "copy-for-claude": "c",
      "copy-link": "yy",
      "copy-file-ref": "yf",
      "copy-code": "yc",
      "mode-write": "1",
      "mode-plan": "2",
      "mode-review": "3",
      "mode-insights": "ti",
      "mode-today": "4",
      zen: "z",
      "command-palette": ":",
      "harpoon-add": "ha",
      "harpoon-menu": "hh",
      "harpoon-1": "h1",
      "harpoon-2": "h2",
      "harpoon-3": "h3",
      "harpoon-4": "h4",
      "new-from-template": "nt",
      "new-template": "nT",
      settings: ",",
      help: "?",
      "agent-run": "aa",
      "agent-pick": "as",
      "agent-run-options": "ao",
      "agent-panel": "ap",
      "diff-inline": "gd",
      "review-style": "gv",
      "weekly-review": "tw",
      format: "=",
    },
    shortcuts: {
      "quick-switcher": "cmd+p",
      "command-palette": "cmd+shift+p",
      "quick-capture": "cmd+shift+space",
      "toggle-preview": "cmd+\\",
      "run-agent": "cmd+enter",
    },
  },
  agents: defaultAgents(),
  notifications: defaultNotifications(),
});

/** Settings with which code reviews open in Diff, not in Hunks as they come. */
export const diffSettings = (code_review: Partial<Settings["code_review"]> = {}): Settings => ({
  ...defaultSettings(),
  code_review: { view: "by-file", open_in: "diff", ...code_review },
});

export const defaultAgents = (): AgentsSettings => ({
  default: "claude",
  idle_minutes: 30,
  run_mode: "auto",
  computer: "",
  max_at_once: 3,
  cleanup_days: 7,
  in_order_session: "new-per-ticket",
  terminal: null,
  claude_opens: "terminal",
  opencode_opens: "terminal",
  sw_skills: "",
  claude: { headless: "claude -p <prompt>", interactive: "claude <prompt>" },
  opencode: { headless: "opencode run <prompt>", interactive: "opencode --prompt <prompt>" },
  t3: { headless: "t3 thread start . <prompt> --json", interactive: "t3 thread start . <prompt>" },
  claude_model: "",
  opencode_model: "",
  t3_provider: "",
  t3_model: "",
  steps: {},
  t3_output: "live",
  t3_poll_secs: 1,
});

/** Stand-in for slate-core's leader action labels (`LeaderAction::label`), in its order. */
const FAKE_LEADER_LABELS: Record<string, string> = {
  "toggle-tree": "Sidebar",
  "quick-switcher": "Quick switcher",
  search: "Search all Pages",
  "recent-pages": "Open or recent Pages",
  "resume-search": "Resume last search",
  history: "History",
  sync: "Sync",
  "close-page": "Close Page",
  board: "Board",
  today: "Today",
  "toggle-preview": "Toggle preview",
  "copy-for-claude": "Copy for agent",
  "copy-link": "Copy link",
  "copy-file-ref": "Copy file:line reference",
  "copy-code": "Copy selection as code block",
  "mode-write": "WRITE",
  "mode-plan": "BOARD",
  "mode-review": "REVIEW",
  "mode-insights": "Insights",
  "mode-today": "TODAY",
  zen: "Zen",
  "command-palette": "Command palette",
  "harpoon-add": "Pin this Page",
  "harpoon-menu": "Pins menu",
  "harpoon-1": "Pin 1",
  "harpoon-2": "Pin 2",
  "harpoon-3": "Pin 3",
  "harpoon-4": "Pin 4",
  "new-from-template": "New from template",
  "new-template": "New template",
  settings: "Settings",
  help: "Help",
  "agent-run": "Run with the default agent",
  "agent-pick": "Run with an agent…",
  "agent-run-options": "Run with options…",
  "agent-panel": "Agent panel",
  "diff-inline": "Diff inline / side by side",
  "review-style": "Code review as Diff / Hunks / Tour",
  "weekly-review": "Weekly review",
  format: "Format Page",
};

/** Stand-in for slate-core's reserved shortcuts (`RESERVED_SHORTCUTS`), a few of them. */
const FAKE_RESERVED: Record<string, string> = {
  "cmd+,": "Settings",
  "cmd+shift+o": "the Space switcher",
  "ctrl+h": "focus the pane left",
  "ctrl+o": "jump back",
  "ctrl+y": "accept the grill suggestion",
  "ctrl+enter": "send a fully answered grill round's answers to its agent",
  "ctrl+q": "open the picker's marked Pages as the Buffers list",
  "cmd+c": "Copy",
};

/** What a settings view carries beside the settings: slate-core's leader actions, groups and reserved shortcuts. */
export const fakeCatalog = (): Pick<SettingsView, "leader_actions" | "leader_groups" | "reserved_shortcuts" | "defaults"> => ({
  defaults: defaultSettings(),
  leader_actions: Object.entries(FAKE_LEADER_LABELS).map(([name, label]) => ({
    name,
    label,
    keys: defaultSettings().keys.leader_bindings[name],
  })),
  leader_groups: [
    { prefix: "a", label: "Agents" },
    { prefix: "f", label: "Find" },
    { prefix: "g", label: "History" },
    { prefix: "b", label: "Board" },
    { prefix: "h", label: "Harpoon" },
    { prefix: "n", label: "New" },
    { prefix: "t", label: "Insights" },
    { prefix: "y", label: "Copy" },
  ],
  reserved_shortcuts: Object.entries(FAKE_RESERVED).map(([shortcut, what]) => ({ shortcut, what })),
});

/** The built-in templates' names, in order (their text is slate-core's). */
export const BUILT_IN_TEMPLATES = ["Plan", "Grill round", "Spec", "Ticket", "Review", "Retro", "Handoff", "ADR"];

/** Rough stand-in for slate-core's `Keys::validate` (its real rules are tested in Rust). */
export function fakeKeysProblem(keys: Settings["keys"]): string | null {
  const leader = Object.entries(keys.leader_bindings).filter(([, k]) => k);
  for (const [i, [a, ka]] of leader.entries()) {
    for (const [b, kb] of leader.slice(i + 1)) {
      if (ka === kb) return `leader bindings ${a} and ${b} are both "${ka}"`;
      const [short, long] = ka.length < kb.length ? [[a, ka], [b, kb]] : [[b, kb], [a, ka]];
      if (long[1].startsWith(short[1]))
        return `leader binding ${short[0]} ("${short[1]}") is the start of ${long[0]} ("${long[1]}"), which could never be typed`;
    }
  }
  const reserved = FAKE_RESERVED;
  const shortcuts = Object.entries(keys.shortcuts ?? {}).filter(([, k]) => k);
  for (const [i, [a, ka]] of shortcuts.entries()) {
    if (reserved[ka]) return `shortcut ${a} ("${ka}") is already ${reserved[ka]}`;
    const twin = shortcuts.slice(i + 1).find(([, kb]) => kb === ka);
    if (twin) return `shortcuts ${a} and ${twin[0]} are both "${ka}"`;
  }
  return null;
}

export const spaceInfo = (name: string, more: Partial<SpaceInfo> = {}): SpaceInfo => ({
  name,
  path: `/Users/me/${name}`,
  default: false,
  mcp: "read-write",
  exists: true,
  ...more,
});

/** A comment of a fake code review. */
export type FakeComment = { text: string } & Partial<Omit<CodeComment, "id" | "check" | "nit" | "blocking" | "for_agent">> & {
    /** Where slate-core follows its line to, for one of an earlier round. */
    now?: Omit<CodeAnchor, "id">;
  };
/** A review's Page as the fake keeps it: its comments as written, a nit's `NBD:` and a finding's `check:` in its text. */
export type FakeReviewPage = Omit<ReviewPage, "comments"> & { comments: (Omit<CodeComment, "check" | "nit" | "blocking" | "for_agent"> & Pick<FakeComment, "now">)[] };
/** A changed file of a fake code review; its hunks and counts are worked out from its texts. */
export type FakeCodeFile = { path: string } & Partial<Pick<CodeFile, "old_path" | "base" | "head" | "no_text">>;

/** A step of a fake tour; `hunks`: what it covers, as `path` (all of a file) or `path#1` (its second hunk), where that is shown. */
export type FakeTourStep = { title: string; hunks?: string[] } & Partial<Omit<TourStep, "hunks">>;

/** A commit of a fake code review, compared with the one before it. */
export type FakeCodeCommit = { sha: string; subject: string; merge?: boolean; files?: FakeCodeFile[] };

export interface FakeOptions {
  /** What each built ticket or plan changed, by its path (slate-core `code_review`); a Page waits for one by its frontmatter and `_config.md`. */
  codeReviews?: Record<string, FakeCodeFile[]>;
  /** What is already said in a code review, by the path of its ticket or plan (slate-core reads it from the review's own Page). */
  codeComments?: Record<string, { comments?: FakeComment[]; viewed?: string[] }>;
  /** What changed since the user's last round of a code review, and the commit that ended at (Request changes sets it), or why there is none. */
  codeRounds?: Record<string, { since?: string; lost?: string; files?: FakeCodeFile[] }>;
  /** The steps of a code review's tour, by the path of its ticket or plan (slate-core reads them from the review's own Page). */
  codeTours?: Record<string, FakeTourStep[]>;
  /** How the tours that another model writes stand, by the same (the app's `TourView`); **Write the tour** puts one there, being written. */
  codeTourRuns?: Record<string, Partial<TourView>>;
  /** The commits of a code review, oldest first, by the path of its ticket or plan: what each changed. Which one a comment (or a line) belongs to goes by what it quotes. */
  codeCommits?: Record<string, FakeCodeCommit[]>;
  /** What opening a code review says of its language servers (slate-core `lsp::CodeServers`); default: none answers for any file. */
  codeServers?: Partial<CodeServers>;
  /** What they say, by `<path>:<line>:<column>` of a symbol's start. */
  codeHovers?: Record<string, HoverPart[]>;
  /** Where they say it is defined, by the same; default: nowhere they know. */
  codeDefinitions?: Record<string, Definition>;
  /** Where the language servers' programs are, by what Settings has as their command (default: none is here). */
  serverPaths?: Record<string, string>;
  /** Why Request changes starts no agent (the app's `ChangesSent.held`). */
  changesHeld?: string;
  /** Paths the review gate holds (slate-core `Space::review_gate`): their card's step waits for a review. */
  reviewGate?: string[];
  /** The in-progress guard by path (slate-core `in_progress`, from agent activity): a guarded card or ticket row offers no step; `next_step` carries it. */
  guards?: Record<string, Guard>;
  /** A plan's Ticket Run Plan by plan path (slate-core `ticket_runs`); absent: one ticket, as Run always did. */
  ticketRuns?: Record<string, Omit<TicketRun, "plan">>;
  /** Run with options…'s tickets by plan path (slate-core `run_options`). */
  runChoices?: Record<string, RunChoice[]>;
  settings?: Settings;
  fonts?: string[];
  /** The configured Spaces; the first is this window's. Default: `notes`. */
  spaces?: SpaceInfo[];
  /** The Page this window reopens from the last session. */
  page?: string;
  /** This window's app mode from the last session (default WRITE). */
  mode?: AppMode;
  /** slate was started by `slate capture`. */
  startedByCapture?: boolean;
  /** This window's Board density from the last session (default comfortable). */
  density?: Density;
  /** What the folder picker returns (null: cancelled). */
  picked?: string | null;
  /** The Space's git state; null (the default) when it isn't a git repo. */
  git?: GitState | null;
  /** The system clipboard's text. */
  clipboard?: string;
  /** The Pages of the other Spaces, by Space name (the first Space's are `pages`). */
  spacePages?: Record<string, Record<string, string>>;
  /** Harpoon pins by Space name. */
  pins?: Record<string, string[]>;
  /** Image files in the first Space, by Space-relative path: their base64 data. */
  images?: Record<string, string>;
  /** How long ago (seconds) Pages were last written, by path: `recent_pages` lists these newest first. */
  ages?: Record<string, number>;
  /** What a run must ask first (`run_place`), until `set_run_project` answers it; absent: every run is placed. */
  runPlace?: RunPlace;
  /** The projects and which are private (`project_privacy`). */
  projectPrivacy?: ProjectPrivacy[];
  /** Connect's Projects (`project_repos`), each with its repo. */
  projectRepos?: ProjectRepo[];
  /** Updating slate: the newer one found (default: none). */
  update?: FakeUpdate;
  /** The agent CLIs found (default: claude only). */
  agentPaths?: Partial<Record<AgentKind, string>>;
  /** Connect's checks that pass, per agent, over the default (a found CLI; Claude's sw skills; no MCP). */
  connected?: Partial<Record<AgentKind, Partial<Record<"cli" | "mcp" | "skills", boolean>>>>;
  /** What `sw_plugin_notices` answers the first time (later: nothing). */
  swNotices?: StartNotice[];
  /** Connect fixes that fail, by `<agent>:<check>`: the error `agent_connect_fix` throws. */
  fixFails?: Record<string, string>;
  /** Agents whose `agent_model_options` fails (the picker falls back to a text field). */
  modelOptionsFail?: AgentKind[];
  /** Agent sessions writing Pages lately (`presence`). */
  presence?: Presence[];
  /** What agent sessions are doing (`agent_activity`). */
  activity?: Activity[];
  /** Each plan's (or lone Page's) sessions (`plan_sessions`), by its `plan.md` or path. */
  sessions?: Record<string, Omit<AgentSessionInfo, "current">[]>;
  /** Each plan's current agent session (`<agent>:<id>`, kept in the run store), by its `plan.md`. */
  currentSessions?: Record<string, string>;
  /** Agent transcripts (`session_transcript`), by session id. */
  transcripts?: Record<string, TranscriptTurn[]>;
  /** The sessions at work (`live_sessions`). */
  live?: LiveSession[];
  /** The first Space's history (absent: no commits; `git` decides whether it is a repo). */
  history?: FakeHistory;
  /** Tickets' repo status by path (`repo_status`; absent: no repo). */
  repo?: Record<string, RepoStatus | null>;
  /** Semantic search is on (default off, the model not downloaded). */
  semantic?: boolean;
  /** Embedder models already in the cache (`semantic_model_list`'s `downloaded`; default: the model semantic search uses when `semantic`). */
  downloadedModels?: string[];
  /** INSIGHTS' numbers for a range and Space (absent: an empty Space's, from `emptyInsights`). */
  insights?: (days: number, space: string | null) => Insights;
}

/** The fake's range ends on its today; every day of it, oldest first. */
function rangeDays(days: number): string[] {
  const end = Date.UTC(2026, 11, 24);
  return Array.from({ length: days }, (_, i) => new Date(end - (days - 1 - i) * 86_400_000).toISOString().slice(0, 10));
}

/** INSIGHTS over Spaces with nothing in them yet (the numbers' rules are slate-core's, tested in Rust). */
export function emptyInsights(days: number, spaces: string[]): Insights {
  const all = rangeDays(days);
  const zero = (project: string) => ({ project, open: 0, in_progress: 0, blocked: 0, done: 0 });
  return {
    from: all[0],
    to: all[all.length - 1],
    days,
    spaces,
    throughput: { days: all.map((date) => ({ date, count: 0 })), total: 0, per_day: 0, best: null, items: [] },
    cycle: {
      count: 0,
      median: null,
      p90: null,
      weeks: ["w47", "w48", "w49", "w50", "w51", "w52"].map((label, i) => ({
        label,
        start: new Date(Date.UTC(2026, 10, 16) + i * 7 * 86_400_000).toISOString().slice(0, 10),
        median: null,
        count: 0,
      })),
      earlier: null,
      change_pct: null,
      items: [],
    },
    grill: { rounds: 0, closed: 0, open_rounds: 0, questions: 0, answered: 0, accepted: 0, avg_hours: null, items: [] },
    blocked: { groups: [], items: [] },
    stale: { days: 7, items: [] },
    projects: { rows: [], total: zero("total"), items: [] },
  };
}

/** What the fake says while semantic search is off (the app's `Unavailable::Off`). */
export const SEMANTIC_OFF =
  "semantic search is off: turn it on in slate's Settings → Search (it downloads the all-MiniLM-L6-v2 model, about 91 MB), or search with `mode: text`";

/** The fake's model download size (slate-core `MODEL_BYTES`). */
export const FAKE_MODEL_BYTES = 91_102_036;

/**
 * The first Space's history, as rough stand-ins for slate-core's history
 * and REVIEW (tested in Rust against real git): the Pages' text at their
 * last commit, their commits, blame, and REVIEW's changed Pages with the
 * text you last reviewed.
 */
export interface FakeHistory {
  /** Each Page's text at HEAD (null for none: the gutter shows no marks). */
  heads?: Record<string, string>;
  /** Each Page's commits, newest first; `space_history` lists them all. */
  commits?: Record<string, Commit[]>;
  /** A commit's text of a Page: `<hash>:<path>`. */
  texts?: Record<string, string>;
  blame?: Record<string, LineBlame[]>;
  /** Pages changed outside slate: what you last reviewed and who changed it. */
  review?: Record<string, { base: string; by: ChangedBy; who: string; time: number; reviewed?: { state: ReviewState; added: number; removed: number } }>;
  /** The repository has a remote (Push shows). */
  remote?: boolean;
  /** The remote's URL (`space_remote`; null when it has none). */
  remoteUrl?: string | null;
  /** The fingerprint trusted before for the user's own server (`server_key`). */
  serverTrusted?: string | null;
  /** The branch tracks an upstream. */
  upstream?: boolean;
  ahead?: number;
  behind?: number;
}

/** A conflict's losing side, kept in the Space's data folder (`keep_conflict`). */
export interface Kept {
  space: string;
  path: string;
  text: string;
  /** Where it was kept. */
  file: string;
}


/** The fake's today: Thursday 2026-12-24 (this week from Monday 2026-12-21). */
export const FAKE_TODAY = "2026-12-24";

/** A frontmatter value of a Page's text. */
