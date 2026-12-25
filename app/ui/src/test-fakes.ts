// A fake slate backend for component tests: Tauri `invoke` answered by
// mockIPC from in-memory Pages (kept per Space), Spaces and settings,
// recording every call. Like the app, commands on Pages name the Space they
// mean and are refused if the window shows another one by then.
import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { attributesOf, titleOf } from "./lib/chips";
import { resolveRelative } from "./lib/links";
import {
  AGENT_EVENT,
  HISTORY_EVENT,
  SEMANTIC_PROGRESS_EVENT,
  PAGE_CHANGES_EVENT,
  SPACE_CHANGES_EVENT,
  QUICK_CAPTURE_EVENT,
  defaultNotifications,
  type Capture,
  type Insights,
  type AgentEvent,
  type AgentKind,
  type AgentRun,
  type AgentsSettings,
  type AppMode,
  type Board,
  type ConnectStatus,
  type AgentSessionInfo,
  type LiveSession,
  type NextStep,
  type TranscriptTurn,
  type RunMode,
  type Presence,
  type BoardFilter,
  type Card,
  type CardEdit,
  type PageAction,
  type PageColumn,
  type PageEdit,
  type Plan,
  type Pipeline,
  type RepoStatus,
  type StackTicket,
  type Stage,
  type StageId,
  type Question,
  type GitState,
  type McpAccess,
  type PageChange,
  type Settings,
  type SettingsView,
  type SpaceInfo,
  type SpaceView,
  type ChangedBy,
  type Commit,
  type LineBlame,
  type ReviewDiff,
  type ReviewEntry,
  type ReviewState,
} from "./lib/api";
import { type Hunk, countLines, diffLines, linesOf } from "./lib/diff";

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
  editor: { vim: true, line_width: "full", line_numbers: "relative" },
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
      "mode-insights": "4",
      "mode-today": "5",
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
      "agent-panel": "ap",
      "diff-inline": "gd",
      "weekly-review": "tw",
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

export const defaultAgents = (): AgentsSettings => ({
  default: "claude",
  idle_minutes: 30,
  terminal: null,
  sw_skills: "",
  claude: { headless: "claude -p <prompt>", interactive: "claude <prompt>" },
  opencode: { headless: "opencode run <prompt>", interactive: "opencode --prompt <prompt>" },
});

