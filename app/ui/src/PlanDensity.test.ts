// The Board's density: comfortable (every detail) or compact (one line per
// card: kind icon, title, project and one badge, the action or the repo
// status). `z` or the header's toggle switches them; the window remembers
// its choice in the session.
import { screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { RepoStatus } from "./lib/api";
import { TICKET, board, card, selectedTitle } from "./Plan.fixture";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const toggle = () => screen.getByRole("button", { name: "Compact cards" });
const cards = () => Array.from(document.querySelectorAll<HTMLElement>("[data-card]"));

const repo: RepoStatus = {
  repo: "/r",
  flow: "stacked",
  base: "main",
  branch: "slate/board",
  exists: true,
  checked_out: false,
  ahead: 2,
  behind: 0,
  dirty: 0,
  last_commit: { short: "a5bed79", subject: "TICK-001: columns", time: 1_700_000_000 },
  commits: [],
  pr: { number: 44, state: "open", url: "https://x/44", checks: "failing" },
};

describe("the Board's density", () => {
  it("starts comfortable; z switches every card to one line and back, and the window remembers it", async () => {
    const backend = await board();
    expect(toggle()).toHaveAttribute("aria-pressed", "false");
    expect(cards().every((c) => c.dataset.density === "comfortable")).toBe(true);

    await userEvent.keyboard("z");

    expect(toggle()).toHaveAttribute("aria-pressed", "true");
    expect(cards().every((c) => c.dataset.density === "compact")).toBe(true);
    expect(backend.of("set_board_density").map((c) => c.args)).toEqual([{ density: "compact" }]);
    await userEvent.keyboard("z");
    expect(cards().every((c) => c.dataset.density === "comfortable")).toBe(true);
    expect(backend.of("set_board_density").map((c) => c.args.density)).toEqual(["compact", "comfortable"]);
  });

  it("the header's toggle does what z does", async () => {
    const backend = await board();

    await userEvent.click(toggle());

    expect(toggle()).toHaveAttribute("aria-pressed", "true");
    expect(toggle()).toHaveAttribute("title", "Compact cards (z)");
    expect(backend.of("set_board_density").map((c) => c.args)).toEqual([{ density: "compact" }]);
  });

  it("opens in the density the window had last session", async () => {
    await board({ density: "compact" });

    await waitFor(() => expect(cards().every((c) => c.dataset.density === "compact")).toBe(true));
    expect(toggle()).toHaveAttribute("aria-pressed", "true");
  });

  it("a compact card is one line: kind icon, title, project, then the action or the repo status as a badge", async () => {
    await board({ density: "compact", repo: { [TICKET]: repo } });
    await waitFor(() => expect(card("SPEC-001 — Board").dataset.density).toBe("compact"));

    const spec = card("SPEC-001 — Board");
    expect(spec.querySelector("svg")).not.toBeNull();
    expect(within(spec).getByTestId("project")).toHaveTextContent("slate");
    // The action's verb, never cut: the whole of it is the tooltip.
    expect(within(spec).getByTestId("action")).toHaveTextContent(/^Approve$/);
    expect(within(spec).getByTestId("action")).toHaveAttribute("title", "<cr>: Approve spec");
    expect(within(spec).getByTestId("action")).toHaveClass("shrink-0");
    expect(within(spec).getByTestId("action")).not.toHaveClass("truncate");
    expect(spec.querySelector("[data-key=priority]")).toHaveTextContent("P1");
    // No second line: no meta, progress, repo row or stage.
    expect(within(spec).queryByTestId("stage")).toBeNull();
    expect(within(spec).queryByTestId("progress")).toBeNull();
    expect(spec).not.toHaveTextContent("Claude");

    const ticket = card("TICK-001: Board");
    await waitFor(() => expect(within(ticket).getByTestId("repo-badge")).toHaveTextContent("CI failing"));
    expect(within(ticket).queryByTestId("repo-status")).toBeNull();
    // A compact card has no Run button under it: its menu's r runs the step.
    expect(ticket.parentElement!.querySelector("[data-testid=card-run]")).toBeNull();
  });

  it("the keys work the same in compact", async () => {
    await board({ density: "compact" });
    await waitFor(() => expect(cards()[0].dataset.density).toBe("compact"));

    await userEvent.keyboard("lj");
    expect(selectedTitle()).toBe("Ideas");
  });
});
