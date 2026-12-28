// BOARD: running from the keyboard. R on a selected card runs its next step
// (as its run icon does); SPC a a, ⌘↵, SPC a s and the palette's Run in
// BOARD run the selected card (or ticket row), not the Page last open in WRITE. While a plan's ticket row is selected, the
// card keys that aren't row keys leave the plan alone.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { card, selectedTitle } from "./Plan.fixture";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const V2 = "Projects/slate/plans/v2";
const PLAN = `${V2}/plan.md`;
const T10 = `${V2}/tickets/TICK-010-parse.md`;
const T12 = `${V2}/tickets/TICK-012-export.md`;
const PLAIN = "notes/plain.md";

const pages = (): Record<string, string> => ({
  [PLAN]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# CSV import\n",
  [T10]: "---\ntype: ticket\nid: TICK-010\nstatus: doing\n---\n# TICK-010: Parse the rows\n",
  [T12]: "---\ntype: ticket\nid: TICK-012\nstatus: todo\n---\n# TICK-012: Export\n",
  [PLAIN]: "---\ntype: ticket\nid: TICK-099\nstatus: todo\n---\n# Plain\n",
});

/** The Board with the plan card selected (Awaiting you, To do, then Doing). */
async function planSelected(options: Parameters<typeof fakeBackend>[1] = {}) {
  const backend = fakeBackend(pages(), { mode: "plan", ...options });
  render(App);
  await waitFor(() => expect(card("CSV import")).toBeTruthy());
  await userEvent.keyboard("ll");
  expect(selectedTitle()).toBe("CSV import");
  return backend;
}

const hints = () => screen.getByRole("note", { name: "Card keys" }).textContent;

describe("running from the Board's keys", () => {
  it("R on a selected card runs its next step, as its run icon does", async () => {
    const backend = await planSelected();

    expect(hints()).toContain("R run");
    await userEvent.keyboard("R");

    await waitFor(() => expect(backend.of("agent_run").map((c) => c.args.path)).toEqual([PLAN]));
  });

  it("a draft plan's card offers ▶ Grill beside Review plan; its button and R both start the grill", async () => {
    const DRAFT = "Projects/slate/plans/v3/plan.md";
    const backend = fakeBackend(
      { ...pages(), [DRAFT]: "---\ntype: plan\nstatus: awaiting-you\nstage: draft\n---\n# Slate improvements\n" },
      { mode: "plan" },
    );
    render(App);
    await waitFor(() => expect(card("Slate improvements")).toBeTruthy());
    const draft = card("Slate improvements")!.closest("li")!;
    expect(draft).toHaveTextContent("Review plan");
    const run = within(draft).getByTestId("card-run");
    expect(run).toHaveAccessibleName("Run: Grill");
    expect(run).toHaveAttribute("title", expect.stringContaining("(R)"));

    await userEvent.click(run);
    await waitFor(() => expect(backend.of("agent_run").map((c) => c.args.path)).toEqual([DRAFT]));
    expect(selectedTitle()).toBe("Slate improvements");
    await userEvent.keyboard("R");
    await waitFor(() => expect(backend.of("agent_run").map((c) => c.args.path)).toEqual([DRAFT, DRAFT]));
  });

  it("SPC a a and ⌘↵ run the selected card, not the Page last open in WRITE", async () => {
    const backend = await planSelected({ page: PLAIN });

    await userEvent.keyboard(" aa");
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    await userEvent.keyboard("{Meta>}{Enter}{/Meta}");
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(2));

    expect(backend.of("agent_run").map((c) => c.args.path)).toEqual([PLAN, PLAN]);
  });

  it("with a ticket row selected, R builds the row and SPC a a does too", async () => {
    const backend = await planSelected({ page: PLAIN });
    await userEvent.keyboard("lj");

    await userEvent.keyboard(" aa");

    await waitFor(() => expect(backend.of("agent_run").map((c) => c.args.path)).toEqual([T10]));
  });
});

