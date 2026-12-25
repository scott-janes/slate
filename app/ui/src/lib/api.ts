// The app's Tauri commands (app/src/app.rs), typed. Everything the UI asks
// of slate-core goes through here; component tests fake it with mockIPC.
import { invoke } from "@tauri-apps/api/core";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

export type ThemeId =
  | "tokyo-night-moon"
  | "tokyo-night-storm"
  | "tokyo-night-night"
  | "tokyo-night-day"
  | "catppuccin-mocha"
  | "catppuccin-latte"
  | "slate-dark"
  | "slate-light";

export type LineWidth = "full" | number;
export type LineNumbers = "absolute" | "relative" | "off";
export type PreviewLayout = "side-by-side" | "hidden" | "preview-only";

/** An action a leader binding runs: a slate-core `LeaderAction` name (`SettingsView.leader_actions`). */
export type LeaderAction = string;

/** A shortcut that works anywhere in the window (slate-core `GlobalAction`). */
export type GlobalAction = "quick-switcher" | "command-palette" | "quick-capture" | "toggle-preview" | "run-agent";

/** What a window shows (slate-core `session::AppMode`); kept per window in the session. */
export type AppMode = "write" | "plan" | "review" | "insights" | "today";

/** The `[appearance]`, `[editor]`, `[preview]`, `[startup]` and `[keys]` sections of config.toml. */
export interface Settings {
  appearance: {
    theme: ThemeId;
    /** Left out (or null) for the default font. */
    font_family?: string | null;
    font_size: number;
  };
  editor: {
    vim: boolean;
    line_width: LineWidth;
    line_numbers: LineNumbers;
  };
  preview: {
    layout: PreviewLayout;
    /** The preview follows the editor's scroll position. */
    scroll_sync: boolean;
  };
  startup: {
    /** The Space that opens first; left out (or null) for the default Space. */
    space?: string | null;
    /** Reopen the last session's windows and their open Pages. */
    restore_session: boolean;
    /** The app mode a window opened fresh (not restored) starts in; TODAY by default. */
    mode?: AppMode;
  };
  keys: {
    /** `"space"` or one character, pressed in Vim normal mode. */
    leader: string;
    /** The keys typed after the leader, by action; `""` is unbound. Every action is present. */
    leader_bindings: Record<LeaderAction, string>;
    /** Global shortcuts such as `"cmd+shift+p"` (modifiers cmd, ctrl, alt, shift in that order); `""` is unbound. */
    shortcuts: Record<GlobalAction, string>;
  };
  /** `[agents]`: the agent runner (slate-core `AgentsSettings`). Left out: the defaults. */
  agents?: AgentsSettings;
  /** `[history]`: auto-commit (slate-core `settings::History`). Left out: the defaults. */
  history?: HistorySettings;
  /** `[notifications]` (slate-core `NotificationSettings`). Left out: the defaults. */
  notifications?: NotificationSettings;
  /** `[semantic]`: switched only by `enableSemantic`/`disableSemantic` (saving settings keeps it). */
  semantic?: { enabled: boolean };
}

/** When slate notifies: a Card new to Awaiting you, or an agent run that finished. */
export interface NotificationSettings {
  enabled: boolean;
  /** Spaces that never notify; every other Space does. */
  muted_spaces: string[];
  /** Quiet from `quiet_from` up to `quiet_to` (`HH:MM`, crossing midnight when needed). */
  quiet_hours: boolean;
  quiet_from: string;
  quiet_to: string;
  /** Only priority 1 Cards notify. */
  priority_one_only: boolean;
  /** A finished agent run notifies. */
  agent_runs: boolean;
}

/** Quick capture: a todo onto `todo.md` or a note into the Inbox, of the default Space. */
export interface Capture {
  kind: "todo" | "note";
  text: string;
}

/** Where quick capture saves: a Space and a Page in it. */
export interface CaptureTarget {
  space: string;
  path: string;
}

/** An agent CLI slate can run (slate-core `AgentKind`). */
export type AgentKind = "claude" | "opencode";

export type AgentTerminal = "wezterm" | "terminal" | "ghostty" | "iterm";

/** How a run happens: headless (streamed into the Agent panel) or in a terminal. */
export type RunMode = "headless" | "terminal";

export interface AgentsSettings {
  default: AgentKind;
  /** A live session's process ends after this many idle minutes. */
  idle_minutes: number;
  /** Where terminal runs open; absent or null: WezTerm when installed, else Terminal. */
  terminal?: AgentTerminal | null;
  /** The sw plugin's `skills/` folder, for OpenCode (which can't run `/sw:` commands). */
  sw_skills: string;
  claude: { headless: string; interactive: string };
  opencode: { headless: string; interactive: string };
}

/** One agent in Settings → Agents. */
export interface AgentInfo {
  name: AgentKind;
  label: string;
  /** Its CLI, if found. */
  path: string | null;
  /** The exact headless command a plan's first run uses. */
  headless: string;
  /** The exact terminal command. */
  interactive: string;
}

export interface AgentsView {
  agents: AgentInfo[];
  settings: AgentsSettings;
}

/** One Connect check: CLI found, slate MCP connected, sw skills available. */
export interface ConnectCheck {
  id: "cli" | "mcp" | "skills";
  label: string;
  ok: boolean;
  detail: string;
  fix: {
    /** The exact command (one per line). */
    command: string;
    /** slate runs it after you confirm; otherwise it is shown to copy. */
    runnable: boolean;
    /** A config file edit, as a diff. */
    diff: string | null;
    note: string;
  } | null;
}

