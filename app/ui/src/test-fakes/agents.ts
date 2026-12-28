// The fake backend's commands for the agent runner: agents,
// runs, sessions and presence.
import { type AgentKind, type AgentsSettings, type RunMode } from "../lib/api";
import { defaultAgents } from "./defaults";
import { fakeNextStep, front } from "./rules";
import { type FakeState, UNHANDLED } from "./state";

/** Answers `cmd` if it is one of this area's commands, else `UNHANDLED`. */
export function agentsCommands(F: FakeState, cmd: string, args: Record<string, unknown>): unknown {
  switch (cmd) {
    case "agents":
      return {
        settings: F.settings.agents ?? defaultAgents(),
        agents: (["claude", "opencode"] as const).map((name) => ({
          name,
          label: name === "claude" ? "Claude Code" : "OpenCode",
          path: F.agentPaths[name] ?? null,
          // As slate-core's AgentsSettings::shows (tested in Rust).
          shown: name === "claude" || !!F.agentPaths[name] || opencodeSet(F.settings.agents ?? defaultAgents()),
          headless:
            name === "claude"
              ? "cd '<project repo>' && claude -p --input-format stream-json --output-format stream-json --verbose --session-id '<session id>' --allowedTools mcp__slate,Read,Grep,Glob --permission-prompts none"
              : "cd '<project repo>' && opencode run --session '<session id>' --format json '<prompt>'",
          interactive: name === "claude" ? "cd '<project repo>' && claude --session-id '<session id>' '<prompt>'" : "cd '<project repo>' && opencode --session '<session id>' --prompt '<prompt>'",
        })),
      };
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
      if (!F.agentPaths[agent]) throw `${agent === "claude" ? "Claude Code" : "OpenCode"} isn't installed`;
      // slate-core's in-progress guard refuses, unless Build anyway.
      const guard = F.guards[path];
      if (guard && !args.anyway) throw guard.reason ?? `${guard.id} is in progress: Build anyway runs it again`;
      const text = F.pagesOf(space)[path] ?? "";
      const kind = front(text, "type");
      const mode = (args.mode as RunMode | null) ?? (kind === "ticket" ? "terminal" : "headless");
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
      const plan = F.planOf(space, args.path as string) ?? (args.path as string);
      for (const run of F.agentRuns.filter((r) => r.running && (r.plan ?? r.page) === plan)) {
        run.running = false;
        run.ended = 1001;
      }
      if (cmd === "agent_open_terminal") return F.startRun(space, args.path as string, "claude", "terminal", "");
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
      if (found) found.repo = (args.repo as string | null) ?? null;
      else list.push({ name: args.project as string, repo: (args.repo as string | null) ?? null });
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
