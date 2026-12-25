// TODAY says one thing once: its header's awaiting count is the status
// bar's (this Space's Board), one hint footer shows its keys, and a Doing
// row's title isn't cut for its run button (which says the step only; the
// title has the ticket's id).
import { render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend, spaceInfo } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const TICKET = "plans/v1/tickets/TICK-021-board.md";

const notes = (): Record<string, string> => ({
  "plans/v1/plan.md": "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Plan v1\n",
  [TICKET]: "---\ntype: ticket\nid: TICK-021\nstatus: doing\n---\n# TICK-021 Board filters\n",
  "plans/v1/spec/spec.md": "---\ntype: spec\nstatus: awaiting-you\nstage: draft\n---\n# Spec\n",
  // A task line awaiting you: TODAY lists it, the Board's counts don't.
  "inbox/later.md": "* [ ] Reply to Sam [status: awaiting-you]\n",
  "todo.md": "# Todo\n\n* [ ] Book dentist\n",
});

async function start() {
  fakeBackend(notes(), {
    mode: "today",
    spaces: [spaceInfo("notes", { default: true }), spaceInfo("work")],
    spacePages: { work: { "inbox/dana.md": "* [ ] Answer Dana [status: awaiting-you]\n" } },
  });
  render(App);
  await screen.findByText("Reply to Sam");
}

const bar = () => screen.getByRole("status", { name: "Status bar" });

describe("TODAY's counts and hints", () => {
  it("the header's awaiting count is the status bar's", async () => {
    await start();

    await waitFor(() => expect(within(bar()).getByTestId("status-work")).toHaveTextContent("1 awaiting"));
    expect(screen.getByTestId("today-header")).toHaveTextContent(/done · 1 awaiting you /);
  });

  it("has one hint footer, naming the todo keys too", async () => {
    await start();

    const footers = screen.getAllByRole("note").filter((n) => n.tagName === "FOOTER" && n.classList.contains("hint-footer"));
    expect(footers.map((f) => f.getAttribute("aria-label"))).toEqual(["Start keys"]);
    for (const k of ["a add todo", "x toggle", "T tomorrow", "? more"]) expect(footers[0]).toHaveTextContent(k);
  });

  it("a Doing row's run button says the step only; the title keeps the ticket's id", async () => {
    await start();

    const doing = await screen.findByRole("list", { name: "Doing" });
    const button = await within(doing).findByRole("button", { name: "Run: Build TICK-021" });
    expect(button).toHaveTextContent(/^Build$/);
    expect(within(doing).getByText("TICK-021 Board filters")).toBeInTheDocument();
  });
});
