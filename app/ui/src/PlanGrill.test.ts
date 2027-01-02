// BOARD: a grill round opened from the Board, full screen.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { PLAN, ROUND, SPEC, pages, titles, selectedTitle, appMode, board } from "./Plan.fixture";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

describe("a grill round opened from the Board", () => {
  async function openSplit() {
    const backend = await board();
    await userEvent.keyboard("j{Enter}");
    const split = await screen.findByRole("region", { name: "Grill answers" });
    await waitFor(() => expect(split).toHaveTextContent("Q2"));
    return { backend, split };
  }

  it("<cr> on a grill round fills the main area with its first open question, suggestion and notes; the Board is hidden", async () => {
    const { split } = await openSplit();

    expect(within(split).getByTestId("grill-title")).toHaveTextContent("Grill: Plan — v1 #2");
    expect(split).toHaveTextContent("Q2 of 3");
    expect(split).toHaveTextContent("Done dates?");
    expect(within(split).getByTestId("suggestion")).toHaveTextContent("ISO dates");
    expect(within(split).getByTestId("why")).toHaveTextContent("they sort");
    expect(split).not.toHaveTextContent("suggestion:");
    expect(split).not.toHaveTextContent("why:");
    expect(within(split).getByTestId("grill-counts")).toHaveTextContent("1 answered · 2 open");
    expect(screen.getByRole("textbox", { name: "Answer Q2" })).toHaveFocus();
    expect(split).toHaveAttribute("data-full", "true");
    expect(screen.queryByRole("list", { name: "Awaiting you" })).toBeNull();
    expect(screen.queryByLabelText("Filters")).toBeNull();
    expect(appMode()).toHaveTextContent("BOARD");
  });

  it("shows every line of a long suggestion, and runs them together in the rail's line once accepted", async () => {
    const long = "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill — round 2\n\n* [ ] **Q1 — Which flows?**\n  * suggestion: five.\n    Standard: Grill, then Build.\n    Quick: never a spec.\n  * answer:\n* [ ] **Q2 — More?**\n  * suggestion: no\n  * answer:\n";
    fakeBackend({ ...pages(), [ROUND]: long }, { mode: "plan" });
    render(App);
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(2));
    await userEvent.keyboard("j{Enter}");
    const split = await screen.findByRole("region", { name: "Grill answers" });

    const lines = await within(split).findByText(/^five\./);
    expect(lines.textContent).toBe("five.\nStandard: Grill, then Build.\nQuick: never a spec.");
    expect(lines).toHaveClass("whitespace-pre-line");
    await userEvent.click(within(split).getByRole("button", { name: /Accept suggestion/ }));

    const rail = within(within(split).getByRole("navigation", { name: "Questions" })).getAllByRole("button")[0];
    await waitFor(() => expect(rail).toHaveTextContent("five. Standard: Grill, then Build. Quick: never a spec."));
  });

  it("the actions sit on one line and the footer doesn't repeat them", async () => {
    const { split } = await openSplit();

    const actions = within(split).getByTestId("grill-actions");
    expect(actions).toHaveClass("flex-nowrap");
    expect(within(actions).getAllByRole("button").map((b) => b.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "Save and next <c-s>",
      "Accept suggestion <c-y>",
      "Skip ]q",
      "Ask Claude to rephrase <c-c>",
    ]);
    const footer = within(split).getByLabelText("Grill keys");
    for (const label of ["save", "accept", "rephrase", "Skip"]) expect(footer).not.toHaveTextContent(label);
    expect(footer).toHaveTextContent("[q prev");
  });

  it("1 to 3 pick an option: on an empty answer box, and off it", async () => {
    const backend = fakeBackend(
      {
        ...pages(),
        [ROUND]:
          "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill — round 2\n\n* [ ] **Q1 — Store dates how?**\n  * suggestion: ISO dates\n  * options: ISO dates | Inline tags | Git history\n  * answer:\n",
      },
      { mode: "plan" },
    );
    render(App);
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(2));
    await userEvent.keyboard("j{Enter}");
    const box = await screen.findByRole("textbox", { name: "Answer Q1" });
    expect(box).toHaveFocus();

    await userEvent.keyboard("2");
    expect(box).toHaveValue("Inline tags");
    // Once there is text, digits are typed.
    await userEvent.keyboard("3");
    expect(box).toHaveValue("Inline tags3");
    await userEvent.keyboard("{Escape}3");
    expect(screen.getByRole("textbox", { name: "Answer Q1" })).toHaveValue("Git history");
    expect(screen.getByRole("textbox", { name: "Answer Q1" })).toHaveFocus();
    expect(backend.of("answer_grill")).toEqual([]);
  });

  it("<c-s> saves the answer through answer_grill and moves on; <c-y> accepts a suggestion; answering the last offers Send answers", async () => {
    const { backend } = await openSplit();

    await userEvent.type(screen.getByRole("textbox", { name: "Answer Q2" }), "ISO, always");
    await userEvent.keyboard("{Control>}s{/Control}");

    const q3 = await screen.findByRole("textbox", { name: "Answer Q3" });
    expect(q3).toHaveFocus();
    await waitFor(() => expect(within(screen.getByRole("region", { name: "Grill answers" })).getByTestId("grill-counts")).toHaveTextContent("2 answered · 1 open"));

    await userEvent.keyboard("{Control>}y{/Control}");

    const split = screen.getByRole("region", { name: "Grill answers" });
    await waitFor(() => expect(within(split).getByTestId("grill-notice")).toHaveTextContent("Every question is answered"));
    expect(within(split).getByRole("button", { name: /Send answers/ })).toBeEnabled();
    expect(backend.of("answer_grill").map((c) => [c.args.question, c.args.answer])).toEqual([
      ["Q2", "ISO, always"],
      ["Q3", null],
    ]);
    expect(backend.pages[ROUND]).toContain("* [x] **Q2 — Done dates?**");
    expect(backend.pages[ROUND]).toContain("  * answer: ISO, always");
    expect(backend.pages[ROUND]).toContain("status: answered");
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(titles("Awaiting you")).toEqual(["SPEC-001 — Board"]));
  });

  it("an empty answer isn't saved", async () => {
    const { backend } = await openSplit();

    await userEvent.keyboard("{Control>}s{/Control}");

    expect(screen.getByRole("alert")).toHaveTextContent("Type an answer first");
    expect(backend.of("answer_grill")).toEqual([]);
  });

  it("shares the grill form's keys: <c-c> asks Claude to rephrase, gn copies next, o reopens a ticked question", async () => {
    const { backend, split } = await openSplit();

    await userEvent.keyboard("{Control>}c{/Control}");
    await waitFor(() => expect(within(split).getByTestId("rephrase-requested")).toBeInTheDocument());
    expect(backend.of("rephrase_grill").map((c) => [c.args.path, c.args.question])).toEqual([[ROUND, "Q2"]]);
    expect(backend.pages[ROUND]).toContain("* [ ] **Q2 — Done dates?**");

    await userEvent.keyboard("{Escape}gn");
    await waitFor(() =>
      expect(backend.system.clipboard).toMatch(/^\/sw:grill "slate:\/\/notes\/page\/[0-9a-z]{8}"$/),
    );
    expect(within(split).getByTestId("grill-notice")).toHaveTextContent("Copied: /sw:grill");

    await userEvent.keyboard("[[q");
    expect(split).toHaveTextContent("Q1 of 3");
    await userEvent.keyboard("o");
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Answer Q1" })).toHaveFocus());
    expect(backend.of("reopen_grill").map((c) => c.args.question)).toEqual(["Q1"]);
    await waitFor(() => expect(within(split).getByTestId("grill-counts")).toHaveTextContent("0 answered · 3 open"));
  });

  it("<esc> leaves the answer line; ]q and [q move between questions; <esc> again goes back to the Board", async () => {
    const { split } = await openSplit();

    await userEvent.keyboard("{Escape}");
    expect(split).toHaveFocus();
    await userEvent.keyboard("]q");
    expect(split).toHaveTextContent("Q3 of 3");
    await userEvent.keyboard("]q");
    expect(split).toHaveTextContent("Q1 of 3");
    expect(split).toHaveTextContent("Suggestion accepted");
    await userEvent.keyboard("[[q[[q");
    expect(split).toHaveTextContent("Q2 of 3");
    await userEvent.keyboard("i");
    expect(screen.getByRole("textbox", { name: "Answer Q2" })).toHaveFocus();

    await userEvent.keyboard("{Escape}{Escape}");
    expect(screen.queryByRole("region", { name: "Grill answers" })).toBeNull();
    // Back on the Board, keys move cards again.
    expect(await screen.findByRole("list", { name: "Awaiting you" })).toBeInTheDocument();
    await userEvent.keyboard("k");
    expect(selectedTitle()).toBe("SPEC-001 — Board");
  });
});
