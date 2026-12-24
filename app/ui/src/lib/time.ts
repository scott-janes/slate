// How long ago something was, as TODAY and the Board show it: `31m`, `2h`, `3d`.

/** `seconds` (since the epoch) as an age from `now` (seconds; the clock's now by default). */
export function ago(seconds: number, now = Date.now() / 1000): string {
  const mins = Math.max(0, Math.round((now - seconds) / 60));
  if (mins < 60) return `${mins}m`;
  if (mins < 60 * 24) return `${Math.round(mins / 60)}h`;
  return `${Math.round(mins / (60 * 24))}d`;
}

const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/**
 * When a Page last changed, as TODAY's Recent shows it: `31m` or `2h` the
 * same day, the weekday (`Tue`) within the week, else the date (`Dec 3`).
 */
export function when(seconds: number, now = Date.now() / 1000): string {
  const age = now - seconds;
  if (age < 60 * 60 * 24) return ago(seconds, now);
  const d = new Date(seconds * 1000);
  if (age < 60 * 60 * 24 * 7) return DAYS[d.getDay()];
  return `${MONTHS[d.getMonth()]} ${d.getDate()}`;
}

/** An agent's name as a Card shows it: `claude` → `Claude`. */
export const agentName = (agent: string) => agent.charAt(0).toUpperCase() + agent.slice(1);
