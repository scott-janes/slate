// Which sidebar each app mode shows when expanded. A mode with no entry
// shows an empty state naming the ticket that builds the mode. To add
// one: write a component taking `SidebarProps` and exporting
// `SidebarExports`, then register it here with its sources, and its key table for the footer.
import type { AppMode } from "../api";
import { type KeyBinding, footerHints, keyHints } from "../keymap";
import type { SidebarSpec } from "./types";
import PlanSidebar from "./PlanSidebar.svelte";
import TodaySidebar from "./TodaySidebar.svelte";
import ReviewSidebar, { REVIEW_SIDEBAR_HINTS } from "./ReviewSidebar.svelte";
import WriteSidebar from "./WriteSidebar.svelte";
import { PLAN_KEYS, WRITE_KEYS } from "./keys";
import InsightsSidebar from "./InsightsSidebar.svelte";
import { SIDEBAR_KEYS as INSIGHTS_SIDEBAR_KEYS } from "../insights/keys";

/** A sidebar's footer: its keys' hints (from the same table its keys run from), as many as fit its one line. */
function footer<A extends string>(table: KeyBinding<A>[]): [string, string][][] {
  return [footerHints([...keyHints(table), ["< >", "source"]], 4)];
}

export const SIDEBARS: Partial<Record<AppMode, SidebarSpec>> = {
  write: {
    sources: [
      { id: "files", label: "Files", icon: "files" },
      { id: "buffers", label: "Buffers", icon: "buffers" },
      { id: "git", label: "Git", icon: "git" },
      { id: "pins", label: "Pins", icon: "pins" },
      { id: "links", label: "Backlinks", icon: "links" },
      { id: "similar", label: "Similar", icon: "similar" },
    ],
    component: WriteSidebar,
    hints: footer(WRITE_KEYS),
    filter: "write-sidebar.filter",
    add: ["write-sidebar.add", "write-sidebar.dir", "new-from-template", "new-template"],
    rowMenu: {
      "*": [
        "write-sidebar.add",
        "write-sidebar.dir",
        "write-sidebar.rename",
        "write-sidebar.relocate",
        "write-sidebar.delete",
        "write-sidebar.file",
        "harpoon-add",
        "copy-link",
      ],
    },
  },
  plan: {
    sources: [
      { id: "plans", label: "Plans", icon: "plans" },
      { id: "grill", label: "Grill", icon: "grill" },
      { id: "tickets", label: "Tickets", icon: "tickets" },
      { id: "agents", label: "Agents", icon: "agents" },
    ],
    component: PlanSidebar,
    hints: footer(PLAN_KEYS),
    filter: "plan-sidebar.filter",
    add: ["plan-sidebar.ticket", "plan-sidebar.round", "new-from-template"],
    rowMenu: {
      agents: [],
      "*": [
        "plan-sidebar.open",
        "plan-sidebar.run",
        "plan-sidebar.ticket",
        "plan-sidebar.round",
        "plan-sidebar.state",
        "plan-sidebar.rename",
        "plan-sidebar.delete",
        "plan-sidebar.file",
        "copy-link",
      ],
    },
  },
  review: {
    sources: [
      { id: "changed", label: "Changed", icon: "changed" },
      { id: "history", label: "History", icon: "history" },
    ],
    component: ReviewSidebar,
    rowMenu: {
      changed: ["review-changed.open", "review-changed.accept-file", "review-changed.revert-file", "review-changed.accept-all"],
      history: ["review-history.open", "review-history.restore"],
    },
    hints: [footerHints([...REVIEW_SIDEBAR_HINTS, ["< >", "source"]], 3)],
  },
  insights: {
    sources: [{ id: "dashboards", label: "Dashboards", icon: "dashboards" }],
    component: InsightsSidebar,
    hints: [keyHints(INSIGHTS_SIDEBAR_KEYS)],
  },
  today: {
    sources: [
      { id: "lists", label: "Lists", icon: "lists" },
      { id: "done", label: "Done", icon: "done" },
    ],
    component: TodaySidebar,
    // TODAY's own footer is the one hint place: it names the same a, x and T.
    hints: [],
    add: ["today-sidebar.add"],
    rowMenu: { "*": ["today-sidebar.open", "today-sidebar.toggle", "today-sidebar.tomorrow", "today-sidebar.delete"] },
  },
};