export interface ConnectStatus {
  agent: AgentKind;
  checks: ConnectCheck[];
}

/** One agent run (app `RunRecord`). */
export interface AgentRun {
  id: number;
  space: string;
  page: string;
  plan: string | null;
  /** Its plan's `uid:`: the run log it is kept in. */
  plan_uid?: string | null;
  agent: AgentKind;
  mode: RunMode;
  command: string;
  prompt: string;
  session: string | null;
  /** Unix seconds. */
  started: number;
  ended: number | null;
  exit_code: number | null;
  /** Pages changed outside slate while it ran. */
  pages: string[];
  running: boolean;
}

/** A Page's next step as the run buttons say it (slate-core `NextStep`, from Copy for Claude's mapping). */
export interface NextStep {
  /** The sw command: `grill`, `spec`, `tickets`, `build`, `pickup`, `triage`. */
  command: string;
  /** The step in words: "Write spec" (the Board card's run icon). */
  step: string;
  /** The button: "Build TICK-021", else "<step> with <agent>". */
  label: string;
  /** What Copy for Claude copies. */
  copy: string;
  mode: RunMode;
}

/** One agent session of a plan (slate-core `SessionSummary`, with whether a transcript is there). */
export interface AgentSessionInfo {
  agent: AgentKind;
  id: string;
  /** Unix seconds (0 with no runs yet). */
  started: number;
  last_active: number;
  live: boolean;
  /** The plan's `agent_session:`. */
  current: boolean;
  run_count: number;
  pages: string[];
  /** Newest first. */
  runs: AgentRun[];
  /** "View conversation" has the agent's own transcript to open. */
  transcript: boolean;
}

/** A plan's Sessions view. */
export interface PlanSessions {
  plan: string;
  title: string;
  sessions: AgentSessionInfo[];
}

/** An agent session at work now (the PLAN sidebar's Agents tab). */
export interface LiveSession {
  id: string;
  agent: string;
  plan: string | null;
  plan_title: string | null;
  pages: string[];
  last_seen: number;
}

/** One turn of an agent's own transcript (slate-core `transcript::Turn`). */
export interface TranscriptTurn {
  role: "user" | "assistant" | "tool";
  text: string;
  at: string | null;
}

export type AgentEvent = { kind: "run"; run: AgentRun } | { kind: "output"; run: number; line: string };

/** An agent session writing Pages lately (slate-core `SessionPresence`). */
export interface Presence {
  id: string;
  /** The MCP client's name, e.g. `claude-code`. */
  client: string;
  last_seen: number;
  pages: { space: string; path: string; at: number }[];
}

export interface SettingsView {
  settings: Settings;
  /** Installed font families, sorted. */
  fonts: string[];
  /** The font in use (the chosen one if installed, else the default). */
  font: string;
  /** The font used when none is chosen (Monaspace Neon NF, Monaspace Neon or ui-monospace). */
  default_font: string;
  /** The keybindings' defaults (slate-core `Keys::default`). */
  default_keys: Settings["keys"];
  /** Every setting as slate ships it (slate-core `Settings::default`), for "Reset to defaults". */
  defaults: Settings;
  /** Every leader action, in order: its name, label and default keys. */
  leader_actions: { name: LeaderAction; label: string; keys: string }[];
  /** Names for the first keys of multi-key leader bindings (which-key groups). */
  leader_groups: { prefix: string; label: string }[];
  /** The shortcuts no global shortcut may take (slate's own and macOS's), and what each does. */
  reserved_shortcuts: { shortcut: string; what: string }[];
}

/** The Space shown in this window. */
export interface SpaceView {
  name: string;
  /** The Space's folder. */
  path: string;
  /** Whether the folder is there; if not, the app offers to create it. */
  exists: boolean;
  /** Space-relative Page paths, sorted. */
  pages: string[];
  /** Every folder, empty ones included, sorted. */
  folders: string[];
  /** The Page to reopen: the one this window had open last session. */
  page: string | null;
  /** This window's app mode, from the session. */
  mode: AppMode;
}

/** What `slate mcp` (Claude) may do in a Space. */
export type McpAccess = "read-write" | "read-only";

/** A configured Space, for the switcher and Settings. */
export interface SpaceInfo {
  name: string;
  path: string;
  default: boolean;
  mcp: McpAccess;
  exists: boolean;
}

export interface ToggledTask {
  /** The box is now ticked. */
  done: boolean;
  /** The Page's whole text as written. */
  text: string;
}

/** What became of a save: written, or refused because the Page changed on disk since the text it was based on. */
export type Saved = { kind: "saved" } | { kind: "changed"; /** The Page's text on disk now. */ disk: string };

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

/** The statuses a Card can be set to (slate-core `cards::CardStatus::ALL`); `todo` is a personal todo. */
export const CARD_STATUSES = ["awaiting-you", "in-progress", "blocked", "todo"] as const;
/** A status a Card can be set to (slate-core `cards::CardStatus`). */
export type CardStatus = (typeof CARD_STATUSES)[number];

/** Whether a status as written is one a Card can be set to. */
export const isCardStatus = (status: string): status is CardStatus =>
  (CARD_STATUSES as readonly string[]).includes(status);

