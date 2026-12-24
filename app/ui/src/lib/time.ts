// How long ago something was, as TODAY and the Board show it: `31m`, `2h`, `3d`.

/** `seconds` (since the epoch) as an age from `now` (seconds; the clock's now by default). */
export function ago(seconds: number, now = Date.now() / 1000): string {
  const mins = Math.max(0, Math.round((now - seconds) / 60));
  if (mins < 60) return `${mins}m`;
  if (mins < 60 * 24) return `${Math.round(mins / 60)}h`;
  return `${Math.round(mins / (60 * 24))}d`;
}

/** An agent's name as a Card shows it: `claude` → `Claude`. */
export const agentName = (agent: string) => agent.charAt(0).toUpperCase() + agent.slice(1);
