// BOARD: the Board (one Page card per Page in the Agent view; columns,
// filters, the Done window, chips), moving cards by drag and by keyboard
// (a Page card's frontmatter), priority, ticking, <cr> into WRITE and
// <C-o> back, adding a card, the card menu, and live updates from the
// watcher. Every change goes through the slate-core commands (faked here;
// their effect on files is tested in Rust). The rest of BOARD's tests are
// the other `Plan*.test.ts` files; what they share is `Plan.fixture.ts`.
import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { PLAN, TICKET, SPEC, IDEAS, KEYS, pages, column, titles, selectedTitle, card, appMode, openFilters, board, editorView } from "./Plan.fixture";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

describe("the Board", () => {
  it("shows one Page card per Page in Awaiting you, To do, Doing, Blocked and Done this week, collapsed to its count", async () => {
    const backend = await board();

    const names = Array.from(document.querySelectorAll("section[data-column]")).map((s) => s.getAttribute("data-column"));
    expect(names).toEqual(["awaiting-you", "todo", "doing", "blocked", "done"]);
    expect(screen.getByTestId("done-count")).toHaveTextContent("2 done this week");
    expect(screen.queryByRole("list", { name: "Done" })).toBeNull();
    expect(titles("Awaiting you")).toEqual(["SPEC-001 — Board", "Grill: Plan — v1 #2"]);
    expect(titles("To do")).toEqual(["Ideas"]);
    expect(titles("Doing")).toEqual(["Plan — v1", "TICK-001: Board"]);
    expect(titles("Blocked")).toEqual(["Keymap"]);
    expect(titles("Done")).toEqual(["Release notes", "Monday notes"]);
    expect(screen.getByRole("region", { name: "Done this week" })).toBeInTheDocument();
    // Line Cards (task lines with a status) aren't on the agent Board.
    expect(document.body).not.toHaveTextContent("Wire MCP");
    expect(document.body).not.toHaveTextContent("A line Card");
    // The core orders the columns (tested in Rust); the Board asks for this week's Done cards.
    expect(backend.of("board")[0].args.filter).toEqual({ project: null, agent: null, kind: null, done: "this-week", view: "agent" });
    // Recently modified waits for r: the Board is work, not files.
    expect(screen.queryByRole("list", { name: "Recently modified" })).toBeNull();
  });

  it("a Page card shows its type, project, agent, age and counts that say what they count", async () => {
    await board();

    // The fake's Pages were modified a minute apart, the last (scratch.md) a minute ago.
    // The kind and count in the card's head, then project · agent · age.
    const plan = card("Plan — v1");
    expect(within(plan).getByTestId("kind")).toHaveTextContent("Plan");
    expect(plan).toHaveTextContent("slate · Claude · 11m");
    // A plan counts its tickets; a grill round its open questions; any other Page its criteria.
    expect(within(plan).getByTestId("progress")).toHaveTextContent("0/1 done");
    expect(within(card("Ideas")).getByTestId("progress")).toHaveTextContent("1/3 criteria");
    expect(within(card("Grill: Plan — v1 #2")).getByTestId("progress")).toHaveTextContent("2 questions open");
    expect(card("Keymap")).toHaveTextContent("Scott");
    // A ticket card on the Board names its plan.
    expect(within(card("TICK-001: Board")).getByTestId("plan-title")).toHaveTextContent("Plan — v1");
    // No bare "n/m open" anywhere.
    for (const p of screen.getAllByTestId("progress")) expect(p.textContent).not.toMatch(/\d+\/\d+\s*(open)?\s*$/);
  });

  it("says only what the column doesn't: its priority as a small mark in the card's head, the stage and the action as quiet badges", async () => {
    await board();

    titles("Done");
    expect(card("Release notes").querySelectorAll(".pill")).toHaveLength(0);
    const spec = card("SPEC-001 — Board");
    // Its old `state: draft` reads as `stage: draft`: a badge, never its column.
    expect(within(spec).getByTestId("stage")).toHaveTextContent("draft");
    const mark = spec.querySelector("[data-key=priority]")!;
    expect(mark).toHaveClass("priority-mark");
    expect(mark).toHaveTextContent("P1");
    expect(mark.closest("[data-testid=kind]")).not.toBeNull();
    expect(within(spec).getByTestId("kind")).toHaveTextContent("Spec");
    // The action is a badge beside the stage, not a row of its own.
    expect(within(spec).getByTestId("action")).toHaveTextContent("Approve spec");
    expect(within(spec).getByTestId("action").parentElement).toBe(within(spec).getByTestId("stage").parentElement);
    expect(spec.querySelector(".card-action")).toBeNull();
    // Ideas is P2: a quieter mark of the same kind (P1–P3 all show).
    expect(card("Ideas").querySelector("[data-key=priority]")).toHaveTextContent("P2");
    expect(within(card("Ideas")).queryByTestId("stage")).toBeNull();
  });

  it("the Done filter is This week by default, then Last week or All (undated Pages only there), newest first", async () => {
    const backend = await board();

    await openFilters();
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Done" }), "Last week");
    await waitFor(() => expect(titles("Done")).toEqual(["Last week thing"]));
    expect(screen.getByRole("region", { name: "Done last week" })).toBeInTheDocument();

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Done" }), "All");
    await waitFor(() => expect(titles("Done")).toEqual(["Release notes", "Monday notes", "Last week thing", "Undated"]));
    expect(backend.of("board").map((c) => (c.args.filter as { done: string }).done)).toEqual([
      "this-week",
      "last-week",
      "all",
    ]);
  });

  it("D cycles the Done window from the keyboard; d is delete everywhere it exists, so it doesn't", async () => {
    const backend = await board();
    const reads = backend.of("board").length;

    await userEvent.keyboard("d");
    await userEvent.keyboard("D");
    // Only D asked for another Done window: d asked for nothing.
    await waitFor(() => expect(backend.of("board").length).toBe(reads + 1));
    expect(backend.of("board").at(-1)!.args.filter).toMatchObject({ done: "last-week" });
    await userEvent.keyboard("D");
    await userEvent.keyboard("D");
    await waitFor(() => expect(titles("Done")).toEqual(["Release notes", "Monday notes"]));

  });

  it("filters by project, agent and kind, offering what the Space's Pages have; / goes to the filters", async () => {
    const backend = await board();

    await userEvent.keyboard("/");
    expect(screen.getByRole("combobox", { name: "Project" })).toHaveFocus();
    await openFilters();
    expect(
      within(screen.getByRole("combobox", { name: "Agent" }))
        .getAllByRole("option")
        .map((o) => o.textContent),
    ).toEqual(["All agents", "claude", "scott"]);

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Agent" }), "scott");
    await waitFor(() => expect(titles("Awaiting you")).toEqual([]));
    expect(titles("Blocked")).toEqual(["Keymap"]);

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Agent" }), "All agents");
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Kind" }), "grill");
    await waitFor(() => expect(titles("Awaiting you")).toEqual(["Grill: Plan — v1 #2"]));
    expect(titles("Blocked")).toEqual([]);
    expect(backend.of("board").at(-1)!.args.filter).toEqual({ project: null, agent: null, kind: "grill", done: "this-week", view: "agent" });
  });

  it("<esc> in the filters goes back to the Board, whose keys work again", async () => {
    await board();

    await userEvent.keyboard("/");
    expect(screen.getByRole("combobox", { name: "Project" })).toHaveFocus();
    await userEvent.keyboard("{Escape}");
    await userEvent.keyboard("j");

    expect(screen.getByRole("combobox", { name: "Project", hidden: true })).not.toHaveFocus();
    expect(selectedTitle()).toBe("Grill: Plan — v1 #2");
  });

  it("h/l move between columns and j/k between cards", async () => {
    await board();
    expect(selectedTitle()).toBe("SPEC-001 — Board");

    await userEvent.keyboard("j");
    expect(selectedTitle()).toBe("Grill: Plan — v1 #2");
    await userEvent.keyboard("j");
    expect(selectedTitle()).toBe("Grill: Plan — v1 #2");
    await userEvent.keyboard("l");
    expect(selectedTitle()).toBe("Ideas");
    await userEvent.keyboard("lj");
    expect(selectedTitle()).toBe("TICK-001: Board");
    await userEvent.keyboard("ll");
    expect(selectedTitle()).toBe("Release notes");
    await userEvent.keyboard("hhhhk");
    expect(selectedTitle()).toBe("SPEC-001 — Board");
  });

  it("j/k keep the selected card scrolled into view in its column", async () => {
    const scrolled: Element[] = [];
    const before = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = function (this: Element) {
      scrolled.push(this);
    };
    try {
      await board();
      scrolled.length = 0;

      await userEvent.keyboard("j");

      await waitFor(() => expect(scrolled.at(-1)).toBe(card("Grill: Plan — v1 #2").closest("li")));
      // l on Plan — v1 shows its tickets first; l again moves on.
      await userEvent.keyboard("llll");
      await waitFor(() => expect(scrolled.at(-1)).toBe(card("Keymap").closest("li")));
    } finally {
      Element.prototype.scrollIntoView = before;
    }
  });

  it("an empty column shows an empty placeholder that takes the focus, and the column is highlighted", async () => {
    await board();
    await openFilters();
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Kind" }), "grill");
    await waitFor(() => expect(titles("To do")).toEqual([]));
    await userEvent.keyboard("{Escape}");

    const empty = within(column("To do")).getByText("Empty");
    expect(empty.closest("li")).not.toHaveAttribute("aria-current");
    await userEvent.keyboard("l");

    expect(empty.closest("li")).toHaveAttribute("aria-current", "true");
    expect(screen.getByRole("region", { name: "To do" })).toHaveAttribute("data-focused", "true");
    expect(screen.getByRole("region", { name: "Awaiting you" })).not.toHaveAttribute("data-focused");
    await userEvent.keyboard("h");
    expect(selectedTitle()).toBe("Grill: Plan — v1 #2");
  });

  it("the key hint line is always there, so p, m and the selection never shift the Board", async () => {
    await board();
    const hints = () => screen.getByRole("note", { name: "Card keys" });
    const boardKeys = screen.getByLabelText("Board keys");
    expect(hints()).toHaveTextContent("<cr> approve spec");
    // No hint inside a card: selecting one doesn't change its height.
    expect(card("SPEC-001 — Board").querySelector("[aria-label='Card keys']")).toBeNull();

    await userEvent.keyboard("p");
    expect(hints()).toHaveTextContent("1/2/3 priority");
    expect(screen.getByLabelText("Board keys")).toBe(boardKeys);
    await userEvent.keyboard("2");
    await waitFor(() => expect(hints()).toHaveTextContent("<cr> approve spec"));
    await userEvent.keyboard("m");
    expect(hints()).toHaveTextContent("h/l move");
    await userEvent.keyboard("{Escape}");
    await openFilters();
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Kind" }), "grill");
    await waitFor(() => expect(titles("To do")).toEqual([]));
    await userEvent.keyboard("{Escape}l");
    expect(hints()).toHaveTextContent("empty column");
    expect(screen.getByLabelText("Board keys")).toBe(boardKeys);
  });

  it("> moves a Page card to its next column in its frontmatter, and the selection follows it", async () => {
    const backend = await board();

    await userEvent.keyboard(">");

    await waitFor(() => expect(titles("Doing")).toEqual(["SPEC-001 — Board", "Plan — v1", "TICK-001: Board"]));
    expect(selectedTitle()).toBe("SPEC-001 — Board");
    expect(backend.of("set_page").map((c) => [c.args.path, c.args.edit])).toEqual([[SPEC, { column: "doing" }]]);
    expect(backend.pages[SPEC]).toBe("---\ntype: spec\nstatus: doing\nstage: draft\npriority: 1\n---\n# SPEC-001 — Board\n");
    expect(backend.of("set_task")).toEqual([]);
  });

  it("m then l or h moves a Page card a column; p then 1, 2 or 3 sets its priority", async () => {
    const backend = await board();
    await userEvent.keyboard("l");
    expect(selectedTitle()).toBe("Ideas");

    await userEvent.keyboard("ml");
    await waitFor(() => expect(titles("Doing")).toContain("Ideas"));
    await userEvent.keyboard("ml");
    await waitFor(() => expect(titles("Blocked")).toContain("Ideas"));
    await userEvent.keyboard("p1");

    await waitFor(() => expect(backend.pages[IDEAS]).toContain("---\nstatus: blocked\npriority: 1\n---\n"));
    expect(backend.of("set_page").map((c) => c.args.edit)).toEqual([
      { column: "doing" },
      { column: "blocked" },
      { priority: 1 },
    ]);
    await waitFor(() => expect(card("Ideas").querySelector("[data-key=priority]")).toHaveTextContent("P1"));
  });

  it("a ticket moves by its status:, an old state: line rewritten", async () => {
    const backend = await board();
    await userEvent.keyboard("llj");
    expect(selectedTitle()).toBe("TICK-001: Board");

    await userEvent.keyboard("ml");
    await waitFor(() => expect(titles("Blocked")).toContain("TICK-001: Board"));
    expect(backend.pages[TICKET]).toContain("---\ntype: ticket\nstatus: blocked\n---\n");
  });

  it("x ticks a Page card: it lands in Done with today's Done date", async () => {
    const backend = await board();

    await userEvent.keyboard("x");

    await waitFor(() => expect(titles("Done")).toEqual(["SPEC-001 — Board", "Release notes", "Monday notes"]));
    expect(backend.of("set_page").map((c) => c.args.edit)).toEqual([{ done: true }]);
    expect(backend.pages[SPEC]).toBe("---\ntype: spec\nstatus: done\nstage: draft\npriority: 1\ndone: 2026-12-24\n---\n# SPEC-001 — Board\n");
  });

  it("dragging a Page card to another column moves it; dragging it to Done ticks it", async () => {
    const backend = await board();

    await fireEvent.dragStart(card("Ideas"));
    await fireEvent.dragOver(screen.getByRole("region", { name: "Blocked" }));
    await fireEvent.drop(screen.getByRole("region", { name: "Blocked" }));
    await waitFor(() => expect(titles("Blocked")).toEqual(["Ideas", "Keymap"]));

    await fireEvent.dragStart(card("Keymap"));
    await fireEvent.drop(screen.getByRole("region", { name: "Done this week" }));
    await waitFor(() => expect(titles("Done")).toContain("Keymap"));

    expect(backend.of("set_page").map((c) => [c.args.path, c.args.edit])).toEqual([
      [IDEAS, { column: "blocked" }],
      [KEYS, { done: true }],
    ]);
  });

  it("a grill round isn't dragged or ticked: it moves to Done as its questions are answered", async () => {
    const backend = await board();

    await fireEvent.dragStart(card("Grill: Plan — v1 #2"));
    await fireEvent.drop(screen.getByRole("region", { name: "Done this week" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("A grill round moves to Done once its questions are answered");
    expect(backend.of("set_page")).toEqual([]);
  });

  it("<cr> opens the Page card's Page at the top in WRITE, and <C-o> comes back to BOARD", async () => {
    await board();
    await userEvent.keyboard("llj");
    expect(selectedTitle()).toBe("TICK-001: Board");

    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(pages()[TICKET]));
    // The top of the body: the frontmatter is hidden behind pills.
    expect(editorView().state.selection.main.head).toBe(pages()[TICKET].indexOf("\n---\n") + 5);
    expect(editorView().hasFocus).toBe(true);

    await userEvent.keyboard("{Control>}o{/Control}");

    expect(appMode()).toHaveTextContent("BOARD");
    expect(await screen.findByRole("list", { name: "Awaiting you" })).toBeInTheDocument();
    // Nothing more to go back to: <C-o> is Vim's again.
    await userEvent.keyboard(" 1");
    editorView().focus();
    await userEvent.keyboard("{Control>}o{/Control}");
    expect(appMode()).toHaveTextContent("WRITE");
  });

  it("a adds a Page card, awaiting you, as a new Page in the Inbox", async () => {
    const backend = await board();

    await userEvent.keyboard("a");
    await userEvent.type(screen.getByRole("textbox", { name: "New card" }), "Call the bank{Enter}");

    await waitFor(() => expect(titles("Awaiting you")).toContain("Call the bank"));
    expect(backend.of("add_card").map((c) => c.args)).toEqual([{ space: "notes", title: "Call the bank" }]);
    expect(backend.pages["inbox/Call the bank.md"]).toBe("---\nstatus: awaiting-you\ncreated: 2026-12-24\n---\n# Call the bank\n");
    expect(within(screen.getByRole("main")).getByRole("status")).toHaveTextContent('Added "Call the bank" as inbox/Call the bank.md');
    expect(selectedTitle()).toBe("Call the bank");
  });

  it("Recently modified waits for r: then it shows open Page cards from the newest Pages first; r hides it again", async () => {
    const backend = await board();
    expect(screen.queryByRole("list", { name: "Recently modified" })).toBeNull();

    await userEvent.keyboard("r");
    await backend.outside({ "new.md": "---\nstatus: someday\n---\n# From Claude\n" });

    await waitFor(() => expect(titles("Recently modified")[0]).toBe("From Claude"));
    await userEvent.keyboard("r");
    expect(screen.queryByRole("list", { name: "Recently modified" })).toBeNull();
  });

  it("a click on a Page card opens its Page in WRITE at the top", async () => {
    await board();

    await userEvent.click(card("TICK-001: Board"));

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(pages()[TICKET]));
    // The top of the body: the frontmatter is hidden behind pills.
    expect(editorView().state.selection.main.head).toBe(pages()[TICKET].indexOf("\n---\n") + 5);
  });

  it(". opens the selected card's menu: j/k and <cr> pick priority, column, tick or open; <esc> closes it", async () => {
    const backend = await board();
    await userEvent.keyboard("l.");

    const menu = screen.getByRole("menu", { name: "Card menu: Ideas" });
    expect(within(menu).getAllByRole("menuitem").map((i) => i.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "Open <cr>",
      "Next state >",
      "Move left m h",
      "Move right m l",
      "Priority 1 1 p 1",
      "Priority 2 2 p 2",
      "Priority 3 3 p 3",
      "Awaiting you a",
      "Doing i",
      "Blocked b",
      "To do t",
      "Tick x",
      // Any Page card: its plan's sessions, else its own.
      "Sessions… S",
      "Copy link y",
      "Copy for agent c",
    ]);
    // Board keys show as keys; the menu's own accelerators (only while it is open) look different.
    const shown = (name: RegExp) => {
      const item = within(menu).getByRole("menuitem", { name });
      return [item.querySelector("kbd")?.textContent ?? null, item.querySelector("[data-accel]")?.textContent ?? null];
    };
    expect(shown(/Next state/)).toEqual([">", null]);
    expect(shown(/Tick/)).toEqual(["x", null]);
    expect(shown(/Priority 1/)).toEqual(["p 1", "1"]);
    expect(shown(/Doing/)).toEqual([null, "i"]);
    expect(shown(/Copy link/)).toEqual([null, "y"]);
    await userEvent.keyboard("jjjj{Enter}");
    await waitFor(() => expect(backend.of("set_page").map((c) => c.args.edit)).toEqual([{ priority: 1 }]));
    expect(screen.queryByRole("menu")).toBeNull();

    await userEvent.keyboard(".b");
    await waitFor(() => expect(titles("Blocked")).toContain("Ideas"));
    await userEvent.keyboard(".{Escape}");
    expect(screen.queryByRole("menu")).toBeNull();
    expect(backend.of("set_page").map((c) => c.args.edit)).toEqual([{ priority: 1 }, { column: "blocked" }]);
  });

  it("a right-click on a card opens its menu, and a click there picks", async () => {
    const backend = await board();

    await userEvent.pointer({ keys: "[MouseRight]", target: card("Keymap") });
    const menu = screen.getByRole("menu", { name: "Card menu: Keymap" });
    await userEvent.click(within(menu).getByRole("menuitem", { name: /Doing/ }));

    await waitFor(() => expect(titles("Doing")).toContain("Keymap"));
    expect(backend.of("set_page").map((c) => c.args.edit)).toEqual([{ column: "doing" }]);
  });

  it("the card menu opens at the pointer; its Move left/right do what m h / m l do", async () => {
    const backend = await board();

    await userEvent.pointer({ keys: "[MouseRight]", target: card("Keymap"), coords: { clientX: 300, clientY: 200 } });
    const menu = screen.getByRole("menu", { name: "Card menu: Keymap" });
    expect(menu.style.left).toBe("300px");
    expect(menu.style.top).toBe("200px");
    await userEvent.keyboard("{Escape}");
    expect(selectedTitle()).toBe("Keymap");
    await userEvent.keyboard("mh");
    await waitFor(() => expect(titles("Doing")).toContain("Keymap"));

    await userEvent.pointer({ keys: "[MouseRight]", target: card("Keymap") });
    await userEvent.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: /Move right/ }));
    await waitFor(() => expect(titles("Blocked")).toContain("Keymap"));
    expect(backend.of("set_page").map((c) => c.args.edit)).toEqual([{ column: "doing" }, { column: "blocked" }]);
  });

  it("the card menu copies a card's link and its Copy for agent command", async () => {
    const backend = await board();

    await userEvent.pointer({ keys: "[MouseRight]", target: card("Keymap") });
    await userEvent.click(screen.getByRole("menuitem", { name: /Copy link/ }));
    await waitFor(() => expect(backend.system.clipboard).toMatch(/^slate:\/\//));

    await userEvent.pointer({ keys: "[MouseRight]", target: card("Keymap") });
    await userEvent.keyboard("c");
    await waitFor(() => expect(backend.of("copy_for_agent").map((c) => c.args.path)).toEqual([KEYS]));
  });

  it("updates live when the watcher reports a change", async () => {
    const backend = await board();

    await backend.outside({ "inbox/claude.md": "---\nstatus: blocked\npriority: 1\n---\n# Review the diff\n" });

    await waitFor(() => expect(titles("Blocked")).toEqual(["Review the diff", "Keymap"]));
    expect(selectedTitle()).toBe("SPEC-001 — Board");
  });
});
