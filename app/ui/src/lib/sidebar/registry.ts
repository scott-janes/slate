// Which sidebar each app mode shows when expanded. A mode with no entry
// shows an empty state naming the ticket that builds the mode. To add
// one: write a component taking `SidebarProps` and exporting
// `SidebarExports`, then register it here with its sources, and its key table for the footer.
import type { AppMode } from "../api";
import { type KeyBinding, keyHints } from "../keymap";
import type { SidebarSpec } from "./types";
import PlanSidebar, { PLAN_KEYS } from "./PlanSidebar.svelte";
import TodaySidebar, { TODAY_SIDEBAR_KEYS } from "./TodaySidebar.svelte";
import WriteSidebar, { WRITE_KEYS } from "./WriteSidebar.svelte";

/** A sidebar's footer: its keys' hints (from the same table its keys run from), four to a line, then `< >` source. */
function footer<A extends string>(table: KeyBinding<A>[]): [string, string][][] {
  const all = [...keyHints(table), ["< >", "source"] as [string, string]];
  const lines: [string, string][][] = [];
  for (let i = 0; i < all.length; i += 4) lines.push(all.slice(i, i + 4));
  return lines;
}

export const SIDEBARS: Partial<Record<AppMode, SidebarSpec>> = {
  write: {
    sources: [
      { id: "files", label: "Files", icon: "files" },
      { id: "buffers", label: "Buffers", icon: "buffers" },
      { id: "git", label: "Git", icon: "git" },
      { id: "pins", label: "Pins", icon: "pins" },
      { id: "links", label: "Backlinks", icon: "links" },
    ],
    component: WriteSidebar,
    hints: footer(WRITE_KEYS),
  },
  plan: {
    sources: [
      { id: "plans", label: "Plans", icon: "plans" },
      { id: "grill", label: "Grill", icon: "grill" },
      { id: "tickets", label: "Tickets", icon: "tickets" },
    ],
    component: PlanSidebar,
    hints: footer(PLAN_KEYS),
  },
  today: {
    sources: [
      { id: "lists", label: "Lists", icon: "lists" },
      { id: "done", label: "Done", icon: "done" },
    ],
    component: TodaySidebar,
    hints: footer(TODAY_SIDEBAR_KEYS),
  },
};
