// A plan's Sessions view's keys; each also has its button, which runs the
// same function, and the action registry (`lib/actions.ts`) reads them.
import type { KeyBinding } from "../keymap";

export type SessionAction = "close" | "move" | "expand" | "fold" | "resume" | "terminal" | "current" | "forget" | "view";

export const SESSION_KEYS: KeyBinding<SessionAction>[] = [
  { keys: ["j", "k"], action: "move", label: "move" },
  { keys: ["l", "Enter"], action: "expand", label: "runs" },
  { keys: ["h"], action: "fold", label: "fold" },
  { keys: ["r"], action: "resume", label: "Resume here" },
  { keys: ["t"], action: "terminal", label: "Open in terminal" },
  { keys: ["c"], action: "current", label: "Make current" },
  { keys: ["d"], action: "forget", label: "Forget" },
  { keys: ["v"], action: "view", label: "View conversation" },
  { keys: ["q", "Escape"], action: "close", label: "close", show: "q" },
];
