// The agent runner for one window: runs started from here (SPC a a, SPC a
// s, ⌘↵, Send answers), every run's streamed output (the app reports runs
// from every window on `agent-event`), the run history, and presence (which
// agent sessions are writing which Pages). Running an agent is an
// alternative to Copy for Claude, never a replacement: both work.
import { type Activity, type AgentEvent, type AgentKind, type AgentRun, type AgentSessionInfo, type OpensIn, type Presence, type RunMode, type RunPlace, type TicketRun, api } from "../api";
import { message } from "../pageSession.svelte";
import { ago } from "../time";
import { type OutputLine, describe } from "./stream";
import { agentLong, agentShort, placeOf } from "./names";

export { agentLong, agentShort } from "./names";

/** Open in terminal's toast. */
const opened = (run: AgentRun) =>
  run.agent === "t3" || run.mode === "app" ? `Opened in ${placeOf(run.agent, "app")}` : `Opened in a terminal: ${run.command}`;

/** At most this many output lines are kept per run. */
const KEPT_LINES = 2000;

export interface AgentHost {
  report(error: string | null): void;
  notice(text: string): void;
  /** A run wrote Pages it hadn't before (newest last). */
  wrote?(run: AgentRun, pages: string[]): void;
  /** Asks for the plan's project and repo (Run's picker); true once they are written. */
  askProject?(space: string, path: string, place: RunPlace): Promise<boolean>;
}

/** A Page's agent badge: what a session on it is doing (`working`, `waiting`), else who wrote it lately (`edited`). */
export interface PageBadge {
  state: "working" | "waiting" | "edited";
  /** `Claude · working`, `Claude · edited 2m ago`. */
  text: string;
  title: string;
}

/**
 * The badge for `path` in `space`: its agent activity wins (working over
 * waiting); with none, presence says who edited it and how long ago
 * (OpenCode, or Claude without the sw plugin's hooks). Null: no badge.
 */
export function pageBadge(activity: Activity[], presence: Presence[], space: string, path: string, now = Date.now() / 1000): PageBadge | null {
  const on = activity.filter((a) => a.space === space && a.page === path);
  const working = on.filter((a) => a.state === "working");
  const shown = working.length ? working : on;
  if (shown.length) {
    const who = [...new Set(shown.map((a) => agentShort(a.agent)))].join(", ");
    return working.length
      ? { state: "working", text: `${who} · working`, title: `${who} is working on this Page` }
      : { state: "waiting", text: `${who} · waiting`, title: `${who} finished its turn: the session waits for you` };
  }
  const wrote = presence.flatMap((p) => p.pages.filter((t) => t.space === space && t.path === path).map((t) => ({ who: agentLabel(p.client), at: t.at })));
  if (!wrote.length) return null;
  const who = [...new Set(wrote.map((w) => w.who))].join(", ");
  const at = Math.max(...wrote.map((w) => w.at));
  const age = ago(at, now);
  return { state: "edited", text: `${who} · edited ${age} ago`, title: `${who} edited this Page ${age} ago` };
}

/** Each Page of `space` agent sessions are writing, with who: `{ "plans/v1/plan.md": "Claude" }`. */
export function editingMap(presence: Presence[], space: string | null): Record<string, string> {
  const map: Record<string, string> = {};
  for (const p of presence)
    for (const t of p.pages)
      if (t.space === space) {
        const who = agentLabel(p.client);
        map[t.path] = map[t.path] && map[t.path] !== who ? `${map[t.path]}, ${who}` : who;
      }
  return map;
}

/** What a disabled run button says when no agent is set up. */
export const NOT_CONNECTED = "Set up in Settings → Agents";

/** `<agent>:<id>`, as the session commands take a session. */
export const sessionKey = (s: Pick<AgentSessionInfo, "agent" | "id">) => `${s.agent}:${s.id}`;

/** An agent's short name: Claude, OpenCode, T3 (the lookup in `./names`). */

/** The folder of a plan's `plan.md` (with its slash), or "" for the Space's root plan. */
const planFolder = (plan: string) => plan.slice(0, plan.lastIndexOf("/") + 1);