/** A Card (slate-core `cards::Card`): a task line with a status, or a whole grill round. */
export interface Card {
  /** `<path>:<line>:<hash>`; edits by id fail if the line has changed since. */
  id: string;
  space: string;
  path: string;
  /** 1-based line in the file. */
  line: number;
  title: string;
  /** The box is ticked. */
  done: boolean;
  /** As written: usually a `CardStatus` (a grill round's is `answered` once done). */
  status: string;
  project: string | null;
  kind: string | null;
  agent: string;
  priority: 1 | 2 | 3 | null;
  /** `YYYY-MM-DD`. */
  done_date: string | null;
  /** `YYYY-MM-DD`: the day a todo is for (`[due: …]`). */
  due: string | null;
  /** On `todo.md`: the heading the todo is under. */
  group: string | null;
  /** A personal todo (on `todo.md`, or `status: todo`) rather than an agent Card. */
  personal: boolean;
  /** For a grill round's Card: its open and total questions. */
  round: { open: number; total: number } | null;
  /** A Page card (the agent Board's one card per Page): its own fields. Its `id` is its path, `line` 1, `status` its column. */
  page?: PageInfo;
}

/** The columns a Page card can be in (slate-core `page_cards::Column`). */
export type PageColumn = "awaiting-you" | "todo" | "in-progress" | "blocked" | "done";

/** What a Page card has beyond a Card's fields (slate-core `page_cards::PageCard`). */
export interface PageInfo {
  column: PageColumn;
  /** Its frontmatter `type:`. */
  type: string | null;
  /** Frontmatter `status:` and `state:` as written. */
  status: string | null;
  state: string | null;
  /** Open and total task lines (a grill round: its questions). */
  progress: { open: number; total: number };
  /** In Awaiting you: its one action, in plain words (slate-core `page_cards::Action`). */
  action: PageAction | null;
  /** A ticket's, grill round's or spec's plan: its `plan.md`. */
  plan: string | null;
  /** A plan's tickets, counted (open: not in Done) and each with its state. */
  tickets: Rollup | null;
  /** Counted on its plan's card instead of shown as its own. */
  rolled_up: boolean;
  /** A plan's Jira badge (frontmatter `ticket:`); absent or null without one. */
  jira?: Jira | null;
  /** Its next step when that is an agent's ("Write spec", "Make tickets", "Build"): the card's run icon. */
  run?: string | null;
}

/** A plan's Jira issue (slate-core `pipeline::Jira`): slate never calls Jira. */
export interface Jira {
  key: string;
  /** `ticket_type:` (Story, Bug, …). */
  type: string | null;
  /** The link in the plan's `## Ticket` section. */
  url: string | null;
}

/** A plan's stages, in order (slate-core `pipeline::StageId`). */
export type StageId = "idea" | "grill" | "spec" | "tickets" | "build" | "check" | "done";
export type StageState = "active" | "done" | "skipped" | "waiting";

/** One Page in a stage (slate-core `pipeline::StageItem`). */
export interface StageItem {
  path: string;
  title: string;
  /** A ticket's id, else the file name (the plan: its title). */
  label: string;
  state: string | null;
  /** A grill round's open questions, a review's open fixes. */
  open: number | null;
}

export interface Stage {
  id: StageId;
  label: string;
  state: StageState;
  items: StageItem[];
}

/** A plan's pipeline (slate-core `pipeline::Pipeline`). */
/** One Card or Page behind an INSIGHTS tile (slate-core `insights::Item`). */
export interface InsightItem {
  space: string;
  path: string;
  /** A line Card's 1-based line; null for a Page. */
  line: number | null;
  title: string;
  /** The number it adds, in words: `19d`, `6.0d`, `1 open`. */
  detail: string;
}

export interface DayCount {
  /** `YYYY-MM-DD`. */
  date: string;
  count: number;
}

export interface WeekCycle {
  /** `w52`: the ISO week. */
  label: string;
  start: string;
  median: number | null;
  count: number;
}

export interface EditGroup {
  label: string;
  claude: number;
  you: number;
}

export interface ProjectRow {
  project: string;
  open: number;
  in_progress: number;
  blocked: number;
  done: number;
}

/** INSIGHTS' numbers, all computed in slate-core (`insights::Insights`); the UI only draws them. */
export interface Insights {
  from: string;
  to: string;
  days: number;
  spaces: string[];
  throughput: { days: DayCount[]; total: number; per_day: number; best: DayCount | null; items: InsightItem[] };
  cycle: {
    count: number;
    median: number | null;
    p90: number | null;
    weeks: WeekCycle[];
    earlier: number | null;
    change_pct: number | null;
    items: InsightItem[];
  };
  grill: {
    rounds: number;
    closed: number;
    open_rounds: number;
    questions: number;
    answered: number;
    accepted: number;
    avg_hours: number | null;
    items: InsightItem[];
  };
  edits: { claude: number; you: number; groups: EditGroup[]; items: InsightItem[] };
  stale: { days: number; items: InsightItem[] };
  projects: { rows: ProjectRow[]; total: ProjectRow; items: InsightItem[] };
}

/** The weekly review page: where it is, and whether this run wrote it (never over one that is there). */
export interface WeeklyReview {
  path: string;
  created: boolean;
}

export interface Pipeline {
  plan: string;
  title: string;
  state: string | null;
  jira: Jira | null;
  stages: Stage[];
}

/** A ticket in its plan's stack (slate-core `pipeline::StackTicket`). */
export interface StackTicket {
  path: string;
  id: string;
  title: string;
  state: string | null;
  branch: string | null;
  blocked_by: string[];
  /** Ids in `blocked_by` no ticket of the plan has. */
  missing: string[];
  /** 0 with no blockers, else one more than its deepest blocker. */
  depth: number;
}

/** A commit as a card shows it. */
export interface CommitLine {
  short: string;
  subject: string;
  /** Seconds since the epoch. */
  time: number;
}

