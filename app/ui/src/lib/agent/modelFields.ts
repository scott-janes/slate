// The model pickers' value rules: one agent's stored model as its picker
// shows it, and a picked value split back into T3 Code's provider and model
// (its options are `provider: model`; the others are bare ids).
import type { AgentKind, AgentsSettings } from "../types/agents";

/** One agent's stored model, as its picker shows it (T3's is `provider: model`). */
export function modelValue(settings: AgentsSettings, agent: AgentKind): string {
  if (agent === "t3") {
    if (!settings.t3_model) return "";
    return settings.t3_provider ? `${settings.t3_provider}: ${settings.t3_model}` : settings.t3_model;
  }
  return agent === "claude" ? settings.claude_model : settings.opencode_model;
}

/** A picked value split: T3's `provider: model`, else just the model. */
export function splitModel(value: string): { provider: string; model: string } {
  const at = value.indexOf(": ");
  return at >= 0 ? { provider: value.slice(0, at), model: value.slice(at + 2) } : { provider: "", model: value };
}