describe("SPC a s and the palette's Run in BOARD", () => {
  it("SPC a s runs the selected card with the picked agent, not the Page last open in WRITE", async () => {
    const backend = await planSelected({ page: PLAIN });

    await userEvent.keyboard(" as");
    const picker = await screen.findByRole("dialog", { name: "Run with" });
    await userEvent.click(within(picker).getByText("OpenCode"));

    await waitFor(() => expect(backend.of("agent_run").map((c) => [c.args.path, c.args.agent])).toEqual([[PLAN, "opencode"]]));
  });

  it("with a ticket row selected, SPC a s builds the row's ticket", async () => {
    const backend = await planSelected({ page: PLAIN });
    await userEvent.keyboard("lj");

    await userEvent.keyboard(" as");
    const picker = await screen.findByRole("dialog", { name: "Run with" });
    await userEvent.click(within(picker).getByText("Claude Code"));

    await waitFor(() => expect(backend.of("agent_run").map((c) => [c.args.path, c.args.agent])).toEqual([[T10, "claude"]]));
  });

  it("the palette's Run names the selected card's step and runs that card", async () => {
    const backend = await planSelected({ page: PLAIN });
    // Its ticket row selected: the label names the row's ticket.
    await userEvent.keyboard("lj");

    await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");
    const palette = await screen.findByRole("dialog", { name: "Commands" });
    const run = await waitFor(() =>
      within(palette)
        .getAllByRole("option")
        .find((o) => o.querySelector("[data-testid=result-text]")?.textContent?.startsWith("Run ▸"))!,
    );
    expect(run.querySelector("[data-testid=result-text]")).toHaveTextContent(/^Run ▸ Build TICK-010$/);
    await userEvent.click(run);

    await waitFor(() => expect(backend.of("agent_run").map((c) => c.args.path)).toEqual([T10]));
  });
});

describe("the palette's Run and SPC a a in BOARD, edge cases", () => {
  it("with nothing selected offers no Run", async () => {
    fakeBackend({ "plans/v3/plan.md": "---\ntype: plan\nstatus: todo\nstage: grilled\n---\n# Search\n" }, { mode: "plan" });
    render(App);
    await waitFor(() => expect(card("Search")).toBeTruthy());
    const runLabel = async () => {
      await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");
      const palette = await screen.findByRole("dialog", { name: "Commands" });
      const texts = await waitFor(() => within(palette).getAllByRole("option").map((o) => o.querySelector("[data-testid=result-text]")?.textContent ?? ""));
      await userEvent.keyboard("{Escape}");
      return texts.find((t) => t.startsWith("Run ▸")) ?? null;
    };

    // Awaiting you is empty: nothing is selected yet.
    expect(selectedTitle()).toBeUndefined();
    expect(await runLabel()).toBeNull();
  });

  it("names the card when its step doesn't say which", async () => {
    fakeBackend({ "plans/v3/plan.md": "---\ntype: plan\nstatus: todo\nstage: grilled\n---\n# Search\n" }, { mode: "plan" });
    render(App);
    await waitFor(() => expect(card("Search")).toBeTruthy());
    await userEvent.keyboard("l");
    expect(selectedTitle()).toBe("Search");

    await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");
    const palette = await screen.findByRole("dialog", { name: "Commands" });
    const texts = await waitFor(() => within(palette).getAllByRole("option").map((o) => o.querySelector("[data-testid=result-text]")?.textContent ?? ""));
    expect(texts).toContain("Run ▸ Write spec · Search");
  });

  it("with no agent set up, SPC a a says so; a picked one still runs", async () => {
    const backend = await planSelected({ agentPaths: { opencode: "/c/opencode" } });

    await userEvent.keyboard(" aa");
    expect(await screen.findByText(/No agent to run/)).toBeTruthy();
    expect(backend.of("agent_run")).toHaveLength(0);

    await userEvent.keyboard(" as");
    const picker = await screen.findByRole("dialog", { name: "Run with" });
    await userEvent.click(within(picker).getByText("OpenCode"));
    await waitFor(() => expect(backend.of("agent_run").map((c) => [c.args.path, c.args.agent])).toEqual([[PLAN, "opencode"]]));
  });
});

describe("a selected ticket row", () => {
  it.each(["x", ">", "m", "p", "."])("%s never acts on the plan: fold first (h)", async (key) => {
    const backend = await planSelected();
    await userEvent.keyboard("lj");

    await userEvent.keyboard(key);
    await userEvent.keyboard("l1");

    expect(backend.of("set_page")).toEqual([]);
    expect(screen.queryByRole("menu")).toBeNull();
    expect(await screen.findByText(/fold first \(h\)/)).toBeTruthy();
  });
});
