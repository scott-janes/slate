// A plan's pipeline and stack views' keys (the Board's `i` and `s`); their
// footer shows them, and the action registry (`lib/actions.ts`) reads them.
import type { KeyBinding } from "../keymap";

export type PlanViewAction = "stage" | "item" | "open" | "pipeline" | "stack" | "pr" | "refresh" | "close";
export const PIPELINE_KEYS: KeyBinding<PlanViewAction>[] = [
  { keys: ["h", "l"], action: "stage", label: "stage" },
  { keys: ["j", "k"], action: "item", label: "page" },
  { keys: ["Enter"], action: "open", label: "open" },
  { keys: ["s"], action: "stack", label: "stack" },
  { keys: ["Escape"], action: "close", label: "Board" },
];
export const STACK_KEYS: KeyBinding<PlanViewAction>[] = [
  { keys: ["j", "k"], action: "item", label: "ticket" },
  { keys: ["Enter"], action: "open", label: "open" },
  { keys: ["o"], action: "pr", label: "open PR" },
  { keys: ["r"], action: "refresh", label: "refresh" },
  { keys: ["i"], action: "pipeline", label: "pipeline" },
  { keys: ["Escape"], action: "close", label: "Board" },
];

/** Approving a spec (`<cr>` on its Awaiting you card): each key is also a button. */
export const SPEC_KEYS: KeyBinding<"approve" | "edit" | "back">[] = [
  { keys: ["a"], action: "approve", label: "approve" },
  { keys: ["e"], action: "edit", label: "edit in WRITE" },
  { keys: ["Escape"], action: "back", label: "back to the Board" },
];
