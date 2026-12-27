// The next step as a labelled button wherever a Page card or row shows:
// every Board card whose next step is the agent's ("Write spec", "Build
// TICK-021"), without hover or selection, doing what the card menu's Run
// (r) does; TODAY's Doing rows (R); the plan tree's row menu (R).
// Each is in the action registry. Runs are faked at `invoke`.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PLAN = "plans/v1/plan.md";
const SMALL = "plans/small/plan.md";
const TICKET = "plans/v1/tickets/TICK-021-board.md";

const pages = (): Record<string, string> => ({
  [PLAN]: "---\ntype: plan\nstate: grilled\n---\n# Plan v1\n",
  [SMALL]: "---\ntype: plan\nstate: grilled\nsize: small\n---\n# Small fix\n",
  "plans/v2/plan.md": "---\ntype: plan\nstate: grilled\n---\n# Plan v2\n",
  [TICKET]: "---\ntype: ticket\nid: TICK-021\nstate: doing\n---\n# Board\n",
  "plans/v1/tickets/TICK-022-review.md": "---\ntype: ticket\nid: TICK-022\nstatus: awaiting-you\n---\n# Review me\n",
});

const cardOf = (title: string) =>
  Array.from(document.querySelectorAll<HTMLElement>("[data-card]")).find((c) => c.querySelector("[data-card-title]")?.textContent?.trim() === title);
const runOf = (title: string) => cardOf(title)?.parentElement?.querySelector<HTMLButtonElement>("[data-testid=card-run]") ?? null;

describe("the Board's next-step buttons", () => {
  it("label every agent's card with its step, with nothing selected; Awaiting you keeps its action", async () => {
    fakeBackend(pages(), { mode: "plan" });
    render(App);
    await waitFor(() => expect(runOf("Board")).toBeTruthy());

    expect(runOf("Board")).toHaveTextContent("Build TICK-021");
    expect(runOf("Plan v2")).toHaveTextContent("Write spec");
    expect(runOf("Plan v1"), "grilled, but it has tickets: the folder outranks the stage").toHaveTextContent(/^Build$/);
    expect(runOf("Small fix"), "size: small builds from Decisions").toHaveTextContent("Build");
    expect(runOf("Small fix")).not.toHaveTextContent("spec");
    expect(runOf("Review me")).toBeNull();
    expect(runOf("Board")).toHaveAttribute("data-action", "card-menu.run card.run");
    expect(document.querySelector("[aria-current=true] [data-testid=card-run]")).toBeNull();
  });

  it("a plan card's Build names the lowest-numbered ready ticket, whatever its priority", async () => {
    fakeBackend(
      {
        ...pages(),
        "plans/v2/tickets/TICK-033-later.md": "---\ntype: ticket\nstatus: todo\npriority: 1\n---\n# Later\n",
        "plans/v2/tickets/TICK-031-first.md": "---\ntype: ticket\nstatus: todo\n---\n# First\n",
      },
      { mode: "plan" },
    );
    render(App);
    await waitFor(() => expect(runOf("Plan v2")).toBeTruthy());

    expect(runOf("Plan v2")).toHaveTextContent(/^Build TICK-031$/);
    expect(runOf("Plan v2")).toHaveAccessibleName("Run: Build TICK-031");
  });

  it("runs what the card menu's r runs", async () => {
    const backend = fakeBackend(pages(), { mode: "plan" });
    render(App);
    await waitFor(() => expect(runOf("Small fix")).toBeTruthy());

    await userEvent.click(runOf("Small fix")!);
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    await userEvent.pointer({ keys: "[MouseRight]", target: cardOf("Small fix")! });
    await screen.findByRole("menu", { name: "Card menu: Small fix" });
    await userEvent.keyboard("r");

    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(2));
    expect(backend.of("agent_run").map((c) => c.args.path)).toEqual([SMALL, SMALL]);
  });
});

describe("TODAY's Doing rows", () => {
  it("have the next step's button, and R runs it on the row under the cursor", async () => {
    const backend = fakeBackend(pages(), { mode: "today" });
    render(App);
    const inProgress = await screen.findByRole("list", { name: "Doing" });
    const button = await within(inProgress).findByRole("button", { name: "Run: Build TICK-021" });
    expect(button).toHaveAttribute("data-action", "today.run");
    expect(within(screen.getByRole("list", { name: "Awaiting you" })).queryByRole("button", { name: /^Run:/ })).toBeNull();

    await userEvent.click(button);
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("agent_run")[0].args).toMatchObject({ path: TICKET });

    await userEvent.keyboard("R");
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(2));
  });

  it("is disabled with the tooltip when no agent is set up", async () => {
    fakeBackend(pages(), { mode: "today", agentPaths: {} });
    render(App);
    const inProgress = await screen.findByRole("list", { name: "Doing" });
    const button = await within(inProgress).findByRole("button", { name: "Run: Build TICK-021" });

    await waitFor(() => expect(button).toBeDisabled());
    expect(button).toHaveAttribute("title", "Set up in Settings → Agents");
  });
});

describe("the plan tree's row menu", () => {
  it("has Run next step (R), which runs the row's plan or Page", async () => {
    const backend = fakeBackend(pages(), { mode: "plan" });
    render(App);
    const sidebar = screen.getByRole("complementary", { name: "Sidebar" });
    const row = await within(sidebar).findByRole("button", { name: /^small/ });

    await userEvent.pointer({ keys: "[MouseRight]", target: row });
    const menu = await screen.findByRole("menu");
    await userEvent.click(within(menu).getByRole("menuitem", { name: /Run next step/ }));

    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("agent_run")[0].args).toMatchObject({ path: SMALL });

    (await within(sidebar).findByRole("button", { name: /TICK-021/ })).focus();
    await userEvent.keyboard("R");
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(2));
    expect(backend.of("agent_run")[1].args).toMatchObject({ path: TICKET });
  });
});
