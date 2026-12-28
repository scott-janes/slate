// BOARD: the Board rule (work, not files: plans count their tickets,
// Awaiting you's actions, specs, grill rounds, Done) and Board edits to
// the Page open in WRITE.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { SPEC, pages, column, titles, selectedTitle, card, appMode, openFilters, board, editorView } from "./Plan.fixture";
import { type FakeOptions, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

describe("the Board rule", () => {
  const V2 = "Projects/slate/plans/v2";
  const rulePages = (): Record<string, string> => ({
    [`${V2}/plan.md`]: "---\ntype: plan\nstate: active\n---\n# CSV import\n",
    [`${V2}/tickets/TICK-010-parse.md`]: "---\ntype: ticket\nstate: doing\n---\n# TICK-010: Parse\n",
    [`${V2}/tickets/TICK-011-themes.md`]: "---\ntype: ticket\nstate: review\n---\n# TICK-011: Themes\n",
    [`${V2}/tickets/TICK-012-export.md`]: "---\ntype: ticket\nstate: todo\n---\n# TICK-012: Export\n",
    [`${V2}/tickets/TICK-013-done.md`]: "---\ntype: ticket\nstate: done\ndone: 2026-12-22\n---\n# TICK-013: Old\n",
    [`${V2}/grill/round-02.md`]:
      "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Round 2\n\n* [ ] **Q1 — A?**\n  * suggestion: yes\n  * answer:\n* [ ] **Q2 — B?**\n  * answer:\n* [ ] **Q3 — C?**\n  * answer:\n",
    [`${V2}/spec/SPEC-002.md`]: "---\ntype: spec\nstate: draft\n---\n# SPEC-002 — CSV\n\nParse it.\n",
    "inbox/Pricing idea.md": "---\nstatus: todo\n---\n# Pricing idea\n",
    "notes/a.md": "---\nstatus: done\ndone: 2026-12-23\n---\n# A\n",
    "notes/b.md": "---\nstatus: done\ndone: 2026-12-21\n---\n# B\n",
    "notes/c.md": "---\nstatus: done\ndone: 2026-12-16\n---\n# Past the week\n",
    "notes/scratch.md": "# Just a file\n",
  });

  async function ruleBoard(extra: Record<string, string> = {}, options: FakeOptions = {}) {
    const backend = fakeBackend({ ...rulePages(), ...extra }, { mode: "plan", ...options });
    render(App);
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(3));
    return backend;
  }

  it("shows work, not files: a plan counts its tickets, only awaiting, in progress or blocked tickets are their own cards", async () => {
    await ruleBoard();

    expect(titles("Awaiting you")).toEqual(["Grill: CSV import #2", "SPEC-002 — CSV", "TICK-011: Themes"]);
    expect(titles("To do")).toEqual(["Pricing idea"]);
    expect(titles("Doing")).toEqual(["CSV import", "TICK-010: Parse"]);
    expect(document.body).not.toHaveTextContent("TICK-012: Export");
    expect(document.body).not.toHaveTextContent("Just a file");
    const plan = card("CSV import");
    expect(within(plan).getByTestId("progress")).toHaveTextContent("1/4 done");
    expect(plan.querySelector(".meter > i")).toHaveStyle({ width: "25%" });
  });

  it("a round about an Inbox Page (under inbox/grill/<page>/) is its own card in Awaiting you, with its open count", async () => {
    fakeBackend(
      {
        ...rulePages(),
        "inbox/seats.md": "---\ntype: plan\nstage: inbox\n---\n# Seats\n",
        "inbox/grill/seats/round-01.md":
          "---\ntype: grill-round\nstatus: awaiting-you\npage: inbox/seats.md\nskill: triage\n---\n# Seats: round 1\n\n" +
          "* [x] **Q1 — Who pays?**\n  * answer: teams\n* [ ] **Q2 — How much?**\n  * answer:\n* [ ] **Q3 — When?**\n  * answer:\n",
      },
      { mode: "plan" },
    );
    render(App);
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(4));

    expect(titles("Awaiting you")).toContain("Seats: round 1");
    const round = card("Seats: round 1");
    expect(within(round).getByTestId("progress")).toHaveTextContent("2 questions open");
    expect(within(round).getByTestId("action")).toHaveTextContent("Answer 2 questions");
  });

  it("each Awaiting you card shows its one action in plain words", async () => {
    await ruleBoard();

    const actions = Array.from(column("Awaiting you").querySelectorAll("[data-testid=action]")).map((a) => a.textContent?.trim());
    expect(actions).toEqual(["Answer 3 questions", "Approve spec", "Review TICK-011"]);
    expect(card("CSV import").querySelector("[data-testid=action]")).toBeNull();
  });

  it("<cr> or l expands a plan card in place to list its tickets in groups; h folds it; <cr> on a ticket opens it", async () => {
    await ruleBoard();
    await userEvent.keyboard("ll");
    expect(selectedTitle()).toBe("CSV import");
    expect(screen.queryByRole("list", { name: "Tickets of CSV import" })).toBeNull();

    await userEvent.keyboard("l");
    const list = screen.getByRole("list", { name: "Tickets of CSV import" });
    const rows = Array.from(list.querySelectorAll("[data-row]")).map((r) => [
      r.getAttribute("data-row-label"),
      r.querySelector("[data-testid=ticket-title]")?.textContent,
    ]);
    expect(rows).toEqual([
      ["TICK-010", "Parse"],
      ["TICK-011", "Themes"],
      ["TICK-012", "Export"],
      ["1 done", undefined],
    ]);
    expect(Array.from(list.querySelectorAll("[data-group]")).map((g) => g.textContent)).toEqual(["Doing", "Awaiting you", "Next"]);
    await userEvent.keyboard("h");
    expect(screen.queryByRole("list", { name: "Tickets of CSV import" })).toBeNull();
    expect(selectedTitle()).toBe("CSV import");

    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("list", { name: "Tickets of CSV import" })).toBeInTheDocument();
    await userEvent.keyboard("jjj");
    expect(document.querySelector("[data-ticket][aria-current=true]")).toHaveAttribute("data-ticket", `${V2}/tickets/TICK-012-export.md`);
    expect(screen.getByRole("note", { name: "Card keys" })).toHaveTextContent("R build TICK-012 <cr> open");
    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(rulePages()[`${V2}/tickets/TICK-012-export.md`]));
  });

  it("<cr> on a spec opens it with Approve, which sets status: todo and stage: ready and rolls it up into its plan's card", async () => {
    const backend = await ruleBoard();
    await userEvent.keyboard("j");
    expect(selectedTitle()).toBe("SPEC-002 — CSV");

    await userEvent.keyboard("{Enter}");

    const view = await screen.findByRole("region", { name: "Approve spec" });
    await waitFor(() => expect(within(view).getByTestId("spec-text")).toHaveTextContent("Parse it."));
    await userEvent.keyboard("a");
    // Approved, it rolls up into its plan's card (CSV import, in Doing) instead of a card of its own.
    await waitFor(() => expect(titles("Awaiting you")).not.toContain("SPEC-002 — CSV"));
    expect(titles("To do")).not.toContain("SPEC-002 — CSV");
    expect(backend.of("approve_spec").map((c) => c.args)).toEqual([{ space: "notes", path: `${V2}/spec/SPEC-002.md` }]);
    expect(backend.pages[`${V2}/spec/SPEC-002.md`]).toBe("---\ntype: spec\nstatus: todo\nstage: ready\n---\n# SPEC-002 — CSV\n\nParse it.\n");
  });

  it("<cr> on a grill round answers it full screen; on a ticket in review it opens REVIEW on the ticket", async () => {
    const backend = await ruleBoard({}, { git: { branch: "main", uncommitted: 0, pages: [] } });

    await userEvent.keyboard("{Enter}");
    expect(await screen.findByRole("region", { name: "Grill answers" })).toBeInTheDocument();
    await userEvent.keyboard("{Escape}{Escape}");
    await waitFor(() => expect(screen.queryByRole("region", { name: "Grill answers" })).toBeNull());

    await userEvent.keyboard("jj");
    expect(selectedTitle()).toBe("TICK-011: Themes");
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(appMode()).toHaveTextContent("REVIEW"));
    const review = await screen.findByRole("region", { name: "Review" });
    await waitFor(() => expect(within(review).getByTitle(`${V2}/tickets/TICK-011-themes.md`)).toHaveTextContent("TICK-011-themes.md"));
    expect(backend.of("review_diff").map((c) => c.args.path)).toContain(`${V2}/tickets/TICK-011-themes.md`);
  });

  it("Done shows its count; l into it, or a click on it, shows its cards done this week (since Monday)", async () => {
    await ruleBoard();
    expect(screen.getByTestId("done-count")).toHaveTextContent("2 done this week");
    expect(screen.queryByRole("list", { name: "Done" })).toBeNull();

    // The third l shows CSV import's tickets; the next ones move on.
    await userEvent.keyboard("lllll");
    await waitFor(() => expect(screen.getByRole("list", { name: "Done" })).toBeInTheDocument());
    expect(Array.from(column("Done").querySelectorAll("[data-card-title]")).map((t) => t.textContent)).toEqual(["A", "B"]);
    await userEvent.keyboard("h");
    expect(screen.getByTestId("done-count")).toBeInTheDocument();
    await userEvent.click(screen.getByTestId("done-count"));
    expect(screen.getByRole("list", { name: "Done" })).toBeInTheDocument();
  });

  it("an empty Awaiting you says Nothing waiting on you, and the cursor starts there", async () => {
    fakeBackend({ "notes/x.md": "---\nstatus: todo\n---\n# X\n" }, { mode: "plan" });
    render(App);

    const empty = await screen.findByText("Nothing waiting on you");
    expect(empty.closest("li")).toHaveAttribute("aria-current", "true");
  });

  it("an Unfiled card reads Not in a project · f to file, and the filter explains it", async () => {
    await ruleBoard();

    expect(card("Pricing idea")).toHaveTextContent("No project · f to move");
    expect(within(card("Pricing idea")).getByTestId("unfiled")).toHaveAttribute("title", expect.stringContaining("no project holds"));
    await openFilters();
    expect(screen.getByRole("checkbox", { name: "Only Pages with no project" }).closest("label")).toHaveAttribute(
      "title",
      expect.stringContaining("f on its card moves it"),
    );
  });

  it("Filters holds the view, project, Done window, agent, kind and No project; the header shows none of them", async () => {
    await ruleBoard();

    const popover = document.getElementById("board-filters")!;
    for (const name of ["Project", "Done", "Agent", "Kind"]) expect(popover.contains(screen.getByRole("combobox", { name, hidden: true }))).toBe(true);
    expect(popover.contains(screen.getByRole("group", { name: "Board view", hidden: true }))).toBe(true);
    expect(popover.contains(screen.getByRole("checkbox", { name: "Only Pages with no project", hidden: true }))).toBe(true);
    expect(screen.queryByRole("combobox", { name: "Project" })).toBeNull();
  });
});

