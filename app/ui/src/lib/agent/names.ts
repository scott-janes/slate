// What each agent is called: the short name on badges and in toasts
// ("Claude", "T3"), the long one in menus and notices ("Claude Code",
// "T3 Code"). One lookup, so a new agent never grows a ternary.
import type { AgentKind, OpensIn } from "../types/agents";

export const AGENT_LABELS: Record<AgentKind, { short: string; long: string }> = {
  claude: { short: "Claude", long: "Claude Code" },
  opencode: { short: "OpenCode", long: "OpenCode" },
  t3: { short: "T3", long: "T3 Code" },
};

/** An agent's short name: Claude, OpenCode, T3. */
export const agentShort = (agent: AgentKind): string => AGENT_LABELS[agent]?.short ?? agent;

/** An agent's long name: Claude Code, OpenCode, T3 Code. */
export const agentLong = (agent: AgentKind): string => AGENT_LABELS[agent]?.long ?? agent;

/** Where `agent` opens, in words: "the Claude app", "T3 Code", "a terminal". */
export const placeOf = (agent: AgentKind, opens: OpensIn): string =>
  agent === "t3" ? "T3 Code" : opens === "app" ? `the ${agentShort(agent)} app` : "a terminal";

/** What "Open in terminal" is for a session of `agent`: T3 Code has no terminal, so its thread opens in T3 Code; the others go where Settings says. */
export const openLabel = (agent: AgentKind | undefined, opens: OpensIn = "terminal") =>
  agent === "t3" || (agent && opens === "app") ? `Open in ${placeOf(agent, opens)}` : "Open in terminal";