/** How a session is named: `claude-code` → Claude, `t3` → T3 Code, else its client name. */
export function agentLabel(client: string): string {
  if (/claude/i.test(client)) return "Claude";
  if (/opencode/i.test(client)) return "OpenCode";
  if (/^t3|t3-code/i.test(client)) return "T3 Code";
  return client;
}

export class AgentStore {
  runs = $state<AgentRun[]>([]);
  /** Each run's output, as the panel shows it. */
  output = $state<Record<number, OutputLine[]>>({});
  presence = $state<Presence[]>([]);
  /** What agent sessions are doing: working, or waiting once the turn ended. */
  activity = $state<Activity[]>([]);
  /** The Agent panel is showing. */
  open = $state(false);
  /** The run the panel shows (the latest when null). */
  selected = $state<number | null>(null);
  /** The default agent's CLI is found (null until known): the run buttons are disabled without it. */
  connected = $state<boolean | null>(null);
  /** The default agent (Settings → Agents), what SPC a a runs; null until read. */
  defaultAgent = $state<AgentKind | null>(null);
  /** Where each agent's interactive runs and sessions open (Settings → Agents). */
  private opensIn = $state<Partial<Record<AgentKind, OpensIn>>>({});
  opens = (agent: AgentKind | undefined): OpensIn => (agent && this.opensIn[agent]) || "terminal";
  /** The plan whose Sessions view is open: a Page in it. */
  sessionsFor = $state<{ space: string; path: string } | null>(null);

  constructor(private host: AgentHost) {}

  /** The run the panel shows. */
  get current(): AgentRun | null {
    return this.runs.find((r) => r.id === this.selected) ?? this.runs.at(-1) ?? null;
  }

  /** The run working now on the plan `path` is in (or on `path` itself, outside a plan). */
  runningFor(space: string, path: string): AgentRun | null {
    const live = this.runs.filter(
      (r) => r.running && r.space === space && (r.plan ? path.startsWith(planFolder(r.plan)) : r.page === path),
    );
    return live.at(-1) ?? null;
  }

  /** Whether an agent is carrying on the grill round at `path`: a live run on its plan (the folder it is in), or on its `page:` (a round about an Inbox page). */
  carryingOn(space: string, path: string, page?: string | null): boolean {
    return !!(this.runningFor(space, path) ?? (page ? this.runningFor(space, page) : null));
  }

  /** Reads whether the default agent's CLI is found (Settings → Agents). */
  async refreshConnected() {
    try {
      const view = await api.agents();
      this.connected = !!view.agents.find((a) => a.name === view.settings.default)?.path;
      this.defaultAgent = view.settings.default;
      this.opensIn = { claude: view.settings.claude_opens, opencode: view.settings.opencode_opens };
    } catch {
      this.connected = null;
    }
  }

  /** Listens for runs and loads what happened so far; returns the unlisten. */
  async start(): Promise<() => void> {
    const unlisten = await api.onAgentEvent((e) => this.handle(e));
    void this.refreshConnected();
    try {
      this.runs = await api.agentHistory();
    } catch {
      // No history: nothing ran yet.
    }
    await this.refreshPresence();
    return unlisten;
  }

  handle(event: AgentEvent) {
    if (event.kind === "notice") {
      if (event.error) this.host.report(event.text);
      else this.host.notice(event.text);
      return;
    }
    if (event.kind === "output") {
      const lines = describe(event.line);
      if (!lines.length) return;
      const kept = [...(this.output[event.run] ?? []), ...lines];
      this.output[event.run] = kept.slice(-KEPT_LINES);
      return;
    }
    const run = event.run;
    // A headless run's start or end changes its session's activity.
    void this.refreshActivity();
    const i = this.runs.findIndex((r) => r.id === run.id);
    const before = i >= 0 ? this.runs[i].pages : [];
    if (i >= 0) this.runs[i] = run;
    else this.runs.push(run);
    const added = run.pages.filter((p) => !before.includes(p));
    if (added.length) this.host.wrote?.(run, added);
  }

