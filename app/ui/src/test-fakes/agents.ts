// The fake backend's commands for the agent runner: agents,
// runs, sessions and presence.
import { type AgentKind, type AgentsSettings, type ModelOptions, type RunMode } from "../lib/api";
import { agentLong } from "../lib/agent/names";
import { defaultAgents } from "./defaults";
import { fakeNextStep, front } from "./rules";
import { type FakeState, UNHANDLED } from "./state";

/** The models each agent's picker offers (as `agent_model_options` answers). */
const plain = (...ids: string[]) => ids.map((id) => ({ value: id, label: id }));
const MODEL_OPTIONS: Record<AgentKind, Pick<ModelOptions, "source" | "options">> = {
  claude: { source: "static", options: plain("default", "best", "fable", "sonnet", "opus", "haiku", "sonnet[1m]", "opus[1m]", "opusplan") },
  opencode: { source: "cli", options: plain("anthropic/claude-sonnet-4-5", "openai/gpt-5", "qwen/qwen3-coder") },
  t3: {
    source: "probe",
    options: [
      { value: "claudeAgent: claude-opus-5-6", label: "Claude → Opus 5.6" },
      { value: "claudeAgent: claude-haiku-5-5", label: "Claude → Haiku 5.5" },
      { value: "codex: gpt-5.2", label: "Codex → GPT-5.2" },
      { value: "pi: opencode-go/glm-5.4", label: "Pi → opencode-go/glm-5.4" },
      { value: "cursor: ", label: "Cursor → type a model id…" },
    ],
  },
};

