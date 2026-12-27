// PLAN's Board cards: every priority as a mark (P1–P3), and how long a
// Doing or Blocked card has been in its column (its `since:`, counted by
// slate-core: tested in Rust), amber from 7 days and red from 14.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";
import { card, pages, titles } from "./Plan.fixture";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

// The fake's today is 2026-12-24.
const AGED = {
  "notes/stuck.md": "---\nstatus: blocked\nsince: 2026-12-08\n---\n# Stuck\n",
  "notes/slow.md": "---\nstatus: doing\npriority: 3\nsince: 2026-12-15\n---\n# Slow\n",
  "notes/fresh.md": "---\nstatus: doing\nsince: 2026-12-22\n---\n# Fresh\n",
  "notes/waiting.md": "---\nstatus: todo\nsince: 2026-11-01\n---\n# Waiting\n",
  // The tone boundaries: 6 days quiet, 7 amber, 14 red.
  "notes/six.md": "---\nstatus: doing\nsince: 2026-12-18\n---\n# Six\n",
  "notes/week.md": "---\nstatus: doing\nsince: 2026-12-17\n---\n# Week\n",
  "notes/fortnight.md": "---\nstatus: blocked\nsince: 2026-12-10\n---\n# Fortnight\n",
};

async function agedBoard(compact = false) {
  fakeBackend({ ...pages(), ...AGED }, { mode: "plan", ...(compact ? { density: "compact" as const } : {}) });
  render(App);
  await waitFor(() => expect(titles("Awaiting you")).toHaveLength(2));
}

describe("Board card priority and age", () => {
  it("shows P1, P2 and P3 as a small mark in the card's head, and nothing without a priority", async () => {
    await agedBoard();

    expect(card("SPEC-001 — Board").querySelector("[data-key=priority]")).toHaveTextContent("P1");
    const p2 = card("Ideas").querySelector("[data-key=priority]")!;
    expect(p2).toHaveTextContent("P2");
    expect(p2).toHaveAttribute("title", "Priority 2");
    expect(card("Slow").querySelector("[data-key=priority]")).toHaveTextContent("P3");
    expect(card("Fresh").querySelector("[data-key=priority]")).toBeNull();
  });

  it("shows how long a Doing or Blocked card has been there, amber from 7 days and red from 14, and no age elsewhere", async () => {
    await agedBoard();

    const stuck = within(card("Stuck")).getByTestId("age");
    expect(stuck).toHaveTextContent("16d");
    expect(stuck).toHaveAttribute("data-tone", "late");
    expect(stuck).toHaveAttribute("title", "16 days in Blocked");
    const slow = within(card("Slow")).getByTestId("age");
    expect(slow).toHaveTextContent("9d");
    expect(slow).toHaveAttribute("data-tone", "slow");
    const fresh = within(card("Fresh")).getByTestId("age");
    expect(fresh).toHaveTextContent("2d");
    expect(fresh).not.toHaveAttribute("data-tone");
    expect(within(card("Waiting")).queryByTestId("age")).toBeNull();
  });

  it("turns amber at exactly 7 days and red at exactly 14", async () => {
    await agedBoard();

    expect(within(card("Six")).getByTestId("age")).not.toHaveAttribute("data-tone");
    expect(within(card("Week")).getByTestId("age")).toHaveAttribute("data-tone", "slow");
    expect(within(card("Fortnight")).getByTestId("age")).toHaveAttribute("data-tone", "late");
  });

  it("keeps the age chip on a compact card", async () => {
    await agedBoard(true);

    expect(within(card("Stuck")).getByTestId("age")).toHaveTextContent("16d");
    // Stuck, Slow, Fresh, Six, Week and Fortnight: the Doing and Blocked cards with a `since:`.
    expect(screen.queryAllByTestId("age")).toHaveLength(6);
  });
});