/** A ticket's pull request, from `gh` (slate-core `repo_status::PrStatus`). */
export interface PrStatus {
  number: number;
  state: "open" | "draft" | "merged" | "closed";
  url: string;
  checks: "passing" | "failing" | "pending" | "none";
}

/** A ticket's repo status (slate-core `repo_status::RepoStatus`). */
export interface RepoStatus {
  repo: string;
  flow: "trunk" | "stacked";
  base: string;
  /** The ticket's branch (stacked), or the base branch (trunk). */
  branch: string | null;
  exists: boolean;
  checked_out: boolean;
  ahead: number;
  behind: number;
  /** Uncommitted files, while the branch is checked out. */
  dirty: number;
  last_commit: CommitLine | null;
  /** Trunk: the ticket's `TICK-NNN:` commits on the base branch, newest first. */
  commits: CommitLine[];
  pr: PrStatus | null;
}

/** What Enter does on a card in Awaiting you. */
export interface PageAction {
  kind: "answer" | "approve" | "review" | "open";
  /** "Answer 3 questions", "Approve spec", "Review TICK-011". */
  label: string;
}

/** A plan card's tickets (slate-core `page_cards::Rollup`). */
export interface Rollup {
  open: number;
  total: number;
  tickets: { path: string; id: string; title: string; state: string | null; column: PageColumn }[];
}

/** A change to a Page card (slate-core `page_cards::PageEdit`), written to its frontmatter. */
export interface PageEdit {
  column?: PageColumn;
  priority?: 1 | 2 | 3;
  done?: boolean;
}

/** Whose Cards the Board shows (slate-core `board::BoardView`). */
export type BoardView = "agent" | "personal" | "all";

/** One Space's todos as TODAY shows them (slate-core `todos::TodoList`). */
export interface TodoList {
  space: string;
  /** `todo.md` (it may not exist yet). */
  path: string;
  /** Open, with no due date or due today or earlier: `todo.md`'s in file order first. */
  today: Card[];
  /** Open and due after today, soonest first. */
  upcoming: Card[];
  /** Ticked today. */
  done_today: Card[];
}

export type DoneWindow = "this-week" | "last-week" | "all";

/** What the Board shows (slate-core `board::BoardFilter`); null matches anything. */
export interface BoardFilter {
  project: string | null;
  agent: string | null;
  kind: string | null;
  done: DoneWindow;
  view: BoardView;
}

/**
 * The Board in columns (slate-core `board::PageBoard`): Page cards in the
 * Agent view, todos (line Cards) in Personal, both in All.
 */
export interface Board {
  /** Page cards to do, then (Personal, All) open todos not in progress. */
  todo: Card[];
  /** Priority order. */
  awaiting: Card[];
  in_progress: Card[];
  blocked: Card[];
  /** Newest Done date first. */
  done: Card[];
  /** Open Cards from the most recently modified Pages first. */
  recent: Card[];
  facets: { projects: string[]; agents: string[]; kinds: string[] };
  /** When each Page with a Card on the Board was last modified (seconds since the epoch), by path. */
  modified: Record<string, number>;
}

/** A plan folder (slate-core `board::Plan`). */
export interface Plan {
  folder: string;
  /** Its plan.md. */
  path: string;
  title: string;
  state: string | null;
  specs: { path: string; title: string }[];
  rounds: { path: string; title: string; status: string; open: number; total: number }[];
  tickets: { path: string; id: string; title: string; state: string | null }[];
}

/** An Inbox Page no project holds yet (slate-core `filing::Unfiled`). */
export interface Unfiled {
  path: string;
  title: string;
  /** `plan` or `note`. */
  kind: string;
  state: string | null;
}

/** A folder in `projects/` (slate-core `filing::Project`). */
export interface Project {
  name: string;
  folder: string;
  /** How many plans it holds. */
  plans: number;
}

/** One Space's part of Today (slate-core `board::SpaceToday`). */
export interface SpaceToday {
  space: string;
  /** Page cards in the Awaiting you column (slate-core `page_cards`), priorities first. */
  pages: Card[];
  /** Page cards in the Board's In progress and Blocked columns (the Board rule), priorities first. */
  pages_in_progress: Card[];
  pages_blocked: Card[];
  /** Open line Cards; In progress and Blocked leave out those on the Page of a Page card shown here. */
  awaiting: Card[];
  in_progress: Card[];
  blocked: Card[];
}

/** A Page and when it was last modified (seconds since the epoch). */
export interface RecentPage {
  path: string;
  modified: number;
}

/** A grill round's question (slate-core `grill::Question`). */
export interface Question {
  /** `Q1`, `Q2`, … */
  id: string;
  text: string;
  state: "open" | "accepted" | "answered";
  suggestion: string | null;
  answer: string;
  /** Other nested bullets (`options: …`, `why: …`) as written. */
  notes: string[];
  /** A `rephrase:` bullet asks Claude to reword it. */
  rephrase: boolean;
  line: number;
}

/** A grill round in a Page's text (app `GrillRoundView`). */
export interface GrillRound {
  /** `awaiting-you`, or `answered` once every question is ticked. */
  status: string;
  questions: Question[];
}

/** A change to a Card (slate-core `cards::CardEdit`): fields left out stay as they are. */
export interface CardEdit {
  status?: CardStatus;
  priority?: 1 | 2 | 3;
  done?: boolean;
}

/** A Page linking to another (slate-core `wiki::Backlink`). */
/** One Page full-text search found (slate-core `SearchHit`). */
export interface SearchHit {
  path: string;
  /** Its first `# ` heading, else its file name. */
  title: string;
  /** The 1-based line of `snippet`. */
  line: number;
  /** That line, trimmed (a long one cut around the match, with `…`). */
  snippet: string;
  /** The matched words in `snippet`: `[from, to)` in characters (code points, not UTF-16 units). */
  ranges: [number, number][];
  score: number;
}

