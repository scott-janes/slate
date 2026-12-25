// The Agent panel's keys; its footer shows them, and its buttons run the same handlers.
import type { KeyBinding } from "../keymap";

export type AgentPanelAction = "runs" | "stop" | "new-session" | "terminal" | "sessions" | "close";

/** The panel's keys; its footer shows them, and the buttons run the same handlers. */
export const AGENT_PANEL_KEYS: KeyBinding<AgentPanelAction>[] = [
  { keys: ["j", "k"], action: "runs", label: "runs" },
  { keys: ["c"], ctrl: true, action: "stop", label: "stop", show: "⌃C" },
  { keys: ["N"], action: "new-session", label: "new session" },
  { keys: ["T"], action: "terminal", label: "open in terminal" },
  { keys: ["S"], action: "sessions", label: "sessions" },
  { keys: ["q", "Escape"], action: "close", label: "close", show: "q" },
];
