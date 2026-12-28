// What the BOARD tests share (`Plan*.test.ts`): a Space with a plan, a grill
// round, a ticket, a spec and notes, the Board opened over the fake
// backend, and ways to read its columns and cards.
import { EditorView } from "@codemirror/view";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { flushSync } from "svelte";
import { expect } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";

export const PLAN = "Projects/slate/plans/v1/plan.md";
export const ROUND = "Projects/slate/plans/v1/grill/round-02.md";
export const TICKET = "Projects/slate/plans/v1/tickets/TICK-001.md";
export const SPEC = "Projects/slate/specs/SPEC-001-board.md";
export const IDEAS = "Projects/slate/notes/ideas.md";
export const KEYS = "Projects/slate/notes/keys.md";

export const pages = (): Record<string, string> => ({
  [PLAN]: "---\ntype: plan\nstate: active\n---\n# Plan — v1\n\n* [x] Grill it\n* [ ] Build it\n",
  [ROUND]:
    "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill — round 2\n\n* [x] **Q1 — Card ids?**\n  * suggestion: slugs\n  * answer:\n* [ ] **Q2 — Done dates?**\n  * suggestion: ISO dates\n  * why: they sort\n  * answer:\n* [ ] **Q3 — Columns?**\n  * suggestion: four\n  * answer:\n",
  [TICKET]: "---\ntype: ticket\nstate: doing\n---\n# TICK-001: Board\n\n* [ ] Wire MCP [status: blocked] [kind: review]\n* [x] Columns\n",
  [SPEC]: "---\ntype: spec\nstate: draft\npriority: 1\n---\n# SPEC-001 — Board\n",
  [IDEAS]: "---\nstatus: todo\npriority: 2\n---\n# Ideas\n\n* [ ] Colours\n* [ ] Fonts\n* [x] Keys\n",
  [KEYS]: "---\nstatus: blocked\nagent: scott\n---\n# Keymap\n",
  "notes/release.md": "---\nstatus: done\ndone: 2026-12-23\n---\n# Release notes\n",
  "notes/monday.md": "---\nstatus: done\ndone: 2026-12-21\n---\n# Monday notes\n",
  "notes/old.md": "---\nstatus: done\ndone: 2026-12-16\n---\n# Last week thing\n",
  "notes/undated.md": "---\nstatus: done\n---\n# Undated\n",
  "scratch.md": "* [ ] A line Card [status: awaiting-you]\n",
});

export const column = (name: string) => screen.getByRole("list", { name });
/** A column's card titles (Done, collapsed to its count, is shown first, as a click on it does). */
export const titles = (name: string) => {
  const count = name === "Done" ? screen.queryByTestId("done-count") : null;
  if (count) {
    fireEvent.click(count);
    flushSync();
  }
  return Array.from(column(name).querySelectorAll("[data-card] [data-card-title]")).map((s) => s.textContent?.trim());
};
export const selectedTitle = () =>
  document.querySelector("[aria-current=true] [data-card] [data-card-title]")?.textContent?.trim();
export const card = (title: string) =>
  Array.from(document.querySelectorAll<HTMLElement>("[data-card]")).find(
    (c) => c.querySelector("[data-card-title]")?.textContent?.trim() === title,
  )!;
export const appMode = () => screen.getByTestId("status-app-mode");
/** Opens the Board's Filters popover (view, agent, kind, Done window). */
export const openFilters = async () => {
  if (screen.getByRole("button", { name: /^Filters/ }).getAttribute("aria-expanded") !== "true")
    await userEvent.click(screen.getByRole("button", { name: /^Filters/ }));
};

/** Selects the Board card titled `title` with the keyboard (a click opens it): h to the first column, l to its column, j to it. */
export async function selectCard(title: string) {
  const view = document.querySelector<HTMLElement>("[data-pane=view]")!;
  // Focus the view unless the Board inside it already has the focus.
  if (!view.contains(document.activeElement)) view.focus();
  const target = card(title);
  const column = target.closest<HTMLElement>("section[data-column]")!;
  const columns = Array.from(document.querySelectorAll("section[data-column]"));
  for (let i = 0; i < columns.length; i++) await userEvent.keyboard("h");
  for (let i = 0; i < columns.indexOf(column); i++) await userEvent.keyboard("l");
  const cards = Array.from(column.querySelectorAll("[data-card]"));
  for (let i = 0; i < cards.indexOf(target); i++) await userEvent.keyboard("j");
}

export async function board(options: Parameters<typeof fakeBackend>[1] = {}) {
  const backend = fakeBackend(pages(), { mode: "plan", ...options });
  render(App);
  await waitFor(() => expect(titles("Awaiting you")).toHaveLength(2));
  return backend;
}

export function editorView(): EditorView {
  return EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
}
