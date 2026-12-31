// What each agent is called: the short name on badges and in toasts
// ("Claude", "T3"), the long one in menus and notices ("Claude Code",
// "T3 Code"). One lookup, so a new agent never grows a ternary.
import type { AgentKind } from "../types/agents";

export const AGENT_LABELS: Record<AgentKind, { short: string; long: string }> = {
  claude: { short: "Claude", long: "Claude Code" },
  opencode: { short: "OpenCode", long: "OpenCode" },
  t3: { short: "T3", long: "T3 Code" },
};

/** An agent's short name: Claude, OpenCode, T3. */
export const agentShort = (agent: AgentKind): string => AGENT_LABELS[agent]?.short ?? agent;

/** An agent's long name: Claude Code, OpenCode, T3 Code. */
export const agentLong = (agent: AgentKind): string => AGENT_LABELS[agent]?.long ?? agent;

/** What "Open in terminal" is for a session of `agent`: T3 Code has no terminal, so its thread opens in T3 Code. */
export const openLabel = (agent: AgentKind | undefined) => (agent === "t3" ? "Open in T3 Code" : "Open in terminal");
