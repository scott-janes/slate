// BOARD: the plans sidebar (plans, grill rounds, tickets; add, cycle state,
// rename, delete) and its live updates.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { PLAN, ROUND, TICKET, pages, appMode, board, editorView, openFilters } from "./Plan.fixture";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

describe("the plans sidebar", () => {
  it("shows each plan with its plan.md, grill rounds with open counts, and tickets with their state", async () => {
    await board();
    const sidebar = screen.getByRole("complementary", { name: "Sidebar" });

    const plans = await within(sidebar).findByRole("list", { name: "Plans" });
    await waitFor(() => expect(within(plans).getByRole("button", { name: /v1/ })).toBeInTheDocument());
    const rows = within(plans)
      .getAllByRole("listitem")
      .map((li) => li.textContent?.replace(/\s+/g, " ").trim());
    expect(rows).toEqual(["v1 Doing", "plan.md", "grill rounds", "round-02 2 open", "tickets", "TICK-001 Doing"]);
    expect(within(plans).getByRole("button", { name: /v1/ })).toHaveAttribute("aria-expanded", "true");
  });

  it("lists the plans still on the Board; one done before this week waits, folded, under Older plans", async () => {
    const OLD = "Projects/slate/plans/2026-11-02-old/plan.md";
    const backend = fakeBackend({ ...pages(), [OLD]: "---\ntype: plan\nstatus: done\ndone: 2026-11-20\n---\n# Old\n" }, { mode: "plan" });
    render(App);
    const sidebar = screen.getByRole("complementary", { name: "Sidebar" });
    const plans = await within(sidebar).findByRole("list", { name: "Plans" });
    const older = await within(plans).findByRole("button", { name: "Older plans (1)" });
    expect(older).toHaveAttribute("aria-expanded", "false");
    expect(within(plans).queryByRole("button", { name: /2026-11-02-old/ })).toBeNull();
    expect(within(plans).getByRole("button", { name: /v1/ })).toBeInTheDocument();
    expect(backend.of("plans").at(-1)?.args).toMatchObject({ done: "this-week" });

    await userEvent.click(older);
    expect(within(plans).getByRole("button", { name: /2026-11-02-old/ })).toBeInTheDocument();
  });

  it("follows the Board's Done window: with All, a plan done long ago is back in the list", async () => {
    const OLD = "Projects/slate/plans/2026-11-02-old/plan.md";
    const backend = fakeBackend({ ...pages(), [OLD]: "---\ntype: plan\nstatus: done\ndone: 2026-11-20\n---\n# Old\n" }, { mode: "plan" });
    render(App);
    const sidebar = screen.getByRole("complementary", { name: "Sidebar" });
    const plans = await within(sidebar).findByRole("list", { name: "Plans" });
    await within(plans).findByRole("button", { name: "Older plans (1)" });

    await openFilters();
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Done" }), "all");

    await waitFor(() => expect(within(plans).getByRole("button", { name: /2026-11-02-old/ })).toBeInTheDocument());
    expect(within(plans).queryByRole("button", { name: /Older plans/ })).toBeNull();
    expect(backend.of("plans").at(-1)?.args).toMatchObject({ done: "all" });
  });

  it("opens a Page in WRITE from the tree; <C-o> comes back to BOARD", async () => {
    await board();
    const sidebar = screen.getByRole("complementary", { name: "Sidebar" });
    const round = await within(sidebar).findByRole("button", { name: /round-02/ });

    await userEvent.click(round);

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(pages()[ROUND]));
    editorView().focus();
    await userEvent.keyboard("{Control>}o{/Control}");
    expect(appMode()).toHaveTextContent("BOARD");
  });

  /** The plans sidebar with the row matching `name` focused. */
  async function onRow(name: RegExp) {
    const sidebar = screen.getByRole("complementary", { name: "Sidebar" });
    const row = await within(sidebar).findByRole("button", { name });
    row.focus();
    return sidebar;
  }
  const treeRows = (sidebar: HTMLElement) =>
    within(within(sidebar).getByRole("list", { name: "Plans" }))
      .getAllByRole("listitem")
      .map((li) => li.textContent?.replace(/\s+/g, " ").trim());

  it("a adds a ticket to the focused row's plan, from the Ticket template, and focuses it", async () => {
    const backend = await board();
    const sidebar = await onRow(/round-02/);

    await userEvent.keyboard("a");
    await userEvent.type(within(sidebar).getByRole("textbox", { name: "New ticket" }), "Wire the menu{Enter}");

    const path = "Projects/slate/plans/v1/tickets/TICK-002-wire-the-menu.md";
    expect(backend.of("add_ticket").map((c) => c.args)).toEqual([{ space: "notes", plan: "Projects/slate/plans/v1", title: "Wire the menu" }]);
    await waitFor(() => expect(treeRows(sidebar)).toContain("TICK-002 To do"));
    expect(document.activeElement).toHaveAttribute("data-path", path);
  });

  it("g adds the plan's next grill round", async () => {
    const backend = await board();
    const sidebar = await onRow(/v1/);

    await userEvent.keyboard("g");

    await waitFor(() => expect(treeRows(sidebar)).toContain("round-03 1 open"));
    expect(backend.of("add_grill_round").map((c) => c.args)).toEqual([{ space: "notes", plan: "Projects/slate/plans/v1" }]);
  });

  it("s cycles the status of the plan or ticket under the cursor", async () => {
    const backend = await board();
    const sidebar = await onRow(/^v1/);

    await userEvent.keyboard("s");
    await waitFor(() => expect(treeRows(sidebar)[0]).toBe("v1 Blocked"));
    (await within(sidebar).findByRole("button", { name: /TICK-001/ })).focus();
    await userEvent.keyboard("s");
    await waitFor(() => expect(treeRows(sidebar)).toContain("TICK-001 Awaiting you"));
    (await within(sidebar).findByRole("button", { name: /round-02/ })).focus();
    await userEvent.keyboard("s");

    expect(await screen.findByRole("alert")).toHaveTextContent("isn't a plan or a ticket");
    expect(backend.of("cycle_state").map((c) => c.args.path)).toEqual([PLAN, TICKET, ROUND]);
  });

  it("r renames the Page under the cursor in its folder; d trashes it once confirmed", async () => {
    const backend = await board();
    const sidebar = await onRow(/TICK-001/);

    await userEvent.keyboard("r");
    const name = within(sidebar).getByRole("textbox", { name: "Rename" });
    expect(name).toHaveValue("TICK-001");
    await userEvent.clear(name);
    await userEvent.type(name, "TICK-001-board{Enter}");
    await waitFor(() =>
      expect(backend.of("move_page").map((c) => c.args)).toEqual([
        { space: "notes", from: TICKET, to: "Projects/slate/plans/v1/tickets/TICK-001-board.md" },
      ]),
    );

    (await within(sidebar).findByRole("button", { name: /round-02/ })).focus();
    await userEvent.keyboard("d");
    expect(within(sidebar).getByRole("alertdialog", { name: "Delete Page" })).toHaveTextContent(`Delete ${ROUND}?`);
    await userEvent.keyboard("n");
    expect(backend.of("delete_page")).toEqual([]);
    (await within(sidebar).findByRole("button", { name: /round-02/ })).focus();
    await userEvent.keyboard("dy");
    await waitFor(() => expect(backend.of("delete_page").map((c) => c.args)).toEqual([{ space: "notes", path: ROUND }]));
    await waitFor(() => expect(treeRows(sidebar).join()).not.toContain("round-02"));
  });

  it("names the plan keys in the footer", async () => {
    await board();

    const footer = screen.getByRole("note", { name: "Sidebar keys" });
    for (const k of ["a ticket", "g round", "s status", "? more"]) expect(footer).toHaveTextContent(k);
  });

  it("follows the watcher: a new grill round shows up", async () => {
    const backend = await board();
    const sidebar = screen.getByRole("complementary", { name: "Sidebar" });
    await within(sidebar).findByRole("button", { name: /round-02/ });

    await backend.outside({
      "Projects/slate/plans/v1/grill/round-03.md": "---\ntype: grill-round\n---\n# Round 3\n\n* [ ] **Q1 — More?**\n",
    });

    expect(await within(sidebar).findByRole("button", { name: /round-03 1 open/ })).toBeInTheDocument();
  });
});
