// The Harpoon pin menu's keys (SPC h h); its hints show them too.
import type { KeyBinding } from "./keymap";

export type HarpoonAction = "move" | "down" | "up" | "remove" | "open" | "jump" | "close";

/** The pin menu's keys; its hints show them too. */
export const HARPOON_KEYS: KeyBinding<HarpoonAction>[] = [
  { keys: ["j", "k", "ArrowDown", "ArrowUp"], action: "move", label: "move", show: "j/k" },
  { keys: ["J"], action: "down", label: "move down" },
  { keys: ["K"], action: "up", label: "move up" },
  { keys: ["d"], action: "remove", label: "remove" },
  { keys: ["Enter"], action: "open", label: "open" },
  { keys: ["1", "2", "3", "4"], action: "jump", label: "open pin", show: "1-4" },
  { keys: ["Escape", "q"], action: "close", label: "close", show: "<esc>" },
];