  /** Reads presence and agent activity again. */
  async refreshPresence() {
    try {
      this.presence = await api.presence();
    } catch {
      this.presence = [];
    }
    await this.refreshActivity();
  }

  async refreshActivity() {
    try {
      this.activity = await api.agentActivity();
    } catch {
      this.activity = [];
    }
  }

  /**
   * Whether a run on the Page can start: a Page in a plan runs in its
   * project's repo, never the Space's folder, so a missing project or repo
   * is asked for first (the host's picker); false when it isn't given.
   */
  private async placed(space: string, path: string): Promise<boolean> {
    let place: RunPlace;
    try {
      place = await api.runPlace(space, path);
    } catch (e) {
      this.host.report(message(e));
      return false;
    }
    if (!place.need) return true;
    if (this.host.askProject) return this.host.askProject(space, path, place);
    this.host.report(`${path} needs its project and repo before an agent runs on it`);
    return false;
  }

  /** Runs the Page's next sw step with `agent` (else the default), asking for its project and repo first when it has none. */
  async run(space: string, path: string, agent?: AgentKind | null, mode?: RunMode | null, anyway = false): Promise<AgentRun | null> {
    if (!(await this.placed(space, path))) return null;
    try {
      const run = await api.agentRun(space, path, agent, mode, anyway);
      this.started(run);
      this.host.notice(
        run.mode === "app"
          ? `Opened ${placeOf(run.agent, "app")}: press Enter there to send the prompt`
          : run.mode === "terminal"
          ? `Opened ${agentLong(run.agent)} in a terminal`
          : `${agentShort(run.agent)} is working on ${path}`,
      );
      return run;
    } catch (e) {
      this.host.report(message(e));
      return null;
    }
  }

  /** Run on a plan: a parallel run of its ready tickets (each in its own worktree and terminal), a continuous run in order, else one ticket's build. */
  async runPlan(space: string, path: string, agent?: AgentKind | null, plan?: TicketRun): Promise<AgentRun[]> {
    try {
      const runs = await api.agentRunPlan(space, path, agent);
      for (const run of runs) this.started(run);
      if (plan?.mode === "continuous" && runs.length > 0) this.host.notice(`${plan.label}: the first ticket started, the rest follow at each Done`);
      else if (runs.length > 1) this.host.notice(`Building ${runs.length} tickets in parallel, each in its own worktree`);
      return runs;
    } catch (e) {
      this.host.report(message(e));
      return [];
    }
  }

  /** Opens a run's link (a T3 Code thread) in the browser. */
  async openLink(url: string): Promise<void> {
    try {
      await api.openExternal(url);
    } catch (e) {
      this.host.report(message(e));
    }
  }

  /** Run with options…'s Run: the run picked (slate-core checks it); true once a ticket started. */
  async runOptions(space: string, run: Omit<TicketRun, "label">): Promise<boolean> {
    try {
      const runs = await api.agentRunOptions(space, run);
      for (const r of runs) this.started(r);
      const order = run.mode === "parallel" ? "in parallel, each in its own worktree" : "in order: the rest follow at each Done";
      this.host.notice(`Building ${run.tickets.length === 1 ? "1 ticket" : `${run.tickets.length} tickets`} ${order}`);
      return true;
    } catch (e) {
      this.host.report(message(e));
      return false;
    }
  }

  /** Build in a worktree: the ready ticket at `path` builds in its own worktree and terminal. */
  async runWorktree(space: string, path: string, agent?: AgentKind | null): Promise<AgentRun | null> {
    try {
      const run = await api.agentRunWorktree(space, path, agent);
      this.started(run);
      this.host.notice(`Building ${path} in its own worktree, in ${placeOf(run.agent, run.mode === "app" ? "app" : "terminal")}`);
      return run;
    } catch (e) {
      this.host.report(message(e));
      return null;
    }
  }

  /** "Send answers": the round's plan continues in its session. */
  async sendAnswers(space: string, path: string): Promise<AgentRun | null> {
    if (!(await this.placed(space, path))) return null;
    try {
      const run = await api.agentSendAnswers(space, path);
      this.started(run);
      this.host.notice("Answers sent: the agent picks up the round");
      return run;
    } catch (e) {
      this.host.report(message(e));
      return null;
    }
  }

