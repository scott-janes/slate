// Which sidebar each app mode shows when expanded. A mode with no entry
// shows an empty state naming the ticket that builds the mode. To add
// one: write a component taking `SidebarProps` and exporting
// `SidebarExports`, then register it here with its sources and hints.
import type { AppMode } from "../api";
import type { SidebarSpec } from "./types";
import PlanSidebar from "./PlanSidebar.svelte";
import TodaySidebar from "./TodaySidebar.svelte";
import WriteSidebar from "./WriteSidebar.svelte";

export const SIDEBARS: Partial<Record<AppMode, SidebarSpec>> = {
  write: {
    sources: [
      { id: "files", label: "Files", icon: "files" },
      { id: "buffers", label: "Buffers", icon: "buffers" },
      { id: "git", label: "Git", icon: "git" },
    ],
    component: WriteSidebar,
    hints: [
      [
        ["a", "add"],
        ["A", "dir"],
        ["r", "rename"],
        ["d", "delete"],
      ],
      [
        ["m", "move"],
        ["/", "filter"],
        ["< >", "source"],
      ],
    ],
  },
  plan: {
    sources: [
      { id: "plans", label: "Plans", icon: "plans" },
      { id: "grill", label: "Grill", icon: "grill" },
      { id: "tickets", label: "Tickets", icon: "tickets" },
    ],
    component: PlanSidebar,
    hints: [
      [
        ["<cr>", "open"],
        ["h l", "fold"],
        ["/", "filter"],
        ["< >", "source"],
      ],
    ],
  },
  today: {
    sources: [
      { id: "lists", label: "Lists", icon: "lists" },
      { id: "done", label: "Done", icon: "done" },
    ],
    component: TodaySidebar,
    hints: [
      [
        ["<cr>", "open"],
        ["x", "toggle"],
        ["j k", "move"],
        ["< >", "source"],
      ],
    ],
  },
};
