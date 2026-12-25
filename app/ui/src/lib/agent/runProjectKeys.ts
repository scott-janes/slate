// Run's project and repo picker's keys (`RunProject.svelte`); each also has
// its click place (a row, a button), and the action registry
// (`lib/actions.ts`) reads them.
import type { KeyBinding } from "../keymap";

export type RunProjectAction = "move" | "choose" | "new" | "cancel";

export const RUN_PROJECT_KEYS: KeyBinding<RunProjectAction>[] = [
  { keys: ["j", "k"], action: "move", label: "move", ctrl: true },
  { keys: ["ArrowDown", "ArrowUp"], action: "move", label: "move", hidden: true },
  { keys: ["Enter"], action: "choose", label: "choose" },
  { keys: ["n"], action: "new", label: "new project", ctrl: true },
  { keys: ["Escape"], action: "cancel", label: "cancel" },
];