  private started(run: AgentRun) {
    if (!this.runs.some((r) => r.id === run.id)) this.runs.push(run);
    this.selected = run.id;
    if (run.mode === "headless") this.open = true;
  }

  /** The Page a panel action acts on: the shown run's plan, else its Page. */
  private target(): { space: string; path: string } | null {
    const run = this.current;
    if (!run) {
      this.host.report("No agent run yet: SPC a a runs one on the open Page");
      return null;
    }
    return { space: run.space, path: run.plan ?? run.page };
  }

  /** Stop: ends the process; the session is kept for the next run. */
  async stop() {
    const t = this.target();
    if (!t) return;
    try {
      const stopped = await api.agentStop(t.space, t.path);
      this.host.notice(stopped ? "Stopped: the session is kept, the next run resumes it" : "Nothing is running there");
    } catch (e) {
      this.host.report(message(e));
    }
  }

  /** New session: the next run (of the plan, else the Page) starts afresh. */
  async newSession() {
    const t = this.target();
    if (!t) return;
    try {
      await api.agentNewSession(t.space, t.path);
      this.host.notice("New session: the next run starts a fresh one");
    } catch (e) {
      this.host.report(message(e));
    }
  }

  /** Open in terminal: take over the plan's session interactively (T3 Code: open its thread there). */
  async openInTerminal() {
    const t = this.target();
    if (!t) return;
    try {
      const run = await api.agentOpenTerminal(t.space, t.path);
      this.host.notice(opened(run));
    } catch (e) {
      this.host.report(message(e));
    }
  }

  /** Stop from a run button: ends the run on the plan `path` is in. */
  async stopFor(space: string, path: string) {
    try {
      const stopped = await api.agentStop(space, path);
      this.host.notice(stopped ? "Stopped: the session is kept, the next run resumes it" : "Nothing is running there");
    } catch (e) {
      this.host.report(message(e));
    }
  }

  /** Opens the Sessions view of the plan `path` is in. */
  openSessions(space: string, path: string) {
    this.sessionsFor = { space, path };
  }

  closeSessions() {
    this.sessionsFor = null;
  }

  /** Make current: the plan's next run continues `session`. */
  async makeCurrent(space: string, plan: string, session: AgentSessionInfo): Promise<boolean> {
    try {
      await api.sessionMakeCurrent(space, plan, sessionKey(session));
      this.host.notice(`${agentShort(session.agent)} session ${session.id.slice(0, 8)} is the plan's session now`);
      return true;
    } catch (e) {
      this.host.report(message(e));
      return false;
    }
  }

  /** Resume here: `session` becomes the plan's, and the plan's next step runs in it. */
  async resume(space: string, plan: string, session: AgentSessionInfo): Promise<AgentRun | null> {
    if (!session.current && !(await this.makeCurrent(space, plan, session))) return null;
    return this.run(space, plan, session.agent);
  }

  /** Open in terminal: `claude --resume <id>` (or OpenCode's) in the terminal. */
  async openSessionInTerminal(space: string, plan: string, session: AgentSessionInfo) {
    try {
      const run = await api.agentOpenTerminal(space, plan, sessionKey(session));
      this.host.notice(opened(run));
    } catch (e) {
      this.host.report(message(e));
    }
  }

  /** Forget: the session leaves the plan's run log (and stops being current). */
  async forget(space: string, plan: string, session: AgentSessionInfo): Promise<boolean> {
    try {
      await api.sessionForget(space, plan, sessionKey(session));
      this.host.notice(`Forgot ${agentShort(session.agent)} session ${session.id.slice(0, 8)}`);
      return true;
    } catch (e) {
      this.host.report(message(e));
      return false;
    }
  }

  /** Shows the run before (-1) or after (1) the one shown. */
  step(by: number) {
    if (!this.runs.length) return;
    const at = this.runs.findIndex((r) => r.id === this.current?.id);
    const next = Math.max(0, Math.min(this.runs.length - 1, at + by));
    this.selected = this.runs[next].id;
  }
}