/** Stand-in for slate-core's leader action labels (`LeaderAction::label`), in its order. */
const FAKE_LEADER_LABELS: Record<string, string> = {
  "toggle-tree": "Sidebar",
  "quick-switcher": "Quick switcher",
  search: "Search all Pages",
  "recent-pages": "Open or recent Pages",
  "resume-search": "Resume last search",
  history: "History",
  "close-page": "Close Page",
  board: "Board",
  today: "Today",
  "toggle-preview": "Toggle preview",
  "copy-for-claude": "Copy for Claude",
  "copy-link": "Copy link",
  "copy-file-ref": "Copy file:line reference",
  "copy-code": "Copy selection as code block",
  "mode-write": "WRITE",
  "mode-plan": "PLAN",
  "mode-review": "REVIEW",
  "mode-insights": "INSIGHTS",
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
  "agent-panel": "Agent panel",
  "diff-inline": "Diff inline / side by side",
  "weekly-review": "Weekly review",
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

export interface FakeOptions {
  settings?: Settings;
  fonts?: string[];
  /** The configured Spaces; the first is this window's. Default: `notes`. */
  spaces?: SpaceInfo[];
  /** The Page this window reopens from the last session. */
  page?: string;
  /** This window's app mode from the last session (default WRITE). */
  mode?: AppMode;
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
  /** The agent CLIs found (default: claude only). */
  agentPaths?: Partial<Record<AgentKind, string>>;
  /** Agent sessions writing Pages lately (`presence`). */
  presence?: Presence[];
  /** Each plan's sessions (`plan_sessions`), by its `plan.md`. */
  sessions?: Record<string, Omit<AgentSessionInfo, "current">[]>;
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
    edits: {
      claude: 0,
      you: 0,
      groups: ["all Pages", "plans", "tickets", "notes"].map((label) => ({ label, claude: 0, you: 0 })),
      items: [],
    },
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
}

/** A conflict's losing side, kept in the Space's cache folder (`keep_conflict`). */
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
function front(text: string, key: string): string | null {
  const m = /^---\n([\s\S]*?)\n---/.exec(text);
  const line = m?.[1].split("\n").find((l) => l.startsWith(`${key}:`));
  return line ? line.slice(key.length + 1).trim() : null;
}

/** The grill questions of a round's text: its top-level task lines and their nested bullets. */
export function fakeQuestions(text: string): Question[] {
  const lines = text.split("\n");
  const out: Question[] = [];
  lines.forEach((line, i) => {
    const m = /^[-*+] \[( |x|X)\] (.*)$/.exec(line);
    if (!m) return;
    const q: Question = {
      id: /^\*\*Q(\d+)/.exec(m[2]) ? `Q${/^\*\*Q(\d+)/.exec(m[2])![1]}` : `Q${out.length + 1}`,
      text: m[2],
      state: "open",
      suggestion: null,
      answer: "",
      notes: [],
      rephrase: false,
      line: i + 1,
    };
    for (let j = i + 1; j < lines.length && /^\s+\S/.test(lines[j]); j++) {
      const c = lines[j].trim().replace(/^[-*+] /, "");
      if (c.startsWith("suggestion:")) q.suggestion = c.slice(11).trim() || null;
      else if (c.startsWith("answer:")) q.answer = c.slice(7).trim();
      else if (c.startsWith("rephrase:")) q.rephrase = true;
      else q.notes.push(c);
    }
    if (m[1] !== " ") q.state = q.answer ? "answered" : "accepted";
    out.push(q);
  });
  return out;
}

/** The day after the fake's today. */
export const FAKE_TOMORROW = "2026-12-25";

/** Rough stand-in for the core's Card parsing (tested in Rust): every Card of a Page. */
export function fakeCards(space: string, path: string, text: string): Card[] {
  const type = front(text, "type");
  const project = /^[Pp]rojects\/([^/]+)\//.exec(path)?.[1] ?? front(text, "project");
  const kind = type === "grill-round" ? "grill" : type;
  const lines = text.split("\n");
  const cards: Card[] = [];
  if (type === "grill-round") {
    const questions = fakeQuestions(text);
    const open = questions.filter((q) => q.state === "open").length;
    const status = front(text, "status") ?? (questions.length && !open ? "answered" : "awaiting-you");
    const number = /(?:^|\/)round-(\d+)\.md$/.exec(path)?.[1];
    const heading = number
      ? `round ${Number(number)}`
      : (lines.find((l) => l.startsWith("# "))?.slice(2).trim() ?? path.replace(/\.md$/, ""));
    const statusLine = lines.findIndex((l) => l.startsWith("status:"));
    cards.push({
      id: `${path}:${statusLine + 1}:round`,
      space,
      path,
      line: statusLine + 1,
      title: `${heading}: ${open} of ${questions.length} open`,
      done: status === "answered",
      status,
      project,
      kind,
      agent: "claude",
      priority: null,
      done_date: front(text, "done"),
      due: null,
      group: null,
      personal: false,
      round: { open, total: questions.length },
    });
  }
  const todoList = path === "todo.md";
  let group: string | null = null;
  lines.forEach((line, i) => {
    if (todoList && /^#{1,6} /.test(line)) group = line.replace(/^#+ /, "").trim();
    if (type === "grill-round" && /^[-*+] /.test(line)) return;
    const task = /^\s*[-*+] \[( |x|X)\]/.exec(line);
    if (!task) return;
    const attrs = Object.fromEntries(attributesOf(line).map((a) => [a.key, a.value]));
    if (todoList) attrs.status ??= "todo";
    if (!attrs.status) return;
    const text = line.replace(/^\s*[-*+] \[.\] ?/, "");
    cards.push({
      id: `${path}:${i + 1}:${line}`,
      space,
      path,
      line: i + 1,
      title: titleOf(text),
      done: task[1] !== " ",
      status: attrs.status,
      project: attrs.project ?? project,
      kind: attrs.kind ?? kind,
      agent: attrs.agent ?? "claude",
      priority: /^[123]$/.test(attrs.priority ?? "") ? (Number(attrs.priority) as 1 | 2 | 3) : null,
      done_date: attrs.done ?? null,
      due: attrs.due ?? null,
      group: todoList ? group : null,
      personal: todoList || attrs.status === "todo",
      round: null,
    });
  });
  return cards;
}

const byPriority = (a: Card, b: Card) => (a.priority ?? 9) - (b.priority ?? 9);

const STATE_COLUMNS: Record<string, PageColumn> = {
  draft: "awaiting-you",
  review: "awaiting-you",
  grilled: "todo",
  ready: "todo",
  todo: "todo",
  doing: "in-progress",
  "in-progress": "in-progress",
  active: "in-progress",
  blocked: "blocked",
  paused: "blocked",
  done: "done",
  moved: "done",
};
const COLUMN_NAMES = ["awaiting-you", "todo", "in-progress", "blocked", "done"];

/** Rough stand-in for the core's Page cards (tested in Rust): the Page card a Page is, if any. */
export function fakePageCard(space: string, path: string, text: string): Card | null {
  if (path === "todo.md") return null;
  const type = front(text, "type");
  const status = front(text, "status");
  const state = front(text, "state");
  const planMd = path === "plan.md" || path.endsWith("/plan.md");
  if (!["plan", "spec", "ticket", "grill-round"].includes(type ?? "") && !(planMd && !type) && !status) return null;
  const questions = type === "grill-round" ? fakeQuestions(text) : null;
  const roundStatus = questions ? (status ?? (questions.length && questions.every((q) => q.state !== "open") ? "answered" : "awaiting-you")) : status;
  const read = (v: string | null) =>
    v === "answered" ? "done" : v && COLUMN_NAMES.includes(v) ? (v as PageColumn) : v ? STATE_COLUMNS[v] : undefined;
  const column: PageColumn = read(roundStatus) ?? (state ? STATE_COLUMNS[state] : undefined) ?? "todo";
  const lines = text.split("\n");
  const tasks = lines.filter((l) => /^\s*[-*+] \[( |x|X)\]/.test(l));
  const progress = questions
    ? { open: questions.filter((q) => q.state === "open").length, total: questions.length }
    : { open: tasks.filter((l) => /\[ \]/.test(l)).length, total: tasks.length };
  const priority = front(text, "priority");
  const kind = type === "grill-round" ? "grill" : (type ?? (planMd ? "plan" : null));
  const title = lines.find((l) => l.startsWith("# "))?.slice(2).trim() ?? path.slice(path.lastIndexOf("/") + 1, -3);
  const stem = path.slice(path.lastIndexOf("/") + 1, -3);
  const ticketId = kind === "ticket" ? (front(text, "id") ?? /^(TICK-\d+)/.exec(stem)?.[1] ?? null) : null;
  const action: PageAction | null =
    column !== "awaiting-you"
      ? null
      : kind === "grill"
        ? { kind: "answer", label: `Answer ${progress.open} question${progress.open === 1 ? "" : "s"}` }
        : kind === "spec"
          ? { kind: "approve", label: "Approve spec" }
          : kind === "ticket"
            ? { kind: "review", label: `Review ${ticketId ?? title}` }
            : kind === "plan"
              ? { kind: "open", label: "Review plan" }
              : { kind: "open", label: "Open page" };
  return {
    id: path,
    space,
    path,
    line: 1,
    title,
    done: column === "done",
    status: column,
    project: /^[Pp]rojects\/([^/]+)\//.exec(path)?.[1] ?? front(text, "project"),
    kind,
    agent: front(text, "agent") ?? "claude",
    priority: /^[123]$/.test(priority ?? "") ? (Number(priority) as 1 | 2 | 3) : null,
    done_date: front(text, "done"),
    due: null,
    group: null,
    personal: false,
    round: questions ? progress : null,
    page: {
      column,
      type,
      status,
      state,
      progress,
      action,
      plan: front(text, "plan"),
      tickets: null,
      rolled_up: false,
      jira: kind === "plan" ? fakeJira(text) : null,
      run: action || column === "done" || kind === "grill" ? null : (fakeNextStep("", path, text)?.step ?? null),
    },
  };
}

/** Rough stand-in for slate-core's `next_step` (Copy for Claude's mapping, tested in Rust), or null when the Page has none. */
export function fakeNextStep(root: string, path: string, text: string, agent: AgentKind = "claude"): NextStep | null {
  const type = front(text, "type");
  const state = front(text, "state") ?? front(text, "status");
  const plan = type === "plan" ? ({ draft: "grill", grilled: "spec", ready: "build" } as Record<string, string>)[state ?? ""] : undefined;
  const byType: Record<string, string> = { "grill-round": "grill", spec: "tickets", ticket: "build", handoff: "pickup" };
  const command = plan ?? (type === "plan" ? undefined : byType[type ?? ""]) ?? (/^[Ii]nbox\//.test(path) ? "triage" : null);
  if (!command) return null;
  const step = ({ grill: "Grill", spec: "Write spec", build: "Build", tickets: "Make tickets", pickup: "Pick up", triage: "Triage" } as Record<string, string>)[command];
  const stem = path.slice(path.lastIndexOf("/") + 1, -3);
  const ticket = type === "ticket" ? (front(text, "id") ?? /^(TICK-\d+)/.exec(stem)?.[1] ?? null) : null;
  return {
    command,
    step,
    label: ticket ? `${step} ${ticket}` : `${step} with ${agent === "claude" ? "Claude" : "OpenCode"}`,
    copy: `/sw:${command} "${root}/${path}"`,
    mode: agent === "opencode" || command === "build" || command === "pickup" ? "terminal" : "headless",
  };
}

/** Rough stand-in for the core's Jira badge (tested in Rust): `ticket:`, `ticket_type:` and the first link in `## Ticket`. */
export function fakeJira(text: string) {
  const key = front(text, "ticket");
  if (!key) return null;
  const section = /\n## Ticket\n([\s\S]*?)(\n## |$)/.exec(text)?.[1] ?? "";
  return { key, type: front(text, "ticket_type"), url: /(https?:\/\/[^\s)>\]]+)/.exec(section)?.[1] ?? null };
}

/** The `plan.md` of the deepest plan folder holding `path`, among `here`'s Pages. */
function fakePlanOf(here: Record<string, string>, path: string): string | null {
  let folder = path.slice(0, Math.max(0, path.lastIndexOf("/")));
  for (;;) {
    const plan = folder ? `${folder}/plan.md` : "plan.md";
    if (plan in here) return plan;
    if (!folder) return null;
    folder = folder.slice(0, Math.max(0, folder.lastIndexOf("/")));
  }
}

/** A plan's Pages as the core sorts them (rough stand-in; the rules are tested in Rust). */
function fakePlanParts(here: Record<string, string>, path: string) {
  const plan = fakePlanOf(here, path);
  if (!plan) throw `\`${path}\` isn't in a plan (a folder holding a plan.md)`;
  const folder = plan.slice(0, -"plan.md".length);
  const stem = (p: string) => p.slice(p.lastIndexOf("/") + 1, -3);
  const heading = (p: string) => here[p].split("\n").find((l) => l.startsWith("# "))?.slice(2).trim() ?? stem(p);
  const parts = Object.keys(here)
    .filter((p) => p.startsWith(folder) && p !== plan && fakePlanOf(here, p) === plan)
    .sort()
    .flatMap((p) => {
      const type = front(here[p], "type");
      const inside = p.slice(folder.length);
      const part =
        type === "grill-round"
          ? "round"
          : type === "ticket" || (!type && inside.startsWith("tickets/"))
            ? "ticket"
            : type === "spec" || (!type && inside.startsWith("spec/"))
              ? "spec"
              : type === "review" || (!type && inside.startsWith("reviews/"))
                ? "review"
                : null;
      if (!part) return [];
      const id = front(here[p], "id") ?? /^(TICK-\d+)/.exec(stem(p))?.[1] ?? stem(p);
      return [{ path: p, part, title: heading(p), stem: stem(p), id, state: front(here[p], "state") ?? front(here[p], "status") }];
    });
  return { plan, parts, title: heading(plan) };
}

/** Rough stand-in for the core's pipeline (tested in Rust). */
export function fakePipeline(here: Record<string, string>, path: string): Pipeline {
  const { plan, parts, title } = fakePlanParts(here, path);
  const items: Record<StageId, Stage["items"]> = { idea: [], grill: [], spec: [], tickets: [], build: [], check: [], done: [] };
  const planState = front(here[plan], "state") ?? front(here[plan], "status");
  items.idea.push({ path: plan, title, label: title, state: planState, open: null });
  for (const p of parts) {
    const open = (t: string) => t.split("\n").filter((l) => /^\s*[-*+] \[ \]/.test(l)).length;
    if (p.part === "round") {
      const qs = fakeQuestions(here[p.path]);
      const o = qs.filter((q) => q.state === "open").length;
      items.grill.push({ path: p.path, title: p.title, label: p.stem, state: front(here[p.path], "status") ?? (o ? "awaiting-you" : "answered"), open: o });
    } else if (p.part === "spec") items.spec.push({ path: p.path, title: p.title, label: p.stem, state: p.state, open: null });
    else if (p.part === "review") items.check.push({ path: p.path, title: p.title, label: p.stem, state: p.state, open: open(here[p.path]) });
    else {
      const stage: StageId = p.state === "done" ? "done" : ["doing", "in-progress", "review"].includes(p.state ?? "") ? "build" : "tickets";
      items[stage].push({ path: p.path, title: p.title, label: p.id, state: p.state, open: null });
    }
  }
  const ids: StageId[] = ["idea", "grill", "spec", "tickets", "build", "check", "done"];
  const later = (i: number) => ids.slice(i + 1).some((id) => items[id].length);
  const stages: Stage[] = ids.map((id, i) => {
    const has = items[id].length > 0;
    const state: Stage["state"] =
      id === "idea"
        ? later(i) ? "done" : "active"
        : !has
          ? later(i) ? "skipped" : "waiting"
          : id === "grill" || id === "check"
            ? items[id].some((x) => (x.open ?? 0) > 0) ? "active" : "done"
            : "active";
    return { id, label: id.charAt(0).toUpperCase() + id.slice(1), state, items: items[id] };
  });
  return { plan, title, state: planState, jira: fakeJira(here[plan]), stages };
}

/** Rough stand-in for the core's stack (tested in Rust): each ticket after its `blocked_by`. */
export function fakeStack(here: Record<string, string>, path: string): StackTicket[] {
  const tickets = fakePlanParts(here, path).parts.filter((p) => p.part === "ticket");
  const list = (p: string) =>
    (front(here[p], "blocked_by") ?? "").replace(/[[\]]/g, "").split(",").map((x) => x.trim()).filter(Boolean);
  const byId = new Map(tickets.map((t) => [t.id, t]));
  const depth = new Map<string, number>();
  const out: StackTicket[] = [];
  const visit = (t: (typeof tickets)[number], seen: Set<string>) => {
    if (depth.has(t.id) || seen.has(t.id)) return;
    seen.add(t.id);
    let d = 0;
    for (const b of list(t.path)) {
      const bt = byId.get(b);
      if (!bt) continue;
      visit(bt, seen);
      d = Math.max(d, (depth.get(b) ?? -1) + 1);
    }
    depth.set(t.id, d);
    const blockers = list(t.path);
    out.push({
      path: t.path,
      id: t.id,
      title: t.title,
      state: t.state,
      branch: front(here[t.path], "branch"),
      blocked_by: blockers.filter((b) => byId.has(b)),
      missing: blockers.filter((b) => !byId.has(b)),
      depth: d,
    });
  };
  for (const t of tickets) visit(t, new Set());
  return out;
}

/** The fake's Board rule: 7 days after `done:` (its today is 2026-12-24). */
const DONE_SINCE = "2026-12-17";

/**
 * Rough stand-in for the core's Board rule (tested in Rust): every Page card
 * of a Space, linked to its plan (`plan:` naming a plan folder, else the
 * plan folder it is in), grill rounds titled after it, plans counting their
 * tickets, and rolled-up ones marked.
 */
export function fakeLinkedCards(space: string, here: Record<string, string>): Card[] {
  const cards = Object.keys(here)
    .sort()
    .flatMap((path) => fakePageCard(space, path, here[path]) ?? []);
  const plans = cards.filter((c) => c.path === "plan.md" || c.path.endsWith("/plan.md"));
  const folder = (p: Card) => p.path.slice(0, -"plan.md".length);
  const seen: Record<string, number> = {};
  for (const c of cards) {
    const key = c.page!.plan;
    c.page!.plan = null;
    if (!["ticket", "grill", "spec"].includes(c.kind ?? "") || plans.includes(c)) continue;
    const plan =
      plans.find((p) => key && folder(p).replace(/\/$/, "").split("/").pop() === key) ??
      plans.filter((p) => c.path.startsWith(folder(p))).sort((a, b) => b.path.length - a.path.length)[0];
    if (!plan) continue;
    c.page!.plan = plan.path;
    if (c.kind === "grill") {
      seen[plan.path] = (seen[plan.path] ?? 0) + 1;
      const n = front(here[c.path], "round") ?? /(\d+)\.md$/.exec(c.path)?.[1];
      c.title = `Grill: ${plan.title} #${n ? Number(n) : seen[plan.path]}`;
      c.page!.rolled_up = c.done && plan.done;
    }
    if (c.kind === "ticket") {
      c.page!.rolled_up = c.page!.column === "todo" || c.page!.column === "done";
      const r = (plan.page!.tickets ??= { open: 0, total: 0, tickets: [] });
      r.total++;
      if (!c.done) r.open++;
      const stem = c.path.slice(c.path.lastIndexOf("/") + 1, -3);
      r.tickets.push({
        path: c.path,
        id: front(here[c.path], "id") ?? /^(TICK-\d+)/.exec(stem)?.[1] ?? c.title,
        title: c.title,
        state: c.page!.state ?? c.page!.status,
        column: c.page!.column,
      });
    }
  }
  return cards;
}

/** Sets frontmatter `key: value` in a Page's text, or adds it last (as the core does). */
function setFront(text: string, key: string, value: string): string {
  const m = /^---\n([\s\S]*?\n)?---\n/.exec(text);
  if (!m) return `---\n${key}: ${value}\n---\n${text}`;
  const body = m[1] ?? "";
  const re = new RegExp(`^${key}:.*$`, "m");
  const next = re.test(body) ? body.replace(re, `${key}: ${value}`) : `${body}${key}: ${value}\n`;
  return `---\n${next}---\n${text.slice(m[0].length)}`;
}

function removeFront(text: string, key: string): string {
  const m = /^---\n([\s\S]*?\n)?---\n/.exec(text);
  if (!m) return text;
  const body = (m[1] ?? "").replace(new RegExp(`^${key}:.*\n`, "m"), "");
  return `---\n${body}---\n${text.slice(m[0].length)}`;
}

const STATE_WORDS: Record<string, Partial<Record<PageColumn, string>>> = {
  plan: { "awaiting-you": "draft", todo: "ready", "in-progress": "active", blocked: "paused", done: "done" },
  spec: { "awaiting-you": "draft", todo: "ready", "in-progress": "in-progress", done: "done" },
  ticket: { "awaiting-you": "review", todo: "todo", "in-progress": "doing", blocked: "blocked", done: "done" },
};

/** Sets `[key: value]` on a line, in place or at the end (as the core does). */
function setAttr(line: string, key: string, value: string): string {
  const re = new RegExp(`\\[${key}: [^\\]]*\\]`);
  return re.test(line) ? line.replace(re, `[${key}: ${value}]`) : `${line} [${key}: ${value}]`;
}

export function fakeBackend(pages: Record<string, string>, options: FakeOptions = {}) {
  const calls: Call[] = [];
  let settings = options.settings ?? defaultSettings();
  const fonts = options.fonts ?? ["Menlo", "Monaspace Neon NF"];
  let spaces = options.spaces ?? [spaceInfo("notes", { default: true })];
  /** This window's Space. */
  let current = spaces[0].name;
  /** Every Space's Pages, by Space name. */
  const store: Record<string, Record<string, string>> = { ...options.spacePages, [current]: pages };
  const pagesOf = (space: string) => (store[space] ??= {});
  const kept: Kept[] = [];
  /** Folders made with `create_folder` (the others come from the Pages' paths). */
  const madeFolders: Record<string, Set<string>> = {};
  const foldersOf = (space: string) => {
    const all = new Set(madeFolders[space] ?? []);
    for (const path of Object.keys(pagesOf(space))) {
      const parts = path.split("/");
      for (let i = 1; i < parts.length; i++) all.add(parts.slice(0, i).join("/"));
    }
    return [...all].sort();
  };
  let reopen = options.page ?? null;
  let mode: AppMode = options.mode ?? "write";
  let git = options.git ?? null;
  const system = { clipboard: options.clipboard ?? "" };
  const images: Record<string, string> = { ...options.images };
  /** Page UIDs handed out by `copy_link` so far (`fake0001`, …). */
  let uids = 0;
  const pins: Record<string, string[]> = structuredClone(options.pins ?? {});
  const agentPaths: Partial<Record<AgentKind, string>> = options.agentPaths ?? { claude: "/opt/homebrew/bin/claude" };
  const agentRuns: AgentRun[] = [];
  let presence: Presence[] = options.presence ?? [];
  const sessions: Record<string, Omit<AgentSessionInfo, "current">[]> = structuredClone(options.sessions ?? {});
  const transcripts = options.transcripts ?? {};
  const live: LiveSession[] = options.live ?? [];
  const history: FakeHistory = structuredClone(options.history ?? {});
  const repo: Record<string, RepoStatus | null> = structuredClone(options.repo ?? {});
  const semantic = { enabled: options.semantic ?? false, downloaded: options.semantic ?? false };
  const semanticStatus = () => ({
    enabled: semantic.enabled,
    model: "all-MiniLM-L6-v2",
    bytes: FAKE_MODEL_BYTES,
    downloaded: semantic.downloaded,
    downloading: null,
    folder: "/Users/me/Library/Caches/slate/.models",
  });
  /**
   * A rough stand-in for slate-core's semantic ranking (tested in Rust with
   * a fake embedder): a Page scores by the words its best paragraph shares
   * with `words` (stop words aside); the hit shows that paragraph's first line.
   */
  const STOP = new Set(["a", "an", "the", "of", "and", "or", "to", "in", "on", "for", "is", "it", "by"]);
  const wordsOf = (text: string) => new Set([...text.toLowerCase().matchAll(/[\p{L}\p{N}]+/gu)].map((m) => m[0]).filter((w) => !STOP.has(w) && !/^\d+$/.test(w)));
  function closest(space: string, words: Set<string>, skip: string | null, limit: number, least = 1) {
    const hits = Object.entries(pagesOf(space))
      .filter(([path]) => path !== skip)
      .flatMap(([path, text]) => {
        const lines = text.split("\n");
        const body = /^---\n[\s\S]*?\n---\n/.exec(text)?.[0].split("\n").length ?? 1;
        let best = { score: 0, line: 0 };
        lines.forEach((line, i) => {
          if (i < body - 1 || /^\s*#/.test(line) || !line.trim()) return;
          const shared = [...wordsOf(line)].filter((w) => words.has(w)).length;
          if (shared > best.score) best = { score: shared, line: i };
        });
        if (best.score < least) return [];
        const heading = lines.find((l) => l.startsWith("# "));
        const title = heading ? heading.slice(2).trim() : (path.split("/").pop() ?? path).replace(/\.md$/, "");
        return [{ path, title, line: best.line + 1, snippet: lines[best.line].trim(), ranges: [], score: best.score / Math.max(1, words.size) }];
      })
      .sort((a, b) => b.score - a.score || a.path.localeCompare(b.path));
    return { hits: hits.slice(0, limit), total: hits.length };
  }
  /** REVIEW's state per Page once you acted on it: what you reviewed, and how. */
  const reviewed: Record<string, { base: string; state: ReviewState; added: number; removed: number }> = {};
  for (const [path, r] of Object.entries(history.review ?? {})) {
    if (r.reviewed) reviewed[path] = { base: pages[path] ?? "", ...r.reviewed };
  }
  const reviewDiff = (path: string): ReviewDiff => {
    const change = history.review?.[path];
    const text = pagesOf(current)[path] ?? "";
    const done = reviewed[path];
    const base = done?.base ?? change?.base ?? history.heads?.[path] ?? "";
    const hunks = diffLines(base, text);
    const { added, removed } = countLines(hunks);
    const state: ReviewState = hunks.length ? "pending" : (done?.state ?? "accepted");
    return {
      entry: {
        path,
        by: change?.by ?? "you",
        who: change?.who ?? "you",
        time: change?.time ?? 0,
        added: state === "pending" ? added : (done?.added ?? 0),
        removed: state === "pending" ? removed : (done?.removed ?? 0),
        state,
      },
      base_label: done ? "last reviewed" : "HEAD a5bed79",
      base,
      current: text,
      hunks: state === "pending" ? hunks : [],
    };
  };
  /** Marks a REVIEW action, keeping the counts the change had. */
  const reviewing = (path: string, d: ReviewDiff, patch: Partial<{ base: string; state: ReviewState }>) => {
    const before = reviewed[path];
    reviewed[path] = {
      base: patch.base ?? before?.base ?? d.base,
      state: before?.state === "accepted" || patch.state === "accepted" ? "accepted" : (patch.state ?? before?.state ?? "accepted"),
      added: before?.added ?? d.entry.added,
      removed: before?.removed ?? d.entry.removed,
    };
  };
  /** Connect's state per agent: which checks pass. */
  const connected: Record<AgentKind, Record<string, boolean>> = {
    claude: { cli: !!agentPaths.claude, mcp: false, skills: true },
    opencode: { cli: !!agentPaths.opencode, mcp: false, skills: false },
  };
  const connectStatus = (agent: AgentKind): ConnectStatus => ({
    agent,
    checks: (["cli", "mcp", "skills"] as const).map((id) => ({
      id,
      label: { cli: "CLI found", mcp: "slate MCP connected", skills: "sw skills available" }[id],
      ok: connected[agent][id],
      detail: connected[agent][id] ? `${id} ok` : `${id} missing`,
      fix: connected[agent][id]
        ? null
        : {
            command:
              id === "mcp" && agent === "claude"
                ? "/opt/homebrew/bin/claude mcp add --scope user slate -- /Users/me/.local/bin/slate mcp"
                : id === "skills" && agent === "claude"
                  ? "/plugin marketplace add ~/git/personal/agentic-workflow\n/plugin install sw@agentic-workflow"
                  : `fix ${id}`,
            runnable: id === "mcp",
            diff: id === "mcp" && agent === "opencode" ? '+     "slate": { "type": "local" }' : null,
            note: "",
          },
    })),
  });
  /** The plan.md above a Page, as `Space::plan_of`. */
  const planOf = (space: string, path: string): string | null => {
    const parts = path.split("/");
    for (let i = parts.length - 1; i >= 0; i--) {
      const plan = [...parts.slice(0, i), "plan.md"].join("/");
      if (plan in pagesOf(space)) return plan;
    }
    return null;
  };
  const startRun = (space: string, path: string, agent: AgentKind, mode: RunMode, prompt: string): AgentRun => {
    const run: AgentRun = {
      id: agentRuns.length + 1,
      space,
      page: path,
      plan: planOf(space, path),
      agent,
      mode,
      command: `${agent} ${mode === "headless" ? "-p" : ""} ${prompt}`.replace(/  +/g, " "),
      prompt,
      session: "u1",
      started: 1000,
      ended: mode === "terminal" ? 1000 : null,
      exit_code: mode === "terminal" ? 0 : null,
      pages: [],
      running: mode === "headless",
    };
    agentRuns.push(run);
    return run;
  };
  const view = (): SettingsView => ({
    settings,
    fonts,
    font: settings.appearance.font_family ?? "Monaspace Neon NF",
    default_font: "Monaspace Neon NF",
    default_keys: defaultSettings().keys,
    ...fakeCatalog(),
  });
  const spaceView = (): SpaceView => {
    const info = spaces.find((s) => s.name === current)!;
    return {
      name: current,
      path: info.path,
      exists: info.exists,
      pages: info.exists ? Object.keys(pagesOf(current)).sort() : [],
      folders: info.exists ? foldersOf(current) : [],
      page: reopen,
      mode,
    };
  };

  /** The window's Space, which a command for `space` must be on (as `Windows::space_checked`). */
  const shown = (space: unknown): string => {
    if (space !== current) throw `this window shows Space \`${current}\` now, not \`${space}\``;
    return current;
  };

  /** Commands held until released (see `hold`). */
  const held = new Map<string, Promise<void>>();
  /** Commands refused with an error (see `fail`). */
  const failing = new Map<string, string>();

  mockIPC(async (cmd, payload) => {
    const args = (payload ?? {}) as Record<string, unknown>;
    calls.push({ cmd, args });
    await held.get(cmd);
    if (failing.has(cmd)) throw failing.get(cmd);
    switch (cmd) {
      case "space":
        return spaceView();
      case "spaces":
        return spaces;
      case "open_space":
        return null;
      case "switch_space":
        current = args.name as string;
        reopen = null;
        return spaceView();
      case "create_space":
        spaces = spaces.map((s) => (s.name === current ? { ...s, exists: true } : s));
        return spaceView();
      case "add_space": {
        // The core's checks are tested in Rust; these stand in for them.
        const name = args.name as string;
        if (!/^[a-z0-9][a-z0-9-]*$/.test(name) || name === "page" || name === "open")
          throw `\`${name}\` isn't a valid Space name`;
        if (spaces.some((s) => s.name === name)) throw `\`${name}\` is listed twice`;
        spaces = [...spaces, spaceInfo(name, { path: args.path as string })];
        return spaces;
      }
      case "set_mcp_access":
        spaces = spaces.map((s) => (s.name === args.name ? { ...s, mcp: args.access as McpAccess } : s));
        return spaces;
      case "pick_folder":
        return options.picked ?? null;
      case "set_open_page":
        return null;
      case "set_mode":
        mode = args.mode as AppMode;
        return null;
      case "read_page":
        return pagesOf(shown(args.space))[args.path as string];
      case "save_page": {
        // Refused, as the core does, when the disk no longer has the text the edits were based on.
        const here = pagesOf(shown(args.space));
        const path = args.path as string;
        const disk = here[path];
        if (disk !== undefined && disk !== args.base) return { kind: "changed", disk };
        here[path] = args.text as string;
        return { kind: "saved" };
      }
      case "toggle_task": {
        // Flips the box like the core does (its Done dates are tested in Rust).
        const here = pagesOf(shown(args.space));
        const path = args.path as string;
        const lines = here[path].split("\n");
        const i = (args.line as number) - 1;
        if (lines[i] !== args.text) throw `line ${args.line} of \`${path}\` has changed since it was read`;
        const done = /^\s*[*+-] \[ \]/.test(lines[i]);
        lines[i] = lines[i].replace(/\[[ xX]\]/, done ? "[x]" : "[ ]");
        here[path] = lines.join("\n");
        return { done, text: here[path] };
      }
      // Stand-ins for the core's Page files (its path checks are tested in Rust).
      case "create_page": {
        const here = pagesOf(shown(args.space));
        const path = args.path as string;
        if (path in here) throw `there is already a Page \`${path}\` in Space \`${current}\``;
        here[path] = "";
        return null;
      }
      case "move_page": {
        const here = pagesOf(shown(args.space));
        const [from, to] = [args.from as string, args.to as string];
        if (!(from in here)) throw `no Page \`${from}\` in Space \`${current}\``;
        if (to in here) throw `there is already a Page \`${to}\` in Space \`${current}\``;
        here[to] = here[from];
        delete here[from];
        // The pin follows the Page (slate-core's move_page).
        const moved = pins[shown(args.space)];
        if (moved) pins[shown(args.space)] = moved.map((p) => (p === from ? to : p));
        return null;
      }
      case "delete_page": {
        const here = pagesOf(shown(args.space));
        const path = args.path as string;
        if (!(path in here)) throw `no Page \`${path}\` in Space \`${current}\``;
        delete here[path];
        const unpinned = pins[shown(args.space)];
        if (unpinned) pins[shown(args.space)] = unpinned.filter((p) => p !== path);
        return `/cache/${current}/trash/${path.replace(/\.md$/, "")}.2026-12-24T09-30-00.md`;
      }
      case "create_folder": {
        const space = shown(args.space);
        const path = args.path as string;
        if (foldersOf(space).includes(path)) throw `there is already a folder \`${path}\` in Space \`${space}\``;
        (madeFolders[space] ??= new Set()).add(path);
        return null;
      }
      case "keep_conflict": {
        const space = shown(args.space);
        const path = args.path as string;
        const file = `/cache/${space}/conflicts/${path.replace(/\.md$/, "")}.2026-12-24T09-30-00.md`;
        kept.push({ space, path, text: args.text as string, file });
        return file;
      }
      case "git_state":
        return git;
      case "history_info":
        shown(args.space);
        return { repo: !!git, remote: !!history.remote, auto_commit: !(settings.history?.off ?? []).includes(current) };
      case "git_init":
        shown(args.space);
        git = { branch: "main", uncommitted: 0, pages: [] };
        return null;
      case "push":
        shown(args.space);
        return null;
      case "page_history":
        shown(args.space);
        return history.commits?.[args.path as string] ?? [];
      case "space_history": {
        shown(args.space);
        const all = Object.entries(history.commits ?? {}).flatMap(([path, list]) => list.map((c) => ({ ...c, path })));
        return all
          .filter((c, i) => all.findIndex((o) => o.hash === c.hash) === i)
          .sort((a, b) => b.time - a.time)
          .map(({ path: _path, ...c }) => ({ ...c, pages: all.filter((o) => o.hash === c.hash).map((o) => o.path).sort() }));
      }
      case "commit_diff": {
        shown(args.space);
        const path = args.path as string;
        const list = history.commits?.[path] ?? [];
        const at = list.findIndex((c) => c.hash === args.hash);
        if (at < 0) throw `no commit \`${args.hash}\` changes this Page`;
        const after = history.texts?.[`${list[at].hash}:${path}`] ?? "";
        const before = list[at + 1] ? (history.texts?.[`${list[at + 1].hash}:${path}`] ?? "") : "";
        return { commit: list[at], before, after, hunks: diffLines(before, after) };
      }
      case "page_head":
        shown(args.space);
        return history.heads?.[args.path as string] ?? null;
      case "page_blame":
        shown(args.space);
        return history.blame?.[args.path as string] ?? [];
      case "restore_page": {
        const space = shown(args.space);
        const path = args.path as string;
        const commit = (history.commits?.[path] ?? []).find((c) => c.hash === args.hash);
        if (!commit) throw `no commit \`${args.hash}\` changes this Page`;
        pagesOf(space)[path] = history.texts?.[`${commit.hash}:${path}`] ?? "";
        const made: Commit = { ...commit, hash: "restored0000", short: "restore", by: "you", subject: `slate: restore ${path} to ${commit.short}`, time: commit.time + 1 };
        (history.commits ??= {})[path] = [made, ...(history.commits[path] ?? [])];
        return made;
      }
      case "review_list": {
        shown(args.space);
        return Object.keys(history.review ?? {})
          .filter((p) => p in pagesOf(current))
          .map((p) => reviewDiff(p).entry)
          .filter((e) => e.state !== "pending" || e.added + e.removed > 0)
          .sort((a, b) => b.time - a.time || a.path.localeCompare(b.path)) satisfies ReviewEntry[];
      }
      case "review_diff":
        shown(args.space);
        return reviewDiff(args.path as string);
      case "review_accept": {
        shown(args.space);
        const path = args.path as string;
        const d = reviewDiff(path);
        const hunk = args.hunk as number | null;
        if (hunk !== null && !d.hunks[hunk]) throw `there is no hunk ${hunk + 1} to review: the Page changed, look again`;
        reviewing(path, d, { base: hunk === null ? d.current : applyHunk(d.base, d.hunks[hunk]), state: "accepted" });
        return reviewDiff(path);
      }
      case "review_revert": {
        const space = shown(args.space);
        const path = args.path as string;
        const d = reviewDiff(path);
        const hunk = args.hunk as number | null;
        if (args.reviewed !== d.current) throw `\`${path}\` in Space \`${space}\` changed on disk since it was read; nothing was written`;
        if (hunk !== null && !d.hunks[hunk]) throw `there is no hunk ${hunk + 1} to review: the Page changed, look again`;
        pagesOf(space)[path] = hunk === null ? d.base : revertHunk(d.current, d.hunks[hunk]);
        reviewing(path, d, { state: "reverted" });
        return reviewDiff(path);
      }
      case "page_counts": {
        // Rough stand-ins for the core's Card and grill parsing (tested in Rust).
        const lines = (args.text as string).split("\n");
        const round = lines.includes("type: grill-round");
        return {
          cards: lines.filter((l) => /^\s*[-*+] \[ \] .*\[status: /.test(l)).length,
          questions: round ? lines.filter((l) => /^[-*+] \[ \] /.test(l)).length : 0,
        };
      }
      // Rough stand-ins for Copy link, Copy for Claude and links (the core's rules are tested in Rust).
      case "copy_link": {
        const space = shown(args.space);
        const here = pagesOf(space);
        const path = args.path as string;
        if (!(path in here)) throw `no Page \`${path}\` in Space \`${space}\``;
        let uid = front(here[path], "uid");
        if (!uid) {
          uid = `fake${String(++uids).padStart(4, "0")}`;
          here[path] = here[path].startsWith("---\n")
            ? here[path].replace(/\n---\n/, `\nuid: ${uid}\n---\n`)
            : `---\nuid: ${uid}\n---\n${here[path]}`;
        }
        return `slate://${space}/page/${uid}`;
      }
      case "for_claude": {
        const space = shown(args.space);
        const path = args.path as string;
        const text = pagesOf(space)[path] ?? "";
        const type = front(text, "type");
        const state = front(text, "state") ?? front(text, "status");
        const plan = type === "plan" ? ({ draft: "grill", grilled: "spec" } as Record<string, string>)[state ?? ""] : undefined;
        const byType: Record<string, string> = { "grill-round": "grill", spec: "tickets", ticket: "build", handoff: "pickup" };
        const command = plan ?? byType[type ?? ""] ?? (/^[Ii]nbox\//.test(path) ? "triage" : null);
        if (!command)
          throw `Copy for Claude has no \`/sw:\` command for \`${path}\` (${type ? `\`type: ${type}\`` : "no `type:`"}); it knows draft and grilled plans, grill rounds, specs, tickets, handoffs and Inbox Pages`;
        const root = spaces.find((s) => s.name === space)!.path;
        return `/sw:${command} "${root}/${path}"`;
      }
      case "open_link":
      case "open_external":
        return null;
      case "clipboard_text":
        return system.clipboard;
      case "set_clipboard_text":
        system.clipboard = args.text as string;
        return null;
      case "board": {
        // Rough stand-in for the core's Board (tested in Rust): Page cards
        // in the Agent view, todos (line Cards) in Personal, both in All.
        const space = shown(args.space);
        const filter = args.filter as BoardFilter;
        const here = pagesOf(space);
        const view = filter.view ?? "agent";
        const facet = (c: Card) =>
          (!filter.project || c.project === filter.project) &&
          (!filter.agent || c.agent === filter.agent) &&
          (!filter.kind || c.kind === filter.kind);
        const lines = view === "agent" ? [] : Object.keys(here).flatMap((path) => fakeCards(space, path, here[path]));
        const pageCards = view === "personal" ? [] : fakeLinkedCards(space, here).filter((c) => !c.page!.rolled_up);
        const todos = lines.filter((c) => c.personal && facet(c));
        const pagesIn = pageCards.filter(facet);
        const inWindow = (c: Card) =>
          filter.done === "all"
            ? true
            : filter.done === "this-week"
              ? !!c.done_date && c.done_date >= (c.page ? DONE_SINCE : "2026-12-21")
              : !!c.done_date && c.done_date >= "2026-12-14" && c.done_date < "2026-12-21";
        const newest = (a: Card, b: Card) => (b.done_date ?? "").localeCompare(a.done_date ?? "");
        const column = (col: string) => pagesIn.filter((c) => c.page!.column === col).sort(byPriority);
        const uniq = (v: (string | null)[]) => [...new Set(v.filter((x): x is string => !!x))].sort();
        const everything = [...pageCards, ...lines];
        // The Pages most recently written first.
        const recent = Object.keys(here)
          .reverse()
          .flatMap((path) => [
            ...pagesIn.filter((c) => c.path === path && !c.done),
            ...todos.filter((c) => c.path === path && !c.done),
          ]);
        const board: Board = {
          todo: [...column("todo"), ...todos.filter((c) => !c.done && c.status !== "in-progress").sort(byPriority)],
          awaiting: column("awaiting-you"),
          in_progress: [...column("in-progress"), ...todos.filter((c) => !c.done && c.status === "in-progress").sort(byPriority)],
          blocked: column("blocked"),
          done: [
            ...pagesIn.filter((c) => c.done && inWindow(c)).sort(newest),
            ...todos.filter((c) => c.done && inWindow(c)).sort(newest),
          ],
          recent,
          // The Pages most recently written last: a minute apart, the last a minute ago.
          modified: Object.fromEntries(
            Object.keys(here).map((path, i, all) => [path, Math.floor(Date.now() / 1000) - (all.length - i) * 60]),
          ),
          facets: {
            projects: uniq(everything.map((c) => c.project)),
            agents: uniq(everything.map((c) => c.agent)),
            kinds: uniq(everything.map((c) => c.kind)),
          },
        };
        return board;
      }
      case "insights": {
        const days = args.days as number;
        const space = (args.space as string | null) ?? null;
        if (![7, 14, 30, 90].includes(days)) throw `the range is 7, 14, 30 or 90 days, not ${days}`;
        if (options.insights) return options.insights(days, space);
        return emptyInsights(days, space ? [space] : spaces.filter((s) => s.exists).map((s) => s.name));
      }
      case "weekly_review": {
        // The core names the ISO week and writes the page (tested in Rust); the fake's today is in 2026-W52.
        const here = pagesOf(shown(args.space));
        const path = "reviews/weekly/2026-W52.md";
        if (path in here) return { path, created: false };
        here[path] = "---\ntype: review\nreview: weekly\nweek: 2026-W52\n---\n# Weekly review: 2026-W52\n";
        return { path, created: true };
      }
      case "plan_pipeline":
        return fakePipeline(pagesOf(shown(args.space)), args.path as string);
      case "plan_stack":
        return fakeStack(pagesOf(shown(args.space)), args.path as string);
      case "repo_status":
        shown(args.space);
        return repo[args.path as string] ?? null;
      case "plans": {
        const here = pagesOf(shown(args.space));
        const heading = (text: string) => text.split("\n").find((l) => l.startsWith("# "))?.slice(2).trim();
        const plans: Plan[] = Object.keys(here)
          .filter((p) => p.endsWith("/plan.md"))
          .sort()
          .reverse()
          .map((path) => {
            const folder = path.slice(0, -"/plan.md".length);
            const inside = Object.keys(here)
              .filter((p) => p.startsWith(`${folder}/`) && p !== path)
              .sort();
            const name = (p: string) => p.slice(p.lastIndexOf("/") + 1, -3);
            return {
              folder,
              path,
              title: heading(here[path]) ?? folder.slice(folder.lastIndexOf("/") + 1),
              state: front(here[path], "state") ?? front(here[path], "status"),
              specs: inside
                .filter((p) => front(here[p], "type") === "spec")
                .map((p) => ({ path: p, title: heading(here[p]) ?? name(p) })),
              rounds: inside
                .filter((p) => front(here[p], "type") === "grill-round")
                .map((p) => {
                  const qs = fakeQuestions(here[p]);
                  const open = qs.filter((q) => q.state === "open").length;
                  return {
                    path: p,
                    title: heading(here[p]) ?? name(p),
                    status: front(here[p], "status") ?? (open ? "awaiting-you" : "answered"),
                    open,
                    total: qs.length,
                  };
                }),
              tickets: inside
                .filter((p) => front(here[p], "type") === "ticket")
                .map((p) => ({
                  path: p,
                  id: front(here[p], "id") ?? name(p),
                  title: heading(here[p]) ?? name(p),
                  state: front(here[p], "state"),
                })),
            };
          });
        return plans;
      }
      case "unfiled": {
        // Rough stand-in for the core's Space::unfiled (tested in Rust).
        const here = pagesOf(shown(args.space));
        const inbox = Object.keys(here)
          .filter((p) => /^[iI]nbox\//.test(p) && !/^[iI]nbox\/cards\.md$/.test(p))
          .sort();
        const planFolders = inbox.filter((p) => p.endsWith("/plan.md")).map((p) => p.slice(0, -"/plan.md".length));
        return inbox
          .filter((p) => p.endsWith("/plan.md") || !planFolders.some((f) => p.startsWith(`${f}/`)))
          .map((path) => {
            const plan = path.endsWith("/plan.md") || front(here[path], "type") === "plan";
            const name = path.endsWith("/plan.md") ? path.slice(0, -"/plan.md".length) : path.slice(0, -3);
            return {
              path,
              title: here[path].split("\n").find((l) => l.startsWith("# "))?.slice(2).trim() ?? name.slice(name.lastIndexOf("/") + 1),
              kind: plan ? "plan" : "note",
              state: front(here[path], "state") ?? front(here[path], "status"),
            };
          });
      }
      case "projects": {
        const space = shown(args.space);
        const here = pagesOf(space);
        const names = new Set(
          [...Object.keys(here), ...foldersOf(space).map((f) => `${f}/`)]
            .map((p) => /^[pP]rojects\/([^/]+)\//.exec(p)?.[1])
            .filter((n): n is string => !!n),
        );
        return [...names].sort().map((name) => ({
          name,
          folder: `projects/${name}`,
          plans: Object.keys(here).filter((p) => p.startsWith(`projects/${name}/`) && p.endsWith("/plan.md")).length,
        }));
      }
      case "file_plan": {
        // Rough stand-in for the core's file_plan (tested in Rust): the plan's
        // folder (or Page) moves to projects/<p>/plans/<name>/ with project: set.
        const here = pagesOf(shown(args.space));
        const [plan, project] = [args.plan as string, args.project as string];
        if (!(plan in here)) throw `no Page \`${plan}\` in Space \`${current}\``;
        if (!project || project.includes("/")) throw `\`${project}\` isn't a project name`;
        const folder = plan.endsWith("/plan.md") ? plan.slice(0, -"/plan.md".length) : null;
        let name = (folder ?? plan.slice(0, -3)).replace(/^.*\//, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
        if (!/^\d{4}-\d{2}-\d{2}-/.test(name)) name = `2026-12-24-${name}`;
        const target = `projects/${project}/plans/${name}`;
        if (Object.keys(here).some((p) => p.startsWith(`${target}/`))) throw `\`${target}\` is already there`;
        const moves: [string, string][] = folder
          ? Object.keys(here).filter((p) => p.startsWith(`${folder}/`)).map((p) => [p, `${target}${p.slice(folder.length)}`])
          : [[plan, `${target}/plan.md`]];
        for (const [from, to] of moves) {
          here[to] = here[from];
          delete here[from];
        }
        const text = here[`${target}/plan.md`];
        here[`${target}/plan.md`] = text.startsWith("---\n")
          ? text.replace(/\n---\n/, `\nproject: ${project}\n---\n`)
          : `---\nproject: ${project}\n---\n${text}`;
        return `${target}/plan.md`;
      }
      case "add_ticket": {
        // Rough stand-in for the core's add_ticket (tested in Rust).
        const here = pagesOf(shown(args.space));
        const plan = args.plan as string;
        const taken = Object.keys(here).filter((p) => p.startsWith(`${plan}/tickets/`)).length;
        const id = `TICK-${String(taken + 1).padStart(3, "0")}`;
        const slug = (args.title as string).toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
        const path = `${plan}/tickets/${id}-${slug}.md`;
        here[path] = `---\ntype: ticket\nid: ${id}\nstate: todo\n---\n# ${id}: ${args.title}\n`;
        return path;
      }
      case "add_grill_round": {
        const here = pagesOf(shown(args.space));
        const plan = args.plan as string;
        const numbers = Object.keys(here)
          .filter((p) => p.startsWith(`${plan}/grill/round-`))
          .map((p) => Number(/round-(\d+)\.md$/.exec(p)?.[1] ?? 0));
        const next = Math.max(0, ...numbers) + 1;
        const path = `${plan}/grill/round-${String(next).padStart(2, "0")}.md`;
        here[path] = `---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill — round ${next}\n\n* [ ] **Q1 — ?**\n  * answer:\n`;
        return path;
      }
      case "cycle_state": {
        const here = pagesOf(shown(args.space));
        const path = args.path as string;
        const text = here[path] ?? "";
        const type = front(text, "type");
        const states =
          type === "plan" ? ["draft", "active", "paused", "done"] : type === "ticket" ? ["todo", "in-progress", "review", "done"] : null;
        if (!states) throw `\`${path}\` isn't a plan or a ticket, so it has no state to cycle`;
        const was = front(text, "state") ?? "";
        const next = states[(states.indexOf(was) + 1) % states.length];
        delete here[path];
        here[path] = text.replace(/^state:.*$/m, `state: ${next}`);
        return next;
      }
      case "recent_pages": {
        // The Pages most recently written first.
        const here = pagesOf(shown(args.space));
        const ages = options.ages;
        if (ages)
          return Object.entries(ages)
            .filter(([path]) => path in here)
            .sort((a, b) => a[1] - b[1])
            .slice(0, args.limit as number)
            .map(([path, age]) => ({ path, modified: Math.floor(Date.now() / 1000) - age }));
        return Object.keys(here)
          .reverse()
          .slice(0, args.limit as number)
          .map((path, i) => ({ path, modified: 1_800_000_000 - i * 60 }));
      }
      case "set_page": {
        // Rough stand-in for the core's set_page (tested in Rust).
        const space = shown(args.space);
        const here = pagesOf(space);
        const path = args.path as string;
        const edit = args.edit as PageEdit;
        let text = here[path];
        if (text === undefined) throw `There's no Page \`${path}\` in Space \`${space}\``;
        const card = fakePageCard(space, path, text);
        const target = edit.column ?? (edit.done === true ? "done" : edit.done === false && card?.done ? "todo" : undefined);
        if (front(text, "type") === "grill-round" && (target || edit.done !== undefined))
          throw `\`${path}\` is a grill round: it moves to Done by itself once every question is answered (answer them in the grill form, or with answer_grill), and isn't moved by hand`;
        if (target) {
          const word = STATE_WORDS[front(text, "type") ?? (path.endsWith("plan.md") ? "plan" : "")]?.[target];
          if (front(text, "status") === null && front(text, "state") !== null && word) text = setFront(text, "state", word);
          else text = setFront(text, "status", target);
          if (target === "done") {
            if (!front(text, "done")) text = setFront(text, "done", FAKE_TODAY);
          } else text = removeFront(text, "done");
        }
        if (edit.priority) text = setFront(text, "priority", String(edit.priority));
        delete here[path];
        here[path] = text;
        return fakePageCard(space, path, text);
      }
      case "approve_spec": {
        // Rough stand-in for the core's approve_spec (tested in Rust).
        const space = shown(args.space);
        const here = pagesOf(space);
        const path = args.path as string;
        let text = here[path];
        if (text === undefined) throw `There's no Page \`${path}\` in Space \`${space}\``;
        if (front(text, "type") !== "spec") throw `\`${path}\` isn't a spec (\`type: spec\`): only a spec is approved`;
        text = removeFront(setFront(text, "state", "ready"), "status");
        delete here[path];
        here[path] = text;
        return fakePageCard(space, path, text);
      }
      case "add_page_card": {
        const here = pagesOf(shown(args.space));
        const title = (args.title as string).trim();
        if (!title) throw "a Page card's title is one line of text, not ``";
        const path = `inbox/${title}.md`;
        if (path in here) throw `\`${path}\` already exists in Space \`notes\``;
        here[path] = `---\nstatus: awaiting-you\ncreated: ${FAKE_TODAY}\n---\n# ${title}\n`;
        return path;
      }
      case "set_card": {
        const space = shown(args.space);
        const here = pagesOf(space);
        const id = args.id as string;
        const edit = args.edit as CardEdit;
        const [path, lineNo] = id.split(":");
        const card = fakeCards(space, path, here[path] ?? "").find((c) => c.id === id);
        if (!card) throw `line ${lineNo} of \`${path}\` has changed since it was read; read the Cards again`;
        if (card.round) throw `\`${path}\` is a grill round: its Card changes as its questions are answered; use answer_grill`;
        const lines = here[path].split("\n");
        let line = lines[card.line - 1];
        if (edit.status) line = setAttr(line, "status", edit.status);
        if (edit.priority) line = setAttr(line, "priority", String(edit.priority));
        if (edit.done === true && !card.done) line = setAttr(line.replace(/\[ \]/, "[x]"), "done", FAKE_TODAY);
        if (edit.done === false && card.done) line = line.replace(/\[[xX]\]/, "[ ]").replace(/ ?\[done: [^\]]*\]/, "");
        lines[card.line - 1] = line;
        here[path] = lines.join("\n");
        return fakeCards(space, path, here[path]).find((c) => c.line === card.line);
      }
      case "grill_questions": {
        const here = pagesOf(shown(args.space));
        const text = here[args.path as string];
        if (front(text ?? "", "type") !== "grill-round") throw `\`${args.path}\` isn't a grill round`;
        return fakeQuestions(text);
      }
      case "answer_grill": {
        const here = pagesOf(shown(args.space));
        const path = args.path as string;
        const q = fakeQuestions(here[path]).find((q) => q.id === args.question);
        if (!q) throw `no question \`${args.question}\` in \`${path}\``;
        if (q.state !== "open") throw `\`${q.id}\` in \`${path}\` is already answered`;
        const answer = (args.answer as string | null)?.trim() || null;
        if (!answer && !q.suggestion) throw `\`${q.id}\` in \`${path}\` has no suggestion to accept; give an answer`;
        const lines = here[path].split("\n");
        lines[q.line - 1] = lines[q.line - 1].replace("[ ]", "[x]");
        if (answer) {
          let j = q.line;
          while (j < lines.length && /^\s+\S/.test(lines[j]) && !/^\s+[-*+] answer:/.test(lines[j])) j++;
          if (/^\s+[-*+] answer:/.test(lines[j] ?? "")) lines[j] = lines[j].replace(/answer:.*$/, `answer: ${answer}`);
          else lines.splice(j, 0, `  * answer: ${answer}`);
        }
        here[path] = lines.join("\n");
        if (fakeQuestions(here[path]).every((q) => q.state !== "open"))
          here[path] = here[path].replace(/^status: .*$/m, `status: answered\ndone: ${FAKE_TODAY}`);
        return fakeQuestions(here[path]);
      }
      case "grill_round": {
        const text = args.text as string;
        if (front(text, "type") !== "grill-round") return null;
        const questions = fakeQuestions(text);
        const status =
          front(text, "status") ?? (questions.length && questions.every((q) => q.state !== "open") ? "answered" : "awaiting-you");
        return { status, questions };
      }
      case "reopen_grill": {
        const here = pagesOf(shown(args.space));
        const path = args.path as string;
        const q = fakeQuestions(here[path] ?? "").find((q) => q.id === args.question);
        if (!q) throw `no question \`${args.question}\` in \`${path}\``;
        if (q.state === "open") throw `\`${q.id}\` in \`${path}\` is already open`;
        const lines = here[path].split("\n");
        lines[q.line - 1] = lines[q.line - 1].replace(/\[[xX]\]/, "[ ]");
        // The answer is cleared (the bullet stays), so Accept records the suggestion.
        for (let j = q.line; j < lines.length && /^\s+\S/.test(lines[j]); j++)
          lines[j] = lines[j].replace(/^(\s+[-*+] answer:).*$/, "$1");
        here[path] = lines.join("\n");
        if (front(here[path], "status") === "answered")
          here[path] = here[path].replace(/^status: .*$/m, "status: awaiting-you").replace(/^done: .*\n/m, "");
        return fakeQuestions(here[path]);
      }
      case "rephrase_grill": {
        const here = pagesOf(shown(args.space));
        const path = args.path as string;
        const q = fakeQuestions(here[path] ?? "").find((q) => q.id === args.question);
        if (!q) throw `no question \`${args.question}\` in \`${path}\``;
        if (q.state !== "open") throw `\`${q.id}\` in \`${path}\` is already answered; reopen it to ask for a rephrase`;
        if (!q.rephrase) {
          const lines = here[path].split("\n");
          let j = q.line;
          while (j < lines.length && /^\s+\S/.test(lines[j])) j++;
          lines.splice(j, 0, "  * rephrase: please");
          here[path] = lines.join("\n");
        }
        return fakeQuestions(here[path]);
      }
      case "add_card": {
        const here = pagesOf(shown(args.space));
        const title = (args.title as string).trim();
        if (!title) throw "a Card's title is one line of text, not ``";
        const path = "inbox/cards.md";
        const line = `* [ ] ${title} [status: awaiting-you]\n`;
        const before = here[path] ?? "";
        delete here[path];
        here[path] = before + line;
        return path;
      }
      case "today_date":
        return FAKE_TODAY;
      case "today":
        return spaces
          .filter((s) => s.exists)
          .map((s) => {
            const cards = Object.entries(pagesOf(s.name))
              .flatMap(([path, text]) => fakeCards(s.name, path, text))
              .filter((c) => !c.done && !c.personal);
            const open = (status: string) => cards.filter((c) => c.status === status).sort(byPriority);
            const board = fakeLinkedCards(s.name, pagesOf(s.name));
            const column = (id: string) => board.filter((p) => p.page?.column === id).sort(byPriority);
            const pages = column("awaiting-you");
            // A grill round is a line Card and a Page card: shown once.
            const once = (cs: Card[]) => cs.filter((c) => c.kind !== "grill" || !pages.some((p) => p.path === c.path));
            // In progress and Blocked are the Board's: a line Card on a Page card shown here counts as that card.
            const pagesInProgress = column("in-progress");
            const pagesBlocked = column("blocked");
            const shown = [...pages, ...pagesInProgress, ...pagesBlocked];
            const offBoard = (cs: Card[]) => cs.filter((c) => !shown.some((p) => p.path === c.path));
            return {
              space: s.name,
              pages,
              pages_in_progress: pagesInProgress,
              pages_blocked: pagesBlocked,
              awaiting: once(open("awaiting-you")),
              in_progress: offBoard(open("in-progress")),
              blocked: offBoard(open("blocked")),
            };
          });
      case "todos":
        // Rough stand-in for the core's todo lists (tested in Rust).
        return spaces
          .filter((s) => s.exists)
          .map((s) => {
            const here = pagesOf(s.name);
            const paths = Object.keys(here).sort((a, b) => Number(a !== "todo.md") - Number(b !== "todo.md") || a.localeCompare(b));
            const cards = paths.flatMap((path) => fakeCards(s.name, path, here[path])).filter((c) => c.personal);
            return {
              space: s.name,
              path: "todo.md",
              today: cards.filter((c) => !c.done && (!c.due || c.due <= FAKE_TODAY)),
              upcoming: cards
                .filter((c) => !c.done && !!c.due && c.due > FAKE_TODAY)
                .sort((a, b) => a.due!.localeCompare(b.due!)),
              done_today: cards.filter((c) => c.done && c.done_date === FAKE_TODAY),
            };
          });
      case "add_todo": {
        const here = pagesOf(shown(args.space));
        const title = (args.title as string).trim();
        if (!title) throw "a Card's title is one line of text, not ``";
        const before = here["todo.md"] ?? "";
        delete here["todo.md"];
        here["todo.md"] = `${before}* [ ] ${title}\n`;
        return "todo.md";
      }
      case "push_todo": {
        const space = shown(args.space);
        const here = pagesOf(space);
        const id = args.id as string;
        const path = id.split(":")[0];
        const card = fakeCards(space, path, here[path] ?? "").find((c) => c.id === id);
        if (!card) throw `line ${id.split(":")[1]} of \`${path}\` has changed since it was read; read the Cards again`;
        const lines = here[path].split("\n");
        lines[card.line - 1] = setAttr(lines[card.line - 1], "due", FAKE_TOMORROW);
        here[path] = lines.join("\n");
        return fakeCards(space, path, here[path]).find((c) => c.line === card.line);
      }
      case "delete_todo": {
        const space = shown(args.space);
        const here = pagesOf(space);
        const id = args.id as string;
        const path = id.split(":")[0];
        const card = fakeCards(space, path, here[path] ?? "").find((c) => c.id === id);
        if (!card) throw `line ${id.split(":")[1]} of \`${path}\` has changed since it was read; read the Cards again`;
        if (!card.personal) throw `Card \`${id}\` isn't a todo (on \`todo.md\`, or \`status: todo\`)`;
        const lines = here[path].split("\n");
        lines.splice(card.line - 1, 1);
        here[path] = lines.join("\n");
        return null;
      }
      case "make_plan": {
        const space = shown(args.space);
        const here = pagesOf(space);
        const id = args.id as string;
        const path = id.split(":")[0];
        const card = fakeCards(space, path, here[path] ?? "").find((c) => c.id === id);
        if (!card) throw `line ${id.split(":")[1]} of \`${path}\` has changed since it was read; read the Cards again`;
        const plan = `inbox/${card.title}.md`;
        if (plan in here) throw `\`${plan}\` already exists in Space \`${space}\`; give another title or \`path\``;
        here[plan] = `---\ntype: plan\nstate: draft\n---\n# ${card.title}\n\n* [ ] Grill ${card.title} [status: awaiting-you]\n`;
        const lines = here[path].split("\n");
        const attrs = attributesOf(lines[card.line - 1]).filter((a) => a.key !== "done");
        lines[card.line - 1] =
          `${/^\s*[-*+] /.exec(lines[card.line - 1])![0]}[x] [[${plan.slice(0, -3)}]]` +
          attrs.map((a) => ` [${a.key}: ${a.value}]`).join("") +
          ` [done: ${FAKE_TODAY}]`;
        here[path] = lines.join("\n");
        return plan;
      }
      case "settings":
        return view();
      case "save_settings": {
        const problem = fakeKeysProblem((args.settings as Settings).keys);
        if (problem) throw problem;
        // Like the app: `[semantic]` is switched only by enable/disable_semantic.
        settings = { ...(args.settings as Settings), semantic: settings.semantic };
        return view();
      }
      // Stand-ins for the core's templates (tested in Rust).
      case "templates": {
        const here = pagesOf(shown(args.space));
        const own = Object.keys(here)
          .filter((p) => /^templates\/[^/]+\.md$/.test(p) && front(here[p], "type") === "template")
          .sort();
        const name = (p: string) => p.slice("templates/".length, -3);
        return [
          ...BUILT_IN_TEMPLATES.map((n) => {
            const over = own.find((p) => name(p).toLowerCase() === n.toLowerCase());
            return over
              ? { name: n, source: "space", path: over, text: here[over] }
              : { name: n, source: "built-in", path: null, text: `---\ntype: ${n.toLowerCase()}\n---\n# {{title}}\n` };
          }),
          ...own
            .filter((p) => !BUILT_IN_TEMPLATES.some((n) => n.toLowerCase() === name(p).toLowerCase()))
            .map((p) => ({ name: name(p), source: "space", path: p, text: here[p] })),
        ];
      }
      case "create_from_template": {
        const here = pagesOf(shown(args.space));
        const title = (args.title as string).trim();
        if (!title) throw "the title is empty; give the new Page a title";
        const path = (args.path as string | null) ?? `inbox/${title.replace(/[/\\]/g, "-")}.md`;
        if (path in here) throw `\`${path}\` already exists in Space \`${current}\`; give another title or \`path\``;
        here[path] = `# ${title}\n\nFrom ${args.template}.\n`;
        return path;
      }
      case "create_template": {
        const here = pagesOf(shown(args.space));
        const name = (args.name as string).trim();
        if (!name) throw "the name is empty; give the new template a name";
        const path = `templates/${name}.md`;
        if (path in here) throw `\`${path}\` already exists in Space \`${current}\`; give another title or \`path\``;
        here[path] = '---\ntype: template\ncreated: "{{date}}"\n---\n# {{title}}\n\n';
        return path;
      }
      // Stand-in for the core's links graph (tested in Rust): wiki links and relative .md links.
      case "search": {
        // A rough stand-in for slate-core's index (its rules are tested in
        // Rust): every word must be in the Page (any case, the last as a
        // prefix); the hit's line is the first with the most of them.
        const here = pagesOf(shown(args.space));
        const query = (args.query as string).toLowerCase();
        const words = query.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
        const typing = !/\s$/.test(query);
        if (!words.length) return { hits: [], total: 0 };
        const tokens = (line: string) => [...line.matchAll(/[\p{L}\p{N}]+/gu)];
        const hits = Object.entries(here)
          .sort(([a], [b]) => a.localeCompare(b))
          .flatMap(([path, text]) => {
            const is = (token: string, w: number) =>
              token === words[w] || (typing && w === words.length - 1 && token.startsWith(words[w]));
            const lines = text.split("\n");
            const found = (line: string) => new Set(tokens(line.toLowerCase()).flatMap((t) => words.flatMap((_, w) => (is(t[0], w) ? [w] : []))));
            const all = found(`${path} ${text}`);
            if (all.size < words.length) return [];
            let best = -1;
            lines.forEach((line, i) => {
              if (found(line).size > (best < 0 ? 0 : found(lines[best]).size)) best = i;
            });
            const raw = lines[Math.max(best, 0)];
            const snippet = raw.trim();
            const lead = Array.from(raw).length - Array.from(raw.trimStart()).length;
            const ranges = tokens(raw.toLowerCase())
              .filter((t) => words.some((_, w) => is(t[0], w)))
              .map((t) => {
                const from = Array.from(raw.slice(0, t.index)).length - lead;
                return [from, from + Array.from(t[0]).length] as [number, number];
              });
            const heading = lines.find((l) => l.startsWith("# "));
            const title = heading ? heading.slice(2).trim() : (path.split("/").pop() ?? path).replace(/\.md$/, "");
            return [{ path, title, line: Math.max(best, 0) + 1, snippet, ranges, score: 1 }];
          });
        return { hits: hits.slice(0, (args.limit as number | undefined) ?? 50), total: hits.length };
      }
      case "semantic_status":
        return semanticStatus();
      case "enable_semantic":
        // The download's progress, as the app sends it.
        if (!semantic.downloaded) {
          await emit(SEMANTIC_PROGRESS_EVENT, [FAKE_MODEL_BYTES / 2, FAKE_MODEL_BYTES]);
          await emit(SEMANTIC_PROGRESS_EVENT, [FAKE_MODEL_BYTES, FAKE_MODEL_BYTES]);
        }
        semantic.enabled = semantic.downloaded = true;
        settings = { ...settings, semantic: { enabled: true } };
        return semanticStatus();
      case "disable_semantic":
        semantic.enabled = false;
        settings = { ...settings, semantic: { enabled: false } };
        return semanticStatus();
      case "semantic_search": {
        if (!semantic.enabled) throw SEMANTIC_OFF;
        const query = args.query as string;
        if (!query.trim()) return { hits: [], total: 0 };
        return closest(shown(args.space), wordsOf(query), null, (args.limit as number | undefined) ?? 50);
      }
      case "similar_pages": {
        if (!semantic.enabled) throw SEMANTIC_OFF;
        const here = pagesOf(shown(args.space));
        const text = here[args.path as string];
        if (text === undefined) return { hits: [], total: 0 };
        const body = text.replace(/^---\n[\s\S]*?\n---\n/, "").split("\n").filter((l) => !/^\s*#/.test(l)).join("\n");
        return closest(shown(args.space), wordsOf(body), args.path as string, (args.limit as number | undefined) ?? 20, 2);
      }
      case "backlinks": {
        const here = pagesOf(shown(args.space));
        const target = (args.path as string).replace(/(\.md)?$/, ".md");
        const out: { path: string; line: number; text: string }[] = [];
        for (const [path, text] of Object.entries(here).sort(([a], [b]) => a.localeCompare(b))) {
          if (path === target) continue;
          text.split("\n").forEach((line, i) => {
            const wiki = [...line.matchAll(/\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]/g)].map((m) => `${m[1].trim()}.md`);
            const rel = [...line.matchAll(/\]\(([^)]+)\)/g)].map((m) => resolveRelative(path, m[1]));
            for (const t of [...wiki, ...rel]) if (t === target) out.push({ path, line: i + 1, text: line.trim() });
          });
        }
        return out;
      }
      case "pins":
        return pins[args.space as string] ?? [];
      case "pin_page": {
        const list = (pins[args.space as string] ??= []);
        const path = args.path as string;
        if (!list.includes(path)) {
          if (list.length >= 4) throw `Space \`${args.space}\` already has 4 pins; remove one first (SPC h h)`;
          list.push(path);
        }
        return [...list];
      }
      case "save_image": {
        // Rough stand-in for slate-core's `save_image` (tested in Rust).
        shown(args.space);
        const page = args.path as string;
        const ext = (args.ext as string).toLowerCase();
        if (!["png", "jpg", "jpeg", "gif", "webp"].includes(ext)) throw `slate saves png, jpg, jpeg, gif and webp images, not \`${ext}\``;
        const folder = page.slice(0, page.lastIndexOf("/") + 1);
        const slug = page.slice(folder.length, -3).toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "page";
        let n = 1;
        while (Object.keys(images).some((p) => p.startsWith(`${folder}assets/${slug}-${n}.`))) n++;
        images[`${folder}assets/${slug}-${n}.${ext}`] = args.data as string;
        return `assets/${slug}-${n}.${ext}`;
      }
      case "page_image": {
        shown(args.space);
        const page = args.path as string;
        const path = page.slice(0, page.lastIndexOf("/") + 1) + decodeURIComponent(args.link as string);
        const data = images[path];
        if (data === undefined) throw `\`${args.link}\` isn't an image file inside Space \`${args.space}\``;
        const ext = path.slice(path.lastIndexOf(".") + 1);
        return `data:image/${ext === "jpg" ? "jpeg" : ext};base64,${data}`;
      }
      case "set_pins":
        pins[args.space as string] = [...(args.pins as string[])];
        return [...pins[args.space as string]];
      case "agents":
        return {
          settings: settings.agents ?? defaultAgents(),
          agents: (["claude", "opencode"] as const).map((name) => ({
            name,
            label: name === "claude" ? "Claude Code" : "OpenCode",
            path: agentPaths[name] ?? null,
            headless:
              name === "claude"
                ? "cd '<project repo>' && claude -p --input-format stream-json --output-format stream-json --verbose --session-id '<session id>' --allowedTools mcp__slate,Read,Grep,Glob --permission-prompts none"
                : "cd '<project repo>' && opencode run --session '<session id>' --format json '<prompt>'",
            interactive: name === "claude" ? "cd '<project repo>' && claude --session-id '<session id>' '<prompt>'" : "cd '<project repo>' && opencode --session '<session id>' --prompt '<prompt>'",
          })),
        };
      case "agent_version": {
        const agent = args.agent as AgentKind;
        if (!agentPaths[agent]) throw `${agent} isn't installed`;
        return `${agentPaths[agent]} --version → 2.1.0`;
      }
      case "agent_connect":
        return connectStatus(args.agent as AgentKind);
      case "agent_connect_fix": {
        const agent = args.agent as AgentKind;
        connected[agent][args.check as string] = true;
        return connectStatus(agent);
      }
      case "agent_run": {
        const space = shown(args.space);
        const path = args.path as string;
        const agent = (args.agent as AgentKind | null) ?? settings.agents?.default ?? "claude";
        if (!agentPaths[agent]) throw `${agent === "claude" ? "Claude Code" : "OpenCode"} isn't installed`;
        const text = pagesOf(space)[path] ?? "";
        const kind = front(text, "type");
        const mode = (args.mode as RunMode | null) ?? (kind === "ticket" ? "terminal" : "headless");
        return startRun(space, path, agent, mode, `/sw:${kind === "ticket" ? "build" : "grill"} "/Users/me/${space}/${path}"`);
      }
      case "agent_send_answers": {
        const space = shown(args.space);
        const path = args.path as string;
        const plan = planOf(space, path);
        if (!plan) throw `\`${path}\` isn't in a plan: Send answers has nothing to continue`;
        return startRun(space, path, "claude", "headless", `/sw:grill "/Users/me/${space}/${plan}"`);
      }
      case "agent_stop":
      case "agent_new_session":
      case "agent_open_terminal": {
        const space = shown(args.space);
        const plan = planOf(space, args.path as string) ?? (args.path as string);
        for (const run of agentRuns.filter((r) => r.running && (r.plan ?? r.page) === plan)) {
          run.running = false;
          run.ended = 1001;
        }
        if (cmd === "agent_open_terminal") return startRun(space, args.path as string, "claude", "terminal", "");
        return cmd === "agent_stop" ? true : null;
      }
      case "agent_history":
        return agentRuns.map((r) => ({ ...r }));
      case "next_step": {
        const space = shown(args.space);
        const path = args.path as string;
        const agent = (args.agent as AgentKind | null) ?? settings.agents?.default ?? "claude";
        const root = spaces.find((s) => s.name === space)!.path;
        const step = fakeNextStep(root, path, pagesOf(space)[path] ?? "", agent);
        if (!step) throw `Copy for Claude has no \`/sw:\` command for \`${path}\``;
        return step;
      }
      case "plan_sessions": {
        const space = shown(args.space);
        const plan = planOf(space, args.path as string);
        if (!plan) throw `\`${args.path}\` isn't in a plan, so it has no sessions`;
        const text = pagesOf(space)[plan] ?? "";
        const current = front(text, "agent_session")?.split(":")[1] ?? null;
        const title = text.split("\n").find((l) => l.startsWith("# "))?.slice(2) ?? plan;
        return { plan, title, sessions: (sessions[plan] ?? []).map((x) => ({ ...x, current: x.id === current })) };
      }
      case "session_make_current":
      case "session_forget": {
        const space = shown(args.space);
        const plan = planOf(space, args.path as string);
        if (!plan) throw `\`${args.path}\` isn't in a plan`;
        const [agent, id] = (args.session as string).split(":");
        const here = pagesOf(space);
        const text = here[plan].replace(/agent_session: .*\n/, "");
        if (cmd === "session_make_current") here[plan] = text.replace(/\n---\n/, `\nagent_session: ${agent}:${id}\n---\n`);
        else {
          if (front(here[plan], "agent_session") === args.session) here[plan] = text;
          sessions[plan] = (sessions[plan] ?? []).filter((x) => x.id !== id);
        }
        return null;
      }
      case "session_transcript": {
        const id = (args.session as string).split(":")[1];
        if (!transcripts[id]) throw `Claude Code keeps no transcript of session ${id} that slate can find`;
        return transcripts[id];
      }
      case "live_sessions":
        shown(args.space);
        return live;
      case "capture_target":
      case "capture": {
        // Rough stand-in for slate-core's quick capture (tested in Rust):
        // the default Space's todo.md, or its Inbox's slug-named note.
        const capture = args.capture as Capture;
        const text = capture.text.trim();
        if (!text || text.includes("\n")) throw `a Card's title is one line of text, not \`${text}\``;
        const space = (spaces.find((s) => s.default) ?? spaces[0]).name;
        const here = pagesOf(space);
        let path = "todo.md";
        if (capture.kind === "note") {
          const inbox = Object.keys(here).some((p) => p.startsWith("Inbox/")) ? "Inbox" : "inbox";
          const name = text.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "note";
          path = `${inbox}/${name}.md`;
          for (let n = 2; path in here; n++) path = `${inbox}/${name}-${n}.md`;
        }
        if (cmd === "capture") {
          if (capture.kind === "todo") {
            const before = here["todo.md"] ?? "";
            delete here["todo.md"];
            here["todo.md"] = `${before}* [ ] ${text}\n`;
          } else {
            here[path] = `---\ntype: note\nstate: needs-triage\ncategory: note\ncreated: 2026-12-24\n---\n# ${text}\n`;
          }
        }
        return { space, path };
      }
      case "presence":
        return presence;
      default:
        throw new Error(`unexpected command ${cmd}`);
    }
  }, { shouldMockEvents: true });
  mockWindows("main");

  return {
    calls,
    /** The first Space's Pages. */
    pages,
    /** A Space's Pages. */
    pagesOf,
    /** The conflicts' losing sides kept so far. */
    kept,
    /** Harpoon pins by Space name. */
    pins,
    /** Image files saved in the first Space, by Space-relative path (base64). */
    images,
    /** The system clipboard. */
    system,
    /** Changes the Space's git state (as a commit or edit outside slate would). */
    setGit(state: GitState | null) {
      git = state;
    },
    /** Tickets' repo status by path (what `repo_status` answers). */
    repo,
    /** The calls of one command. */
    of: (cmd: string) => calls.filter((c) => c.cmd === cmd),
    /** Refuses every `cmd` call with `error` (null: works again), as a failing disk would. */
    fail(cmd: string, error: string | null) {
      if (error === null) failing.delete(cmd);
      else failing.set(cmd, error);
    },
    /** Holds every `cmd` call until the returned function is called. */
    hold(cmd: string): () => void {
      let release = () => {};
      held.set(cmd, new Promise<void>((r) => (release = r)));
      return () => {
        held.delete(cmd);
        release();
      };
    },
    /**
     * Writes (or, with `null`, deletes) Pages as Claude or git would, then
     * sends the change event the app's watcher would, for `space` (this
     * window's Space unless given).
     */
    async outside(changed: Record<string, string | null>, space = current): Promise<void> {
      const here = pagesOf(space);
      const changes: PageChange[] = Object.entries(changed).map(([path, text]) => {
        const kind = text === null ? "removed" : path in here ? "changed" : "added";
        // Written last: the most recently modified.
        delete here[path];
        if (text !== null) here[path] = text;
        return { path, kind, origin: "outside" };
      });
      await emit(PAGE_CHANGES_EVENT, { space, changes });
      await emit(SPACE_CHANGES_EVENT, { space, changes });
    },
    /** The runs so far (`agent_run`, …). */
    agentRuns,
    /** Sends an agent event, as the app's runner would. */
    async agentEvent(event: AgentEvent): Promise<void> {
      if (event.kind === "run") {
        const i = agentRuns.findIndex((r) => r.id === event.run.id);
        if (i >= 0) agentRuns[i] = event.run;
      }
      await emit(AGENT_EVENT, event);
    },
    /** The system-wide quick-capture shortcut, pressed: the app tells this window. */
    async quickCapture(): Promise<void> {
      await emit(QUICK_CAPTURE_EVENT);
    },
    /** The Space's history (heads, commits, REVIEW's changed Pages): change it as a commit would. */
    history,
    /** Sends `history-changed` for the Space, as the app does after a commit. */
    async committed(space = current): Promise<void> {
      await emit(HISTORY_EVENT, space);
    },
    /** Semantic search's state: `enabled`, and whether the model is `downloaded`. */
    semantic,
    /** Replaces the agent sessions `presence` lists. */
    setPresence(next: Presence[]) {
      presence = next;
    },
  };
}
