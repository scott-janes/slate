// The sidebars' keys as tables (see `keymap.ts`): each runs its keys and
// renders its footer from the same table, and the action registry
// (`lib/actions.ts`) reads them.
import type { KeyBinding } from "../keymap";

export type WriteAction = "move" | "filter" | "clear" | "add" | "dir" | "rename" | "relocate" | "delete" | "file";

/** WRITE's sidebar keys; the footer shows them too. */
export const WRITE_KEYS: KeyBinding<WriteAction>[] = [
  { keys: ["j", "k"], action: "move", label: "move", hidden: true },
  { keys: ["a"], action: "add", label: "add" },
  { keys: ["r"], action: "rename", label: "rename" },
  { keys: ["d"], action: "delete", label: "delete" },
  { keys: ["A"], action: "dir", label: "dir" },
  { keys: ["m"], action: "relocate", label: "move" },
  { keys: ["f"], action: "file", label: "file" },
  { keys: ["/"], action: "filter", label: "filter" },
  { keys: ["Escape"], action: "clear", label: "clear filter", hidden: true },
];

export type PlanAction = "move" | "open" | "fold" | "filter" | "clear" | "ticket" | "round" | "rename" | "delete" | "state" | "file" | "run";

/** The plans sidebar's keys; the footer shows them too. */
export const PLAN_KEYS: KeyBinding<PlanAction>[] = [
  { keys: ["j", "k"], action: "move", label: "move", hidden: true },
  { keys: ["a"], action: "ticket", label: "ticket" },
  { keys: ["g"], action: "round", label: "round" },
  { keys: ["s"], action: "state", label: "status" },
  { keys: ["Enter"], action: "open", label: "open" },
  { keys: ["h", "l"], action: "fold", label: "fold", show: "h l" },
  { keys: ["/"], action: "filter", label: "filter" },
  { keys: ["Escape"], action: "clear", label: "clear filter", hidden: true },
  { keys: ["r"], action: "rename", label: "rename" },
  { keys: ["d"], action: "delete", label: "delete" },
  { keys: ["f"], action: "file", label: "file" },
  { keys: ["R"], action: "run", label: "run next step" },
];

export type TodayAction = "move" | "open" | "add" | "delete" | "toggle" | "tomorrow";

/** TODAY's sidebar keys; the footer shows them too. */
export const TODAY_SIDEBAR_KEYS: KeyBinding<TodayAction>[] = [
  { keys: ["j", "k"], action: "move", label: "move", hidden: true },
  { keys: ["a"], action: "add", label: "add" },
  { keys: ["x"], action: "toggle", label: "toggle" },
  { keys: ["T"], action: "tomorrow", label: "tomorrow" },
  { keys: ["Enter"], action: "open", label: "open" },
  { keys: ["d"], action: "delete", label: "delete" },
];
