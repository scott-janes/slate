// TODAY's own keys (any other key may be an item's); its hints show them,
// and the action registry (`lib/actions.ts`) reads them.
import type { KeyBinding } from "../keymap";

export type TodayViewAction = "move" | "open" | "new-page" | "add" | "toggle" | "tomorrow" | "plan" | "grill" | "run";

/** TODAY's own keys; any other key may be an item's. */
export const TODAY_KEYS: KeyBinding<TodayViewAction>[] = [
  { keys: ["n"], action: "new-page", label: "new Page" },
  { keys: ["a", "t"], action: "add", label: "add todo", show: "a" },
  { keys: ["j", "k"], action: "move", label: "move" },
  { keys: ["Enter"], action: "open", label: "open" },
  { keys: ["x"], action: "toggle", label: "toggle" },
  { keys: ["T"], action: "tomorrow", label: "tomorrow" },
  { keys: ["P"], action: "plan", label: "plan" },
  { keys: ["G"], action: "grill", label: "grill" },
  { keys: ["R"], action: "run", label: "run next step" },
];