describe("Board edits to the Page open in WRITE", () => {
  it("save its unsaved edits first, then show the card's change in the editor in place, keeping the cursor, with no conflict", async () => {
    const backend = fakeBackend(pages(), { mode: "write", page: SPEC });
    render(App);
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(pages()[SPEC]));
    const end = editorView().state.doc.length;
    editorView().dispatch({ changes: { from: end, insert: "\nmy note" }, selection: { anchor: end + 3 } });

    await userEvent.keyboard(" 2");
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(2));
    await userEvent.keyboard("x");

    await waitFor(() => expect(titles("Done")).toContain("SPEC-001 — Board"));
    const ticked = "---\ntype: spec\nstatus: done\nstage: draft\npriority: 1\ndone: 2026-12-24\n---\n# SPEC-001 — Board\n";
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(`${ticked}\nmy note`));
    expect(backend.pages[SPEC]).toBe(`${ticked}\nmy note`);
    const order = backend.calls.map((c) => c.cmd).filter((c) => c === "save_page" || c === "set_page");
    expect(order).toEqual(["save_page", "set_page"]);
    // The cursor stays in "my note", moved along by the longer frontmatter above it.
    expect(editorView().state.selection.main.head).toBe(ticked.length + 3);
    expect(screen.queryByRole("region", { name: "Changed outside slate" })).toBeNull();
    await userEvent.keyboard(" 1");
    expect(screen.getByText("Saved")).toBeInTheDocument();
  });

  it("keep what is typed while the edit is in flight", async () => {
    const backend = fakeBackend({ ...pages(), "todo.md": "* [ ] Book dentist\n" }, { mode: "write", page: "todo.md" });
    render(App);
    await waitFor(() => expect(editorView().state.doc.toString()).toBe("* [ ] Book dentist\n"));
    await userEvent.keyboard(" 2");
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(2));
    await userEvent.keyboard("v");
    await waitFor(() => expect(titles("To do")).toEqual(["Book dentist"]));
    const release = backend.hold("set_task");

    await userEvent.keyboard("x");
    await waitFor(() => expect(backend.of("set_task")).toHaveLength(1));
    editorView().dispatch({ changes: { from: editorView().state.doc.length, insert: "typed\n" } });
    release();

    const want = "* [x] Book dentist [done: 2026-12-24]\ntyped\n";
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(want));
    await waitFor(() => expect(backend.pages["todo.md"]).toBe(want), { timeout: 3000 });
    expect(screen.queryByRole("region", { name: "Changed outside slate" })).toBeNull();
  });
});
