// TODAY's sections and the first plan flow (TICK-007): Awaiting you and
// Doing / Blocked as titled sections, two-line titles, no Harpoon card
// without pins; "▶ Plan it" on a todo, and P's toast with Open plan, which
// lands in the new plan typing under `## Problem`.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const notes = (): Record<string, string> => ({
  "plans/v1/work.md": "# Plan\n\n* [ ] Review the spec [status: awaiting-you]\n* [ ] Build it [status: in-progress]\n",
  "inbox/later.md": "* [ ] Renew the cert, a task with a long title that goes on past one line [status: blocked]\n",
  "todo.md": "# Todo\n\n* [ ] Book dentist\n* [ ] Draft slate modes\n",
});

async function start(options: Parameters<typeof fakeBackend>[1] = {}) {
  const backend = fakeBackend(notes(), { mode: "today", ...options });
  render(App);
  await screen.findByText("Review the spec");
  return backend;
}

const todoRow = (title: string) => within(screen.getByRole("region", { name: "Todos" })).getByText(title).closest("li")!;

describe("TODAY's sections", () => {
  it("shows Awaiting you and Doing / Blocked as two titled sections, each grouped by Space", async () => {
    await start();

    const awaiting = screen.getByRole("region", { name: "Awaiting you" });
    const active = screen.getByRole("region", { name: "Doing / Blocked" });
    expect(within(awaiting).getByRole("heading", { level: 2 })).toHaveTextContent(/^Awaiting you/);
    expect(within(active).getByRole("heading", { level: 2 })).toHaveTextContent(/^Doing \/ Blocked/);
    expect(within(awaiting).getByText("Review the spec")).toBeInTheDocument();
    expect(within(awaiting).queryByText("Build it")).toBeNull();
    const here = within(active).getByRole("region", { name: "notes" });
    expect(within(within(here).getByRole("list", { name: "Doing" })).getByText("Build it")).toBeInTheDocument();
    expect(within(within(here).getByRole("list", { name: "Blocked" })).getByText(/Renew the cert/)).toBeInTheDocument();
  });

  it("lets a title take two lines before it is cut", async () => {
    await start();

    const title = screen.getByText(/Renew the cert/);
    expect(title).toHaveClass("line-clamp-2");
    expect(title).not.toHaveClass("truncate");
  });

  it("shows no Harpoon card without pins, and the card once something is pinned", async () => {
    await start();
    expect(screen.queryByRole("region", { name: "Harpoon" })).toBeNull();
  });

  it("shows the Harpoon card with its pins", async () => {
    await start({ pins: { notes: ["todo.md"] } });
    expect(within(screen.getByRole("region", { name: "Harpoon" })).getByText("todo.md")).toBeInTheDocument();
  });
});

describe("the first plan flow", () => {
  it("a todo row has ▶ Plan it, which does what P does", async () => {
    const backend = await start();

    await userEvent.click(within(todoRow("Draft slate modes")).getByRole("button", { name: "Plan it: Draft slate modes" }));

    await waitFor(() => expect(backend.of("make_plan").map((c) => c.args.id)).toEqual(["todo.md:4:* [ ] Draft slate modes"]));
  });

  it("P says so in a toast with Open plan, and Awaiting you shows the new plan at once", async () => {
    const backend = await start();
    const reads = backend.of("today").length;

    await userEvent.keyboard("jP");

    const toast = await screen.findByRole("status", { name: "Notice" });
    expect(toast).toHaveTextContent("Made the plan inbox/Draft slate modes.md");
    expect(within(toast).getByRole("button", { name: "Open plan" })).toBeInTheDocument();
    // Not said a second time on the page itself.
    expect(within(screen.getByTestId("today-header").parentElement!).queryByText(/Made the plan/, { selector: "p" })).toBeNull();
    await waitFor(() => expect(backend.of("today").length).toBeGreaterThan(reads));
  });

  it("Open plan opens the plan in WRITE, typing under ## Problem", async () => {
    await start();
    await userEvent.keyboard("jP");
    const toast = await screen.findByRole("status", { name: "Notice" });

    await userEvent.click(within(toast).getByRole("button", { name: "Open plan" }));

    await waitFor(() => expect(screen.getByTestId("status-app-mode")).toHaveTextContent("WRITE"));
    await waitFor(() => expect(screen.getByTestId("status-mode")).toHaveTextContent("INSERT"));
    await userEvent.keyboard("Why: modes confuse people");
    await waitFor(() => expect(document.querySelector(".cm-content")!.textContent).toContain("## ProblemWhy: modes confuse people## Decisions"));
  });
});

describe("the first plan flow on the Board", () => {
  it("a todo card in the Personal view has ▶ Plan it; it and P say so in a toast with Open plan", async () => {
    const backend = fakeBackend(notes(), { mode: "plan" });
    render(App);
    await screen.findByRole("region", { name: "Awaiting you" });
    await userEvent.keyboard("v");

    const plan = await screen.findByRole("button", { name: "Plan it: Draft slate modes" });
    await userEvent.click(plan);

    await waitFor(() => expect(backend.of("make_plan").map((c) => c.args.id)).toEqual(["todo.md:4:* [ ] Draft slate modes"]));
    const toast = await screen.findByRole("status", { name: "Notice" });
    expect(toast).toHaveTextContent("Made the plan inbox/Draft slate modes.md");
    expect(within(toast).getByRole("button", { name: "Open plan" })).toBeInTheDocument();
  });
});
