// Run with options…'s keys (`RunOptions.svelte`); each also has its button,
// and the action registry (`lib/actions.ts`) reads them.
import type { KeyBinding } from "../keymap";

export type RunOptionsAction = "run" | "cancel";

export const RUN_OPTIONS_KEYS: KeyBinding<RunOptionsAction>[] = [
  { keys: ["Enter"], action: "run", label: "run" },
  { keys: ["Escape"], action: "cancel", label: "cancel" },
];
