// INSIGHTS' keys, as tables (see `keymap.ts`): the six tiles, one tile
// drilled into, and the sidebar. Every action here also has a click: the
// tiles and rows, the range buttons, Refresh and Weekly review.
import type { KeyBinding } from "../keymap";

export type InsightsAction = "tile" | "drill" | "range" | "refresh" | "weekly" | "item" | "open" | "plan" | "back";

const TILE_KEYS = ["1", "2", "3", "4", "5", "6"];

/** Overview: every tile. */
export const OVERVIEW_KEYS: KeyBinding<InsightsAction>[] = [
  { keys: TILE_KEYS, action: "tile", label: "tile", show: "1-6" },
  { keys: ["Enter"], action: "drill", label: "drill in" },
  { keys: ["[", "]"], action: "range", label: "range", show: "[ ]" },
  { keys: ["R"], action: "refresh", label: "refresh" },
  { keys: ["W"], action: "weekly", label: "weekly review" },
];

/** One tile drilled into: the Cards or Pages behind it. `gp` is read by the view (two keys). */
export const DRILL_KEYS: KeyBinding<InsightsAction>[] = [
  { keys: ["j", "k"], action: "item", label: "move" },
  { keys: ["Enter"], action: "open", label: "open" },
  { keys: ["g"], action: "plan", label: "to BOARD", show: "gp" },
  { keys: TILE_KEYS, action: "tile", label: "tile", show: "1-6" },
  { keys: ["[", "]"], action: "range", label: "range", show: "[ ]" },
  { keys: ["R"], action: "refresh", label: "refresh" },
  { keys: ["Escape"], action: "back", label: "overview" },
];

/** The sidebar: dashboards, range and Spaces (`<cr>` is the focused row's button). */
export const SIDEBAR_KEYS: KeyBinding<InsightsAction>[] = [
  { keys: ["Enter"], action: "open", label: "open" },
  { keys: ["[", "]"], action: "range", label: "range", show: "[ ]" },
  { keys: ["R"], action: "refresh", label: "refresh" },
  // Its row is in the list (SPC t w); kept out of the footer for room.
  { keys: ["W"], action: "weekly", label: "weekly review", hidden: true },
];
