// The agent runner (the app's `agent.rs`, slate-core `agents`, `runs`,
// `presence`): agents, runs, sessions and their events.
// Types only, as the app's commands send them; `lib/api.ts` re-exports them.

import type { Guard } from "./board";

/** An agent CLI slate can run (slate-core `AgentKind`). */
export type AgentKind = "claude" | "opencode" | "t3";

/** One sw step's agent and model (slate-core `StepChoice`, `[agents] steps`). */
export interface StepChoice {
  agent: AgentKind;
  /** The model for this step; empty: the agent's default model. */
  model: string;
}

/** How a T3 Code run's output reaches the Agent panel (slate-core `T3Output`). */
export type T3Output = "live" | "final";

/** One model a picker offers. */
export interface ModelOption {
  /** What is saved (T3's are `provider: model`; one ending in `: ` is a provider whose model you type). */
  value: string;
  /** What the picker shows. */
  label: string;
}

/** What `agent_model_options` answers: the models to pick from. */
export interface ModelOptions {
  agent: AgentKind;
  options: ModelOption[];
  /** Where they came from: slate's aliases, the CLI, a probe of T3 Code, or nothing. */
  source: "static" | "cli" | "probe" | "unavailable";
  /** Why there are none (the CLI isn't installed, no server, …). */
  note?: string | null;
}

export type AgentTerminal = "wezterm" | "terminal" | "ghostty" | "iterm";

/** Where an agent's interactive runs and sessions open: a terminal or its own app. */
export type OpensIn = "terminal" | "app";

/** How a run happens: headless (streamed into the Agent panel), in a terminal, or in the agent's app. */
export type RunMode = "headless" | "terminal" | "app";

export interface AgentsSettings {
  default: AgentKind;
  /** A live session's process ends after this many idle minutes. */
  idle_minutes: number;
  /** Where terminal runs open; absent or null: WezTerm when installed, else Terminal. */
  terminal?: AgentTerminal | null;
  /** Where Claude Code's and OpenCode's interactive runs open (T3 Code's: always T3 Code). */
  claude_opens: OpensIn;
  opencode_opens: OpensIn;
  /** The sw plugin's `skills/` folder, for OpenCode (which can't run `/sw:` commands). */
  sw_skills: string;
  /** What a plan's Run does by default: `auto` runs 2+ ready tickets in parallel; `one` builds one ticket. */
  run_mode: "auto" | "one";
  /** What this computer is called on a ticket it builds in a synced Space; empty: the system's name for it. */
  computer: string;
  /** A parallel run's most tickets building at once. */
  max_at_once: number;
  /** A plan Done more than this many days has its sessions cleaned up; 0 never. */
  cleanup_days: number;
  /** The session an in-order run uses by default (a parallel run's is always per ticket). */
  in_order_session: "new-per-ticket" | "plan";
  claude: { headless: string; interactive: string };
  opencode: { headless: string; interactive: string };
  t3: { headless: string; interactive: string };
  /** The model claude's runs use; empty: Claude Code's default. */
  claude_model: string;
  /** The model opencode's runs use; empty: OpenCode's default. */
  opencode_model: string;
  /** T3 Code's provider instance for slate's runs; empty: the project's. */
  t3_provider: string;
  /** T3 Code's model for slate's runs; empty: the project's default model. */
  t3_model: string;
  /** Per sw step (`grill`, `spec`, …): its agent and model; a step with no row runs the default agent. */
  steps: Record<string, StepChoice>;
  /** Live: polled into the Agent panel while it runs; final: the reply when it ends. */
  t3_output: T3Output;
  /** Seconds between polls (live only; at least 1). */
  t3_poll_secs: number;
}

/** One agent in Settings → Agents. */
export interface AgentInfo {
  name: AgentKind;
  label: string;
  /** Its CLI, if found. */
  path: string | null;
  /** Whether Settings shows its settings (OpenCode: found, or one of its settings set). */
  shown: boolean;
  /** The exact headless command a plan's first run uses. */
  headless: string;
  /** The exact terminal command. */
  interactive: string;
}

export interface AgentsView {
  agents: AgentInfo[];
  settings: AgentsSettings;
  /** What this computer is called while `settings.computer` is empty. */
  computer: string;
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

/** A toast slate shows once on start (`sw_plugin_notices`). */
export interface StartNotice {
  kind: "error" | "info";
  text: string;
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
  /** The agent that runs it. */
  agent: AgentKind;
  mode: RunMode;
  /** The in-progress guard on the Page: the step is held, or offers Build anyway. */
  guard?: Guard | null;
}

/** What Run must ask before a run on a plan (slate-core `RunNeed`). */
export type RunNeed = "project" | "repo";

/** A project Run's picker offers, with its repo as written. */
export interface ProjectRepo {
  name: string;
  repo: string | null;
  /** The repo is this computer's own place for it, not the one `_config.md` shares. */
  here: boolean;
  /** The repo is a folder on this computer. */
  found: boolean;
}

/** Where a run on a Page starts, or what to ask first (slate-core `RunPlace`). */
export interface RunPlace {
  /** The folder the run starts in; null while `need` is set. */
  cwd: string | null;
  project: string | null;
  need: RunNeed | null;
  projects: ProjectRepo[];
}

/** One agent session of a plan (slate-core `SessionSummary`, with whether a transcript is there). */
export interface AgentSessionInfo {
  agent: AgentKind;
  id: string;
  /** Unix seconds (0 with no runs yet). */
  started: number;
  last_active: number;
  live: boolean;
  /** The plan's current session (kept in the run store). */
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

/** An agent session at work now (the BOARD sidebar's Agents tab). */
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
  /** A tool call's target (its path, file_path, pattern or question). */
  target: string | null;
  at: string | null;
}

export type AgentEvent =
  | { kind: "run"; run: AgentRun }
  | { kind: "output"; run: number; line: string }
  /** A toast: a parallel run started what a Done unblocked, or couldn't. */
  | { kind: "notice"; text: string; error: boolean };

/** What a plan's Run does now (slate-core `TicketRunPlan`), with the button's label. */
export interface TicketRun {
  plan: string;
  /** Parallel: the ready tickets at once, each in a worktree; continuous: in blocker order in the main checkout; one: a ticket's build. */
  mode: "parallel" | "continuous" | "one";
  /** The tickets it builds (paths). */
  tickets: string[];
  max_at_once: number;
  agent: AgentKind;
  session: "new-per-ticket" | "plan";
  /** "Run 3 in parallel", "Run 4 in order", "Build TICK-021". */
  label: string;
}

/** An open ticket in Run with options… (slate-core `RunChoice`): ready, waiting on open tickets, or in Blocked / Awaiting you (not pickable). */
export interface RunChoice {
  path: string;
  id: string;
  title: string;
  column: "todo" | "doing" | "blocked" | "awaiting-you" | "done";
  ready: boolean;
  waits_on: string[];
}

/** Run with options…: the plan's best run, its open tickets, and Settings' max at once. */
export interface RunOptions {
  best: TicketRun;
  tickets: RunChoice[];
  max_default: number;
}

/** What an agent session is doing (slate-core `Activity`): mid-turn, or its turn ended with the session open. */
export interface Activity {
  session: string;
  agent: AgentKind;
  space: string;
  /** The Page its run is for. */
  page: string;
  state: "working" | "waiting";
  /** Unix seconds: since when. */
  at: number;
}

/** An agent session writing Pages lately (slate-core `SessionPresence`). */
export interface Presence {
  id: string;
  /** The MCP client's name, e.g. `claude-code`. */
  client: string;
  last_seen: number;
  pages: { space: string; path: string; at: number }[];
}