export interface SearchResults {
  hits: SearchHit[];
  /** How many Pages matched in all. */
  total: number;
}

/** Semantic search's state (app `SemanticStatus`), for Settings → Search. */
export interface SemanticStatus {
  enabled: boolean;
  /** `all-MiniLM-L6-v2`. */
  model: string;
  /** What the download weighs. */
  bytes: number;
  downloaded: boolean;
  /** Bytes so far while it downloads, else null. */
  downloading: number | null;
  /** Where the model is kept (slate's cache). */
  folder: string;
}

export interface Backlink {
  /** The linking Page. */
  path: string;
  /** The 1-based line the link is on. */
  line: number;
  /** That line, trimmed. */
  text: string;
}

/** A template "New from template" offers (app `TemplateView`). */
export interface Template {
  name: string;
  source: "built-in" | "space";
  /** A Space template's Page. */
  path: string | null;
  text: string;
}

/** A batch of Pages changed outside slate in one Space. */
export interface PageChanges {
  space: string;
  changes: PageChange[];
}

/** A Page changed outside slate (slate-core `watcher::Change`). */
export interface PageChange {
  /** Space-relative path. */
  path: string;
  kind: "added" | "changed" | "removed";
  origin: "own" | "outside";
}

/** The Tauri event the app sends each debounced batch of outside changes on. */
export const PAGE_CHANGES_EVENT = "page-changes";

/** The event a window gets when a `slate://` link for its Space was followed: the Page's path (`OPEN_LINK` in `app.rs`). */
export const OPEN_LINK_EVENT = "open-link";

/** The Tauri event every window gets each batch of changes in any Space on (for Today). */
export const SPACE_CHANGES_EVENT = "space-changes";

/** The event every window gets when slate committed in a Space: the Space's name (`HISTORY_EVENT` in app.rs). */
export const HISTORY_EVENT = "history-changed";
/** Sent to every window while the semantic model downloads: `[bytes so far, of]` (`SEMANTIC_PROGRESS_EVENT` in app.rs). */
export const SEMANTIC_PROGRESS_EVENT = "semantic-progress";

/** The event agent runs are reported on (`AGENT_EVENT` in app.rs). */
export const AGENT_EVENT = "agent-event";

/** The event a window opens quick capture on, when the system-wide shortcut is pressed (`QUICK_CAPTURE` in app.rs). */
export const QUICK_CAPTURE_EVENT = "quick-capture";

