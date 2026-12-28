// Every pill says what it is (TICK-015): each pill, chip, badge and step
// button on the Board, in TODAY and in WRITE's header has a tooltip, and
// the Grill step's reads "Grill me about this: …", naming no agent.
// `invoke` is faked.
import { render, waitFor } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const GRILL_TIP = "Grill me about this: questions about the plan, one round at a time";

const pages = (): Record<string, string> => ({
  "plans/v1/plan.md": "---\ntype: plan\nstatus: doing\nstage: grilling\npriority: 1\n---\n# Plan v1\n",
  "plans/v2/plan.md": "---\ntype: plan\nstage: grilled\n---\n# Plan v2\n",
  "plans/v2/tickets/TICK-021-board.md": "---\ntype: ticket\nid: TICK-021\nstatus: blocked\nblocked_reason: waiting on design\n---\n# Board\n",
  "plans/v2/tickets/TICK-022-review.md": "---\ntype: ticket\nid: TICK-022\nstatus: awaiting-you\n---\n# Review me\n",
  "inbox/idea.md": "---\nstatus: todo\n---\n# Idea\n",
  "todo.md": "# Todo\n\n- [ ] Call the bank [status: in-progress] [priority: 1]\n",
});

/** The pills, chips, badges and step buttons inside `root` that have no tooltip of their own. */
function untitled(root: ParentNode): string[] {
  return Array.from(root.querySelectorAll<HTMLElement>(
    ".pill, .chip, .badge, .count, [data-testid=board-count], [data-testid=card-run], [data-action='today.run'], [data-action=agent-run]",
  ))
    .filter((el) => !el.title && !el.querySelector("[title]"))
    .map((el) => el.outerHTML.slice(0, 120));
}

const cardOf = (title: string) =>
  Array.from(document.querySelectorAll<HTMLElement>("[data-card]")).find((c) => c.querySelector("[data-card-title]")?.textContent?.trim() === title);

describe("tooltips on every pill", () => {
  it("on the Board; the Grill step's names no agent", async () => {
    fakeBackend(pages(), { mode: "plan" });
    render(App);
    await waitFor(() => expect(cardOf("Plan v1")).toBeTruthy());

    const grill = cardOf("Plan v1")!.parentElement!.querySelector<HTMLElement>("[data-testid=card-run]")!;
    expect(grill).toHaveTextContent("Grill");
    expect(grill.title).toBe(`${GRILL_TIP} (R)`);
    expect(untitled(document.querySelector("[data-testid=board]") ?? document.body)).toEqual([]);
  });

  it("in TODAY", async () => {
    fakeBackend(pages(), { mode: "today" });
    render(App);
    const today = await waitFor(() => {
      const found = document.querySelector<HTMLElement>('[aria-label="Today\'s todos"]');
      if (!found) throw new Error("no TODAY yet");
      return found.closest("main") ?? document.body;
    });
    await waitFor(() => expect(today.querySelector(".chip")).toBeTruthy());

    expect(untitled(today)).toEqual([]);
    // Plan v1 is Doing and its next step is Grill.
    const run = await waitFor(() => {
      const found = today.querySelector<HTMLElement>("[data-action='today.run']");
      if (!found) throw new Error("no run button yet");
      return found;
    });
    expect(run.title).toBe(`${GRILL_TIP} (R)`);
  });

  it("in WRITE's header", async () => {
    fakeBackend(pages(), { page: "plans/v1/plan.md" });
    render(App);
    const header = await waitFor(() => {
      const found = document.querySelector<HTMLElement>("[data-testid=frontmatter-pills]");
      if (!found?.querySelector("[data-pill]")) throw new Error("no pills yet");
      return found.closest("header") ?? found;
    });

    expect(untitled(header)).toEqual([]);
    // The Run button's tooltip says what Grill does, naming no agent.
    const run = await waitFor(() => {
      const found = header.querySelector<HTMLElement>("[data-action=agent-run]");
      if (!found) throw new Error("no run button yet");
      return found;
    });
    // On its wrapper, as a disabled button shows no tooltip.
    expect(run.parentElement!.title).toBe(`${GRILL_TIP} (SPC a a)`);
  });
});
