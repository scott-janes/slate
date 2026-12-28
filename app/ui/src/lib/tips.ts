// The tooltips of slate's pills (TICK-015): what a step button does, in
// words that name no agent (the agent is a setting), and what a chip says.
// The Board, TODAY and WRITE's header take them from here.

/** The Grill step: the grill skill asks about the plan, round by round. */
export const GRILL_TIP = "Grill me about this: questions about the plan, one round at a time";

/** What each agent step does, by its label's first words (slate-core `SwCommand::label`). */
const STEPS: [string, string][] = [
  ["Grill", GRILL_TIP],
  ["Write spec", "Write the spec: what to build and how to test it, from the plan's decisions"],
  ["Make tickets", "Split the spec into tickets, one change each"],
  ["Build", "Build it test-first, then review it"],
  ["Pick up", "Pick up from this handoff"],
  ["Triage", "Sort this out: what it is and what happens next"],
];

/** A step button's tooltip (`Build TICK-021` → what Build does), with its key. */
export function stepTip(run: string, key: string): string {
  const tip = STEPS.find(([step]) => run === step || run.startsWith(`${step} `))?.[1] ?? `Run: ${run}`;
  return `${tip} (${key})`;
}

/** A chip's tooltip: what its word is (`P1` → Priority 1). */
export function chipTip(key: string, label: string): string {
  if (key === "priority") return `Priority ${label.replace(/^P/, "")}`;
  if (key === "status") return `Status: ${label}`;
  if (key === "kind") return `Type: ${label}`;
  if (key === "stage") return `Stage: ${label}`;
  return `${key}: ${label}`;
}