/** Answers `cmd` if it is one of this area's commands, else `UNHANDLED`. */
export function agentsCommands(F: FakeState, cmd: string, args: Record<string, unknown>): unknown {
  /** Settings → Agents has `agent` open in its own app (slate-core's `AgentsSettings::opens`). */
  const opensInApp = (agent: AgentKind) =>
    (agent === "claude" && F.settings.agents?.claude_opens === "app") || (agent === "opencode" && F.settings.agents?.opencode_opens === "app");
  switch (cmd) {
    case "agents": {
      const settings = F.settings.agents ?? defaultAgents();
      return {
        settings,
        computer: "Laptop",
        agents: (["claude", "opencode", "t3"] as const).map((name) => ({
          name,
          label: { claude: "Claude Code", opencode: "OpenCode", t3: "T3 Code" }[name],
          path: F.agentPaths[name] ?? null,
          // As slate-core's AgentsSettings::shows (tested in Rust).
          shown:
            name === "claude" ||
            !!F.agentPaths[name] ||
            (name === "opencode" ? opencodeSet(settings) : t3Set(settings)),
          headless:
            name === "claude"
              ? "cd '<project repo>' && claude -p --input-format stream-json --output-format stream-json --verbose --session-id '<session id>' --allowedTools mcp__slate,Read,Grep,Glob --permission-prompts none"
              : name === "opencode"
                ? "cd '<project repo>' && opencode run --session '<session id>' --format json '<prompt>'"
                : "cd '<project repo>' && t3 thread start . '<prompt>' --json",
          interactive:
            name === "claude"
              ? "cd '<project repo>' && claude --session-id '<session id>' '<prompt>'"
              : name === "opencode"
                ? "cd '<project repo>' && opencode --session '<session id>' --prompt '<prompt>'"
                : "cd '<project repo>' && t3 thread start . '<prompt>'",
        })),
      };
    }
    case "agent_model_options": {
      // The models each picker offers; a failing agent exercises the text fallback.
      const agent = args.agent as AgentKind;
      if (F.options.modelOptionsFail?.includes(agent)) throw `can't list ${agent} models: the CLI isn't talking to slate`;
      const found = MODEL_OPTIONS[agent];
      return { agent, ...found, note: null } satisfies ModelOptions;
    }
    case "agent_version": {
      const agent = args.agent as AgentKind;
      if (!F.agentPaths[agent]) throw `${agent} isn't installed`;
      return `${F.agentPaths[agent]} --version → 2.1.0`;
    }
    case "sw_plugin_notices": {
      const notices = F.options.swNotices ?? [];
      F.options.swNotices = [];
      return notices;
    }
    case "agent_connect":
      return F.connectStatus(args.agent as AgentKind);
    case "agent_connect_fix": {
      const agent = args.agent as AgentKind;
      const failure = F.options.fixFails?.[`${agent}:${args.check}`];
      if (failure) throw failure;
      F.connected[agent][args.check as string] = true;
      return F.connectStatus(agent);
    }
    case "agent_run": {
      const space = F.shown(args.space);
      const path = args.path as string;
      const agent = (args.agent as AgentKind | null) ?? F.settings.agents?.default ?? "claude";
      if (!F.agentPaths[agent]) throw `${agentLong(agent)} isn't installed`;
      // slate-core's in-progress guard refuses, unless Build anyway.
      const guard = F.guards[path];
      if (guard && !args.anyway) throw guard.reason ?? `${guard.id} is in progress: Build anyway runs it again`;
      const text = F.pagesOf(space)[path] ?? "";
      const kind = front(text, "type");
      let mode = (args.mode as RunMode | null) ?? (kind === "ticket" ? "terminal" : "headless");
      if (mode === "terminal" && opensInApp(agent)) mode = "app";
      // The run log is the session Page's: it gets a uid first (prepare_run).
      const owner = F.sessionPage(space, path);
      if (owner) F.ensureUid(space, owner);
      return F.startRun(space, path, agent, mode, `/sw:${kind === "ticket" ? "build" : "grill"} "/Users/me/${space}/${path}"`);
    }
    case "ticket_run_plan": {
      const space = F.shown(args.space);
      const plan = F.planOf(space, args.path as string) ?? (args.path as string);
      const run = F.ticketRuns[plan];
      if (run) return { plan, ...run };
      return { plan, mode: "one", tickets: [], max_at_once: 3, agent: "claude", session: "plan", label: "" };
    }
    case "agent_run_plan": {
      // A parallel run starts each of its tickets in a terminal of its own (slate-core picks the ready ones).
      const space = F.shown(args.space);
      const path = args.path as string;
      const plan = F.planOf(space, path) ?? path;
      const run = F.ticketRuns[plan];
      if (!run || run.mode === "one") return [F.startRun(space, path, "claude", "terminal", `/sw:build "/Users/me/${space}/${path}"`)];
      // A continuous run starts its first ticket; the rest follow at each Done.
      if (run.mode === "continuous") return [F.startRun(space, run.tickets[0], "claude", "terminal", `/sw:build "/Users/me/${space}/${run.tickets[0]}"`)];
      return run.tickets.map((t) => F.startRun(space, t, "claude", "terminal", `/sw:build "/Users/me/${space}/${t}"`));
    }
    case "ticket_run_options": {
      // Run with options…: the best run, and the plan's open tickets (the test's `runOptions`, else none).
      const space = F.shown(args.space);
      const plan = F.planOf(space, args.path as string) ?? (args.path as string);
      const run = F.ticketRuns[plan] ?? { mode: "one", tickets: [], max_at_once: 1, agent: "claude", session: "plan", label: "" };
      return { best: { plan, ...run }, tickets: F.runChoices[plan] ?? [], max_default: 3 };
    }
    case "agent_run_options": {
      // slate-core checks the run; here it starts the first ticket (in order) or each (parallel).
      const space = F.shown(args.space);
      const run = args.run as { tickets: string[]; mode: string; agent: AgentKind; session: string };
      if (run.mode === "parallel" && run.session === "plan") throw new Error("A parallel run gives each ticket a new session: the plan's session is for a run in order");
      const starts = run.mode === "parallel" ? run.tickets : run.tickets.slice(0, 1);
      return starts.map((t) => F.startRun(space, t, run.agent, "terminal", `/sw:build "/Users/me/${space}/${t}"`));
    }
    case "agent_run_worktree": {
      // Build in a worktree: only a ready ticket whose plan is busy with another (slate-core's rule).
      const space = F.shown(args.space);
      const path = args.path as string;
      const guard = F.guards[path];
      if (guard && guard.kind !== "busy") throw guard.reason ?? `${guard.id} is in progress: Build anyway runs it again`;
      F.ensureUid(space, path);
      return F.startRun(space, path, "claude", "terminal", `/sw:build "/Users/me/${space}/${path}"`);
    }
    case "agent_send_answers": {
      const space = F.shown(args.space);
      const path = args.path as string;
      // The round's `skill:` on its `page:`, else the grill on its plan (the core's rule).
      const text = F.pagesOf(space)[path] ?? "";
      const page = front(text, "page");
      const skill = front(text, "skill") ?? "grill";
      const target = page ?? F.planOf(space, path);
      if (!target) throw `\`${path}\` isn't in a plan and says no \`page:\`: Send answers has nothing to continue`;
      return F.startRun(space, page ?? path, "claude", "headless", `/sw:${skill} "/Users/me/${space}/${target}"`);
    }
    case "agent_stop":
    case "agent_new_session":
    case "agent_open_terminal": {
      const space = F.shown(args.space);
      if (cmd === "agent_open_terminal" && String(args.session ?? "").startsWith("t3:")) {
        // T3 Code's thread opens there; its run goes on.
        const run = F.startRun(space, args.path as string, "t3", "headless", "");
        return { ...run, running: false, command: "https://app.t3.codes/threads/x" };
      }
      const plan = F.planOf(space, args.path as string) ?? (args.path as string);
      for (const run of F.agentRuns.filter((r) => r.running && (r.plan ?? r.page) === plan)) {
        run.running = false;
        run.ended = 1001;
      }
      if (cmd === "agent_open_terminal") return F.startRun(space, args.path as string, "claude", opensInApp("claude") ? "app" : "terminal", "");
      return cmd === "agent_stop" ? true : null;
    }
    case "agent_history":
      return F.agentRuns.map((r) => ({ ...r }));
    case "project_repos":
      F.shown(args.space);
      return (F.options.projectRepos ??= []).map((p) => ({ ...p }));
    case "set_project_repo": {
      F.shown(args.space);
      const list = (F.options.projectRepos ??= []);
      const found = list.find((p) => p.name === args.project);
      const repo = (args.repo as string | null) ?? null;
      if (found) Object.assign(found, { repo, found: !!repo });
      else list.push({ name: args.project as string, repo, here: false, found: !!repo });
      return null;
    }
    case "run_place":
      F.shown(args.space);
      return F.runPlace ?? { cwd: "/Users/me/git/repo", project: null, need: null, projects: [] };
    case "set_run_project":
      F.shown(args.space);
      F.runPlace = null;
      return { cwd: (args.repo as string | null) ?? "/Users/me/git/repo", project: args.project, need: null, projects: [] };
    case "next_step": {
      const space = F.shown(args.space);
      const path = args.path as string;
      const agent = (args.agent as AgentKind | null) ?? F.settings.agents?.default ?? "claude";
      const root = F.spaces.find((s) => s.name === space)!.path;
      const step = fakeNextStep(root, path, F.pagesOf(space)[path] ?? "", agent);
      if (!step) throw `Copy for Claude has no \`/sw:\` command for \`${path}\``;
      return { ...step, guard: F.guards[path] ?? null };
    }
    case "plan_sessions": {
      const space = F.shown(args.space);
      const plan = F.sessionPage(space, args.path as string);
      if (!plan) throw `no Page \`${args.path}\`, so it has no sessions`;
      const text = F.pagesOf(space)[plan] ?? "";
      const current = F.currentSessions[plan]?.split(":")[1] ?? null;
      const title = text.split("\n").find((l) => l.startsWith("# "))?.slice(2) ?? plan;
      return { plan, title, sessions: (F.sessions[plan] ?? []).map((x) => ({ ...x, current: x.id === current })) };
    }
    case "session_make_current":
    case "session_forget": {
      const space = F.shown(args.space);
      const plan = F.sessionPage(space, args.path as string);
      if (!plan) throw `no Page \`${args.path}\``;
      const id = (args.session as string).split(":")[1];
      if (cmd === "session_make_current") F.currentSessions[plan] = args.session as string;
      else {
        if (F.currentSessions[plan] === args.session) delete F.currentSessions[plan];
        F.sessions[plan] = (F.sessions[plan] ?? []).filter((x) => x.id !== id);
      }
      return null;
    }
    case "session_transcript": {
      const id = (args.session as string).split(":")[1];
      if (!F.transcripts[id]) throw `Claude Code keeps no transcript of session ${id} that slate can find`;
      return F.transcripts[id];
    }
    case "live_sessions":
      F.shown(args.space);
      return F.live;
    case "presence":
      return F.presence;
    case "agent_activity":
      return F.activity;
    default:
      return UNHANDLED;
  }
}

/** One of OpenCode's settings is set: the default agent, the sw skills folder, its commands. */
function opencodeSet(a: AgentsSettings): boolean {
  const plain = defaultAgents();
  return a.default === "opencode" || a.sw_skills !== plain.sw_skills || JSON.stringify(a.opencode) !== JSON.stringify(plain.opencode);
}

/** One of T3 Code's settings is set: the default agent, its commands, provider, model, output or poll interval. */
function t3Set(a: AgentsSettings): boolean {
  const plain = defaultAgents();
  return (
    a.default === "t3" ||
    JSON.stringify(a.t3) !== JSON.stringify(plain.t3) ||
    a.t3_provider !== plain.t3_provider ||
    a.t3_model !== plain.t3_model ||
    a.t3_output !== plain.t3_output ||
    a.t3_poll_secs !== plain.t3_poll_secs
  );
}