export const api = {
  /** This window's Space. */
  space: () => invoke<SpaceView>("space"),
  spaces: () => invoke<SpaceInfo[]>("spaces"),
  /** Opens a Space in its own window (the one showing it, or a new one). */
  openSpace: (name: string) => invoke<void>("open_space", { name }),
  /** Shows a Space in this window; null if another window showed it and came forward. */
  switchSpace: (name: string) => invoke<SpaceView | null>("switch_space", { name }),
  /** Creates this window's Space folder and `git init`s it. */
  createSpace: () => invoke<SpaceView>("create_space"),
  addSpace: (name: string, path: string) => invoke<SpaceInfo[]>("add_space", { name, path }),
  setMcpAccess: (name: string, access: McpAccess) => invoke<SpaceInfo[]>("set_mcp_access", { name, access }),
  /** The system folder picker; null if cancelled. */
  pickFolder: () => invoke<string | null>("pick_folder"),
  /** Records the Page open in this window, for the next session. */
  setOpenPage: (path: string | null) => invoke<void>("set_open_page", { path }),
  /** Records this window's app mode, for the next session. */
  setMode: (mode: AppMode) => invoke<void>("set_mode", { mode }),
  // The Page commands name the Space they mean: the app refuses them if
  // the window shows another Space by the time they arrive.
  readPage: (space: string, path: string) => invoke<string>("read_page", { space, path }),
  /** Saves `text` unless the Page on disk no longer reads `base`, the text the edits were made from. */
  savePage: (space: string, path: string, base: string, text: string) =>
    invoke<Saved>("save_page", { space, path, base, text }),
  /** Ticks or unticks the task on 1-based `line`, which must still read `text`. */
  toggleTask: (space: string, path: string, line: number, text: string) =>
    invoke<ToggledTask>("toggle_task", { space, path, line, text }),
  /** Makes a new, empty Page; refused if one is there. */
  createPage: (space: string, path: string) => invoke<void>("create_page", { space, path }),
  /** Renames or moves a Page; refused onto a Page that is there. */
  movePage: (space: string, from: string, to: string) => invoke<void>("move_page", { space, from, to }),
  /** Deletes a Page, keeping a copy in the Space's cache folder (`trash/`); returns where. */
  deletePage: (space: string, path: string) => invoke<string>("delete_page", { space, path }),
  createFolder: (space: string, path: string) => invoke<void>("create_folder", { space, path }),
  /** Keeps `text`, a conflict's side about to be dropped, in the Space's cache folder; returns the file. */
  keepConflict: (space: string, path: string, text: string) =>
    invoke<string>("keep_conflict", { space, path, text }),
  /** The pipeline of the plan holding the Page at `path`. */
  planPipeline: (space: string, path: string) => invoke<Pipeline>("plan_pipeline", { space, path }),
  /** The tickets of the plan holding the Page at `path`, in stack (`blocked_by`) order. */
  planStack: (space: string, path: string) => invoke<StackTicket[]>("plan_stack", { space, path }),
  /** A ticket's repo status (git, and gh for its PR); null when its project has no repo. Kept a short while; `refresh` reads again. */
  repoStatus: (space: string, path: string, refresh = false) =>
    invoke<RepoStatus | null>("repo_status", { space, path, refresh }),
  /** This window's Space's git branch and uncommitted Pages; null when it isn't a git repo. */
  gitState: () => invoke<GitState | null>("git_state"),
  /** Whether the Space is a git repository, has a remote, and is auto-committed. */
  historyInfo: (space: string) => invoke<HistoryInfo>("history_info", { space }),
  /** `git init` in a Space that isn't a repository yet. */
  gitInit: (space: string) => invoke<void>("git_init", { space }),
  /** Pushes the Space's branch to its remote. */
  push: (space: string) => invoke<void>("push", { space }),
  /** The commits that changed a Page, newest first. */
  pageHistory: (space: string, path: string) => invoke<Commit[]>("page_history", { space, path }),
  /** The Space's latest commits, newest first. */
  spaceHistory: (space: string) => invoke<LogEntry[]>("space_history", { space }),
  /** What commit `hash` changed in a Page. */
  commitDiff: (space: string, path: string, hash: string) => invoke<CommitDiff>("commit_diff", { space, path, hash }),
  /** The Page's text at its last commit (null: not committed), for the gutter marks. */
  pageHead: (space: string, path: string) => invoke<string | null>("page_head", { space, path }),
  /** Who last changed each line outside slate (Claude's and outside commits). */
  pageBlame: (space: string, path: string) => invoke<LineBlame[]>("page_blame", { space, path }),
  /** Writes the Page back to its text at `hash`, as a new commit. */
  restorePage: (space: string, path: string, hash: string) => invoke<Commit>("restore_page", { space, path, hash }),
  /** REVIEW's list: Pages changed outside slate this week, newest first. */
  reviewList: (space: string) => invoke<ReviewEntry[]>("review_list", { space }),
  reviewDiff: (space: string, path: string) => invoke<ReviewDiff>("review_diff", { space, path }),
  /** `ga` on hunk `hunk` (0-based), or `gA` the whole file (null). */
  reviewAccept: (space: string, path: string, hunk: number | null) =>
    invoke<ReviewDiff>("review_accept", { space, path, hunk }),
  /** `gr` on hunk `hunk` (0-based), or the whole file (null): written back as your change. */
  /** `reviewed` is the Page's text the shown hunks were made from; a Page changed since is refused. */
  reviewRevert: (space: string, path: string, hunk: number | null, reviewed: string) =>
    invoke<ReviewDiff>("review_revert", { space, path, hunk, reviewed }),
  /** The open Cards and grill questions in `text`, the Page at `path`. */
  pageCounts: (path: string, text: string) => invoke<OpenCounts>("page_counts", { path, text }),
  /** The system clipboard's text. */
  clipboardText: () => invoke<string>("clipboard_text"),
  setClipboardText: (text: string) => invoke<void>("set_clipboard_text", { text }),
  /** "Copy link": gives the Page a uid if it has none (a core write); returns `slate://<space>/page/<uid>`. */
  copyLink: (space: string, path: string) => invoke<string>("copy_link", { space, path }),
  /** "Copy for Claude": the `/sw:<command> "<absolute path>"` for the Page's type. */
  forClaude: (space: string, path: string) => invoke<string>("for_claude", { space, path }),
  /** Saves an image (`data`, base64, of kind `ext`) beside the Page through the core; its link from the Page, `assets/<page-slug>-<n>.<ext>`. */
  saveImage: (space: string, path: string, ext: string, data: string) =>
    invoke<string>("save_image", { space, path, ext, data }),
  /** The Page's image `link` as a `data:` URL (only image files inside the Space). */
  pageImage: (space: string, path: string, link: string) => invoke<string>("page_image", { space, path, link }),
  /** Opens a `slate://` link: the window showing its Space, or a new one. */
  openLink: (link: string) => invoke<void>("open_link", { link }),
  /** Opens an http(s) or mailto link in the default browser or mail app. */
  openExternal: (url: string) => invoke<void>("open_external", { url }),
  /** The Board: the Space's Page cards and todos matching `filter`, in columns. */
  board: (space: string, filter: BoardFilter) => invoke<Board>("board", { space, filter }),
  /** The plans tree: every folder holding a plan.md. */
  plans: (space: string) => invoke<Plan[]>("plans", { space }),
  /** The Inbox's plans and notes, not filed to a project yet. */
  unfiled: (space: string) => invoke<Unfiled[]>("unfiled", { space }),
  /** The folders in `projects/`, with their plan counts. */
  projects: (space: string) => invoke<Project[]>("projects", { space }),
  /** Files the plan at `plan` to `project` (its folder moves into the project); its plan.md's new path. */
  filePlan: (space: string, plan: string, project: string) => invoke<string>("file_plan", { space, plan, project }),
  /** The `limit` most recently modified Pages. */
  recentPages: (space: string, limit: number) => invoke<RecentPage[]>("recent_pages", { space, limit }),
  /** Moves a Page card, sets its priority or ticks it, in its frontmatter; returns it as it is now. */
  setPage: (space: string, path: string, edit: PageEdit) => invoke<Card>("set_page", { space, path, edit }),
  /** The Board's `a` in the Agent view: a new Page card in the Inbox; returns its path. */
  /** Approves a spec: `state: ready` (slate-core `approve_spec`). */
  approveSpec: (space: string, path: string) => invoke<Card>("approve_spec", { space, path }),
  addPageCard: (space: string, title: string) => invoke<string>("add_page_card", { space, title }),
  /** Changes one Card (only its line); returns it as it is now. */
  setCard: (space: string, id: string, edit: CardEdit) => invoke<Card>("set_card", { space, id, edit }),
  /** A grill round's questions. */
  grillQuestions: (space: string, path: string) => invoke<Question[]>("grill_questions", { space, path }),
  /** Answers a question (no `answer`: accepts its suggestion); returns the questions as they are now. */
  answerGrill: (space: string, path: string, question: string, answer: string | null) =>
    invoke<Question[]>("answer_grill", { space, path, question, answer }),
  /** Unticks a ticked question (an answered round goes back to awaiting you). */
  reopenGrill: (space: string, path: string, question: string) =>
    invoke<Question[]>("reopen_grill", { space, path, question }),
  /** Asks Claude to reword an open question (a `rephrase: please` bullet). */
  rephraseGrill: (space: string, path: string, question: string) =>
    invoke<Question[]>("rephrase_grill", { space, path, question }),
  /** The grill round in a Page's text, or null when it isn't one. */
  grillRound: (text: string) => invoke<GrillRound | null>("grill_round", { text }),
  /** Adds a Card, awaiting you, to the Space's `<inbox>/cards.md`; returns that Page. */
  addCard: (space: string, title: string) => invoke<string>("add_card", { space, title }),
  /** Today's date from the app's clock (`SLATE_TODAY` fixes it), `YYYY-MM-DD`. */
  todayDate: () => invoke<string>("today_date"),
  /** INSIGHTS over every Space (`space` null) or one, for the last `days` days (7, 14, 30 or 90). */
  insights: (days: number, space: string | null) => invoke<Insights>("insights", { days, space }),
  /** `SPC t w`: writes this week's review page in the Space unless it is there; where it is. */
  weeklyReview: (space: string) => invoke<WeeklyReview>("weekly_review", { space }),
  /** Today across every Space. */
  today: () => invoke<SpaceToday[]>("today"),
  /** Every Space's todos: today's, upcoming and done today. */
  todos: () => invoke<TodoList[]>("todos"),
  /** Appends a plain task to the Space's `todo.md` (made if missing); returns `todo.md`. */
  addTodo: (space: string, title: string) => invoke<string>("add_todo", { space, title }),
  /** Sets a todo due tomorrow; returns it as it is now. */
  pushTodo: (space: string, id: string) => invoke<Card>("push_todo", { space, id }),
  /** Deletes a todo (only its line). */
  deleteTodo: (space: string, id: string) => invoke<void>("delete_todo", { space, id }),
  /** Makes an Inbox plan from a todo (Plan template) and ticks the todo, its text now a link; returns the plan's path. */
  makePlan: (space: string, id: string) => invoke<string>("make_plan", { space, id }),
  /** A ticket in the plan whose folder is `plan`, from the Ticket template; returns its path. */
  addTicket: (space: string, plan: string, title: string) => invoke<string>("add_ticket", { space, plan, title }),
  /** The plan's next grill round, from the Grill round template; returns its path. */
  addGrillRound: (space: string, plan: string) => invoke<string>("add_grill_round", { space, plan }),
  /** Sets the next state of the plan (`plan.md`) or ticket at `path`; returns the state. */
  cycleState: (space: string, path: string) => invoke<string>("cycle_state", { space, path }),
  /** The Space's templates: the built-ins (or their overrides), then its own. */
  templates: (space: string) => invoke<Template[]>("templates", { space }),
  /** A Page titled `title` from `template`, in the Inbox unless `path` (a `.md` path or a folder) is given; returns its path. */
  createFromTemplate: (space: string, template: string, title: string, path: string | null = null) =>
    invoke<string>("create_from_template", { space, template, title, path }),
  /** A new Space template, `templates/<name>.md` with `type: template`; returns its path. */
  createTemplate: (space: string, name: string) => invoke<string>("create_template", { space, name }),
  /** The Pages linking to the Page at `path` (wiki links and relative `.md` links). */
  backlinks: (space: string, path: string) => invoke<Backlink[]>("backlinks", { space, path }),
  /** Full-text search of the Space's Pages (words, "phrases", -word, title:, path:; the last word as a prefix). */
  search: (space: string, query: string, limit?: number) => invoke<SearchResults>("search", { space, query, limit }),
  /** Semantic search: the Pages closest in meaning to `query` (an error while it is off). */
  semanticSearch: (space: string, query: string, limit?: number) =>
    invoke<SearchResults>("semantic_search", { space, query, limit }),
  /** The Pages most like the Page at `path` (an error while semantic search is off). */
  similarPages: (space: string, path: string, limit?: number) => invoke<SearchResults>("similar_pages", { space, path, limit }),
  semanticStatus: () => invoke<SemanticStatus>("semantic_status"),
  /** Turns semantic search on: downloads the model first if needed (see `onSemanticProgress`). */
  enableSemantic: () => invoke<SemanticStatus>("enable_semantic"),
  /** Turns semantic search off (the model stays in the cache). */
  disableSemantic: () => invoke<SemanticStatus>("disable_semantic"),
  /** The Space's Harpoon pins, in order (kept beside the config, not in the Space). */
  pins: (space: string) => invoke<string[]>("pins", { space }),
  /** Pins a Page after the others (at most four); returns the pins. */
  pinPage: (space: string, path: string) => invoke<string[]>("pin_page", { space, path }),
  /** Replaces the pins (reordered, or some removed); returns them. */
  setPins: (space: string, pins: string[]) => invoke<string[]>("set_pins", { space, pins }),
  settings: () => invoke<SettingsView>("settings"),
  saveSettings: (settings: Settings) => invoke<SettingsView>("save_settings", { settings }),
  /** Calls `handler` with each batch of Pages changed outside slate in this window's Space (sent to this window only). */
  onPageChanges: (handler: (changes: PageChanges) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<PageChanges>(PAGE_CHANGES_EVENT, (e) => handler(e.payload)),
  /** Calls `handler` with each batch of changes in any Space (slate's own included). */
  onOpenLink: (handler: (path: string) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<string>(OPEN_LINK_EVENT, (e) => handler(e.payload)),

  onSpaceChanges: (handler: (changes: PageChanges) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<PageChanges>(SPACE_CHANGES_EVENT, (e) => handler(e.payload)),
  /** Calls `handler` with a Space's name each time slate commits there. */
  onHistory: (handler: (space: string) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<string>(HISTORY_EVENT, (e) => handler(e.payload)),
  /** The semantic model's download, as it comes: bytes so far, of how many. */
  onSemanticProgress: (handler: (got: number, of: number) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<[number, number]>(SEMANTIC_PROGRESS_EVENT, (e) => handler(e.payload[0], e.payload[1])),

  // The agent runner: an alternative to Copy for Claude, never a replacement.
  /** Settings → Agents: the agents, their CLIs and the exact commands. */
  agents: () => invoke<AgentsView>("agents"),
  /** "Test": runs the agent's `--version` and nothing else. */
  agentVersion: (agent: AgentKind) => invoke<string>("agent_version", { agent }),
  /** Connect: what is set up for `agent` (read-only). */
  agentConnect: (agent: AgentKind) => invoke<ConnectStatus>("agent_connect", { agent }),
  /** Runs the fix for one Connect check (after the user confirmed its command). */
  agentConnectFix: (agent: AgentKind, check: string) => invoke<ConnectStatus>("agent_connect_fix", { agent, check }),
  /** Runs the Page's next sw step with `agent` (else the default), headless or in a terminal (else the step's default). */
  agentRun: (space: string, path: string, agent?: AgentKind | null, mode?: RunMode | null) =>
    invoke<AgentRun>("agent_run", { space, path, agent: agent ?? null, mode: mode ?? null }),
  /** "Send answers": the grill skill again on the round's plan, in its session. */
  agentSendAnswers: (space: string, path: string) => invoke<AgentRun>("agent_send_answers", { space, path }),
  /** Stop: ends the plan's process; its session is kept for the next run. */
  agentStop: (space: string, path: string) => invoke<boolean>("agent_stop", { space, path }),
  /** New session: stops the plan's process and drops its `agent_session:`. */
  agentNewSession: (space: string, path: string) => invoke<void>("agent_new_session", { space, path }),
  /** Open in terminal: the plan's session, interactively. */
  agentOpenTerminal: (space: string, path: string, session?: string | null) =>
    invoke<AgentRun>("agent_open_terminal", { space, path, session: session ?? null }),
  /** The run buttons' label: the Page's next step with `agent` (else the default). Fails when it has none. */
  nextStep: (space: string, path: string, agent?: AgentKind | null) =>
    invoke<NextStep>("next_step", { space, path, agent: agent ?? null }),
  /** The Sessions view: the sessions of the plan holding `path`. */
  planSessions: (space: string, path: string) => invoke<PlanSessions>("plan_sessions", { space, path }),
  /** Make current: the plan's `agent_session:` becomes `session` (`<agent>:<id>`). */
  sessionMakeCurrent: (space: string, path: string, session: string) =>
    invoke<void>("session_make_current", { space, path, session }),
  /** Forget: the session's runs leave the plan's log. */
  sessionForget: (space: string, path: string, session: string) => invoke<void>("session_forget", { space, path, session }),
  /** View conversation: the agent's own transcript, read-only. */
  sessionTranscript: (space: string, path: string, session: string) =>
    invoke<TranscriptTurn[]>("session_transcript", { space, path, session }),
  /** The PLAN sidebar's Agents tab: the sessions at work in `space`. */
  liveSessions: (space: string) => invoke<LiveSession[]>("live_sessions", { space }),
  /** This slate's runs, oldest first. */
  agentHistory: () => invoke<AgentRun[]>("agent_history"),
  /** The agent sessions writing Pages lately. */
  presence: () => invoke<Presence[]>("presence"),
  onAgentEvent: (handler: (event: AgentEvent) => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen<AgentEvent>(AGENT_EVENT, (e) => handler(e.payload)),

  /** Where quick capture would save `capture` (the default Space). */
  captureTarget: (capture: Capture) => invoke<CaptureTarget>("capture_target", { capture }),
  /** Saves `capture` into the default Space; where it went. */
  capture: (capture: Capture) => invoke<CaptureTarget>("capture", { capture }),
  /** Calls `handler` when the system-wide quick-capture shortcut brings this window forward. */
  onQuickCapture: (handler: () => void): Promise<UnlistenFn> =>
    getCurrentWebviewWindow().listen(QUICK_CAPTURE_EVENT, () => handler()),
};

/** The notification settings, defaults filled. */
export const defaultNotifications = (): NotificationSettings => ({
  enabled: true,
  muted_spaces: [],
  quiet_hours: false,
  quiet_from: "22:00",
  quiet_to: "08:00",
  priority_one_only: false,
  agent_runs: true,
});

/** The CSS generic family for the system monospace font (matches slate-core). */
export const SYSTEM_MONOSPACE = "ui-monospace";
