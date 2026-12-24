// PLAN: the Board (columns, filters, the Done window, chips), moving
// Cards by drag and by keyboard, priority, ticking, <cr> into WRITE at the
// Card's line and <C-o> back, the grill answer split, adding a Card, the
// plans tree, and live updates from the watcher. Every change goes through
// the slate-core commands (faked here; their effect on files is tested in Rust).
import { EditorView } from "@codemirror/view";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PLAN = "Projects/slate/plans/v1/plan.md";
const ROUND = "Projects/slate/plans/v1/grill/round-02.md";
const TICKET = "Projects/slate/plans/v1/tickets/TICK-001.md";

const pages = (): Record<string, string> => ({
  [PLAN]:
    "---\ntype: plan\nstate: active\n---\n# Plan — v1\n\n* [ ] Fix login [status: awaiting-you] [priority: 2]\n* [ ] Draft spec [status: awaiting-you] [priority: 1]\n* [ ] Build board [status: in-progress] [agent: scott]\n",
  [ROUND]:
    "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill — round 2\n\n* [x] **Q1 — Card ids?**\n  * suggestion: slugs\n  * answer:\n* [ ] **Q2 — Done dates?**\n  * suggestion: ISO dates\n  * why: they sort\n  * answer:\n* [ ] **Q3 — Columns?**\n  * suggestion: four\n  * answer:\n",
  [TICKET]: "---\ntype: ticket\nstate: doing\n---\n# TICK-001: Board\n\n* [ ] Wire MCP [status: blocked] [kind: review]\n",
  "done.md":
    "* [x] Shipped Monday [status: in-progress] [done: 2026-12-21]\n* [x] Shipped Wednesday [status: in-progress] [done: 2026-12-23]\n* [x] Last week thing [status: in-progress] [done: 2026-12-16]\n* [x] Undated [status: awaiting-you]\n",
});

const column = (name: string) => screen.getByRole("list", { name });
const titles = (name: string) =>
  within(column(name))
    .queryAllByRole("listitem")
    .map((li) => li.querySelector("[data-card] > span")?.textContent?.trim());
const selectedTitle = () =>
  document.querySelector("[aria-current=true] [data-card] > span")?.textContent?.trim();
const card = (title: string) =>
  Array.from(document.querySelectorAll<HTMLElement>("[data-card]")).find(
    (c) => c.querySelector(":scope > span")?.textContent?.trim() === title,
  )!;
const appMode = () => screen.getByTestId("status-app-mode");

async function board(options: Parameters<typeof fakeBackend>[1] = {}) {
  const backend = fakeBackend(pages(), { mode: "plan", ...options });
  render(App);
  await waitFor(() => expect(titles("Awaiting you")).toHaveLength(3));
  return backend;
}

function editorView(): EditorView {
  return EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
}

describe("the Board", () => {
  it("has Awaiting you in priority order (the grill round one Card), In progress, Blocked and Done this week, newest first", async () => {
    await board();

    expect(titles("Awaiting you")).toEqual(["Draft spec", "Fix login", "round 2: 2 of 3 open"]);
    expect(titles("In progress")).toEqual(["Build board"]);
    expect(titles("Blocked")).toEqual(["Wire MCP"]);
    expect(titles("Done")).toEqual(["Shipped Wednesday", "Shipped Monday"]);
    expect(screen.getByRole("region", { name: "Done this week" })).toBeInTheDocument();
    // No Recently modified until r.
    expect(screen.queryByRole("list", { name: "Recently modified" })).toBeNull();
  });

  it("shows Done Cards as titles only, and chips by shape: priority, real statuses, and kind apart", async () => {
    await board();

    expect(within(column("Done")).queryAllByText("in-progress")).toEqual([]);
    expect(card("Shipped Wednesday").querySelectorAll(".chip")).toHaveLength(0);
    const draft = card("Draft spec");
    expect(draft.querySelector("[data-key=priority]")).toHaveClass("chip-filled");
    expect(draft.querySelector("[data-key=priority]")).toHaveTextContent("P1");
    expect(card("Fix login").querySelector("[data-key=priority]")).toHaveClass("chip-outlined");
    const wire = card("Wire MCP");
    expect(wire.querySelector("[data-key=status]")).toHaveTextContent("blocked");
    expect(wire.querySelector("[data-key=kind]")).toHaveClass("chip-kind");
    expect(wire.querySelector("[data-key=kind]")).toHaveTextContent("review");
  });

  it("the Done filter is This week by default, then Last week or All (undated Cards only there), newest first", async () => {
    const backend = await board();

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Done" }), "Last week");
    await waitFor(() => expect(titles("Done")).toEqual(["Last week thing"]));
    expect(screen.getByRole("region", { name: "Done last week" })).toBeInTheDocument();

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Done" }), "All");
    await waitFor(() =>
      expect(titles("Done")).toEqual(["Shipped Wednesday", "Shipped Monday", "Last week thing", "Undated"]),
    );
    expect(backend.of("board").map((c) => (c.args.filter as { done: string }).done)).toEqual([
      "this-week",
      "last-week",
      "all",
    ]);
  });

  it("d cycles the Done window from the keyboard", async () => {
    await board();

    await userEvent.keyboard("d");
    await waitFor(() => expect(titles("Done")).toEqual(["Last week thing"]));
    await userEvent.keyboard("d");
    await waitFor(() => expect(titles("Done")).toHaveLength(4));
    await userEvent.keyboard("d");
    await waitFor(() => expect(titles("Done")).toEqual(["Shipped Wednesday", "Shipped Monday"]));
  });

  it("filters by project, agent and kind, offering what the Space's Cards have; / goes to the filters", async () => {
    const backend = await board();

    await userEvent.keyboard("/");
    expect(screen.getByRole("combobox", { name: "Project" })).toHaveFocus();
    expect(
      within(screen.getByRole("combobox", { name: "Agent" }))
        .getAllByRole("option")
        .map((o) => o.textContent),
    ).toEqual(["all agents", "claude", "scott"]);

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Agent" }), "scott");
    await waitFor(() => expect(titles("Awaiting you")).toEqual([]));
    expect(titles("In progress")).toEqual(["Build board"]);

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Agent" }), "all agents");
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Kind" }), "grill");
    await waitFor(() => expect(titles("Awaiting you")).toEqual(["round 2: 2 of 3 open"]));
    expect(titles("Blocked")).toEqual([]);
    expect(backend.of("board").at(-1)!.args.filter).toEqual({ project: null, agent: null, kind: "grill", done: "this-week", view: "agent" });
  });

  it("<esc> in the filters goes back to the Board, whose keys work again", async () => {
    await board();

    await userEvent.keyboard("/");
    expect(screen.getByRole("combobox", { name: "Project" })).toHaveFocus();
    await userEvent.keyboard("{Escape}");
    await userEvent.keyboard("j");

    expect(screen.getByRole("combobox", { name: "Project" })).not.toHaveFocus();
    expect(selectedTitle()).toBe("Fix login");
  });

  it("h/l move between columns and j/k between Cards", async () => {
    await board();
    expect(selectedTitle()).toBe("Draft spec");

    await userEvent.keyboard("jj");
    expect(selectedTitle()).toBe("round 2: 2 of 3 open");
    await userEvent.keyboard("j");
    expect(selectedTitle()).toBe("round 2: 2 of 3 open");
    await userEvent.keyboard("l");
    expect(selectedTitle()).toBe("Build board");
    await userEvent.keyboard("ll");
    expect(selectedTitle()).toBe("Shipped Wednesday");
    await userEvent.keyboard("hhhk");
    expect(selectedTitle()).toBe("Draft spec");
  });

  it("> moves a Card to its next state, and the selection follows it", async () => {
    const backend = await board();

    await userEvent.keyboard(">");

    await waitFor(() => expect(titles("In progress")).toEqual(["Draft spec", "Build board"]));
    expect(selectedTitle()).toBe("Draft spec");
    expect(backend.of("set_card").map((c) => c.args.edit)).toEqual([{ status: "in-progress" }]);
    expect(backend.pages[PLAN]).toContain("* [ ] Draft spec [status: in-progress] [priority: 1]");
  });

  it("m then l or h moves a Card a column; p then 1, 2 or 3 sets its priority", async () => {
    const backend = await board();
    await userEvent.keyboard("j");

    await userEvent.keyboard("ml");
    await waitFor(() => expect(titles("In progress")).toContain("Fix login"));
    await userEvent.keyboard("ml");
    await waitFor(() => expect(titles("Blocked")).toContain("Fix login"));
    await userEvent.keyboard("p3");

    await waitFor(() => expect(backend.pages[PLAN]).toContain("* [ ] Fix login [status: blocked] [priority: 3]"));
    expect(backend.of("set_card").map((c) => c.args.edit)).toEqual([
      { status: "in-progress" },
      { status: "blocked" },
      { priority: 3 },
    ]);
    await waitFor(() => expect(card("Fix login").querySelector("[data-key=priority]")).toHaveClass("chip-plain"));
  });

  it("x ticks a Card, adding its Done date, and it lands in Done", async () => {
    const backend = await board();

    await userEvent.keyboard("x");

    await waitFor(() => expect(titles("Done")).toEqual(["Draft spec", "Shipped Wednesday", "Shipped Monday"]));
    expect(backend.of("set_card").map((c) => c.args.edit)).toEqual([{ done: true }]);
    expect(backend.pages[PLAN]).toContain("* [x] Draft spec [status: awaiting-you] [priority: 1] [done: 2026-12-24]");
  });

  it("dragging a Card to another column sets its status; dragging it to Done ticks it", async () => {
    const backend = await board();

    await fireEvent.dragStart(card("Fix login"));
    await fireEvent.dragOver(screen.getByRole("region", { name: "Blocked" }));
    await fireEvent.drop(screen.getByRole("region", { name: "Blocked" }));
    await waitFor(() => expect(titles("Blocked")).toEqual(["Fix login", "Wire MCP"]));

    await fireEvent.dragStart(card("Wire MCP"));
    await fireEvent.drop(screen.getByRole("region", { name: "Done this week" }));
    await waitFor(() => expect(titles("Done")).toContain("Wire MCP"));

    expect(backend.of("set_card").map((c) => [c.args.id, c.args.edit])).toEqual([
      [`${PLAN}:7:* [ ] Fix login [status: awaiting-you] [priority: 2]`, { status: "blocked" }],
      [`${TICKET}:7:* [ ] Wire MCP [status: blocked] [kind: review]`, { done: true }],
    ]);
  });

  it("a grill round's Card isn't dragged or ticked: it changes as its questions are answered", async () => {
    const backend = await board();

    await fireEvent.dragStart(card("round 2: 2 of 3 open"));
    await fireEvent.drop(screen.getByRole("region", { name: "In progress" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("A grill round changes as its questions are answered");
    expect(backend.of("set_card")).toEqual([]);
  });

  it("<cr> opens the Card's Page in WRITE at its line, and <C-o> comes back to PLAN", async () => {
    await board();
    await userEvent.keyboard("j");

    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(pages()[PLAN]));
    const head = editorView().state.selection.main.head;
    expect(editorView().state.doc.lineAt(head).number).toBe(7);
    expect(editorView().hasFocus).toBe(true);

    await userEvent.keyboard("{Control>}o{/Control}");

    expect(appMode()).toHaveTextContent("PLAN");
    expect(await screen.findByRole("list", { name: "Awaiting you" })).toBeInTheDocument();
    // Nothing more to go back to: <C-o> is Vim's again.
    await userEvent.keyboard(" 1");
    editorView().focus();
    await userEvent.keyboard("{Control>}o{/Control}");
    expect(appMode()).toHaveTextContent("WRITE");
  });

  it("a adds a Card, awaiting you, to the Inbox", async () => {
    const backend = await board();

    await userEvent.keyboard("a");
    await userEvent.type(screen.getByRole("textbox", { name: "New Card" }), "Call the bank{Enter}");

    await waitFor(() => expect(titles("Awaiting you")).toContain("Call the bank"));
    expect(backend.of("add_card").map((c) => c.args)).toEqual([{ space: "notes", title: "Call the bank" }]);
    expect(within(screen.getByRole("main")).getByRole("status")).toHaveTextContent('Added "Call the bank" to inbox/cards.md');
    expect(selectedTitle()).toBe("Call the bank");
  });

  it("r shows Recently modified: open Cards from the newest Pages first", async () => {
    const backend = await board();

    await userEvent.keyboard("r");
    await backend.outside({ "new.md": "* [ ] From Claude [status: someday]\n" });

    await waitFor(() => expect(titles("Recently modified")[0]).toBe("From Claude"));
    await userEvent.keyboard("r");
    expect(screen.queryByRole("list", { name: "Recently modified" })).toBeNull();
  });

  it("updates live when the watcher reports a change", async () => {
    const backend = await board();

    await backend.outside({ "inbox/claude.md": "* [ ] Review the diff [status: blocked] [priority: 1]\n" });

    await waitFor(() => expect(titles("Blocked")).toEqual(["Review the diff", "Wire MCP"]));
    expect(selectedTitle()).toBe("Draft spec");
  });
});

describe("Board edits to the Page open in WRITE", () => {
  it("save its unsaved edits first, then show the Card's change in the editor in place, keeping the cursor, with no conflict", async () => {
    const backend = fakeBackend(pages(), { mode: "write", page: PLAN });
    render(App);
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(pages()[PLAN]));
    const end = editorView().state.doc.length;
    editorView().dispatch({ changes: { from: end, insert: "\nmy note" }, selection: { anchor: end + 3 } });

    await userEvent.keyboard(" 2");
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(3));
    await userEvent.keyboard("x");

    await waitFor(() => expect(titles("Done")).toContain("Draft spec"));
    const ticked = pages()[PLAN].replace(
      "* [ ] Draft spec [status: awaiting-you] [priority: 1]",
      "* [x] Draft spec [status: awaiting-you] [priority: 1] [done: 2026-12-24]",
    );
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(`${ticked}\nmy note`));
    expect(backend.pages[PLAN]).toBe(`${ticked}\nmy note`);
    const order = backend.calls.map((c) => c.cmd).filter((c) => c === "save_page" || c === "set_card");
    expect(order).toEqual(["save_page", "set_card"]);
    // The cursor stays in "my note", moved along by the longer line above it.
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
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(3));
    await userEvent.keyboard("v");
    await waitFor(() => expect(titles("To do")).toEqual(["Book dentist"]));
    const release = backend.hold("set_card");

    await userEvent.keyboard("x");
    await waitFor(() => expect(backend.of("set_card")).toHaveLength(1));
    editorView().dispatch({ changes: { from: editorView().state.doc.length, insert: "typed\n" } });
    release();

    const want = "* [x] Book dentist [done: 2026-12-24]\ntyped\n";
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(want));
    await waitFor(() => expect(backend.pages["todo.md"]).toBe(want), { timeout: 3000 });
    expect(screen.queryByRole("region", { name: "Changed outside slate" })).toBeNull();
  });
});

describe("the Board's Agent, Personal and All views", () => {
  const TODOS = "# Todo\n\n* [ ] Book dentist\n* [ ] Paint the shed [status: in-progress]\n* [x] Buy milk [done: 2026-12-23]\n";

  async function todoBoard() {
    const backend = fakeBackend(
      { ...pages(), "todo.md": TODOS, "Inbox/ask.md": "* [ ] Ask Sam [status: todo]\n" },
      { mode: "plan" },
    );
    render(App);
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(3));
    return backend;
  }

  async function personal() {
    const backend = await todoBoard();
    await userEvent.keyboard("v");
    await waitFor(() => expect(titles("To do")).toEqual(["Book dentist", "Ask Sam"]));
    return backend;
  }

  it("Agent (the default) leaves todos out; v switches to Personal (To do, Doing, Done) then All (every Card by status)", async () => {
    const backend = await todoBoard();
    expect(screen.queryByRole("list", { name: "To do" })).toBeNull();
    expect(titles("In progress")).toEqual(["Build board"]);
    expect(titles("Done")).toEqual(["Shipped Wednesday", "Shipped Monday"]);

    await userEvent.keyboard("v");
    await waitFor(() => expect(titles("To do")).toEqual(["Book dentist", "Ask Sam"]));
    expect(titles("Doing")).toEqual(["Paint the shed"]);
    expect(titles("Done")).toEqual(["Buy milk"]);
    expect(screen.queryByRole("list", { name: "Awaiting you" })).toBeNull();
    expect(screen.queryByRole("list", { name: "Blocked" })).toBeNull();
    expect(screen.getByRole("combobox", { name: "View" })).toHaveValue("personal");

    await userEvent.keyboard("v");
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(3));
    expect(titles("To do")).toEqual(["Book dentist", "Ask Sam"]);
    expect(titles("In progress")).toEqual(["Build board", "Paint the shed"]);
    expect(titles("Blocked")).toEqual(["Wire MCP"]);
    expect(titles("Done")).toEqual(["Shipped Wednesday", "Buy milk", "Shipped Monday"]);

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "View" }), "Agent");
    await waitFor(() => expect(screen.queryByRole("list", { name: "To do" })).toBeNull());
    expect(backend.of("board").map((c) => (c.args.filter as { view: string }).view)).toEqual([
      "agent",
      "personal",
      "all",
      "agent",
    ]);
  });

  it("drag, > and x work on todos as on Cards: Doing sets in-progress, x ticks with the Done date", async () => {
    const backend = await personal();

    await userEvent.keyboard(">");
    await waitFor(() => expect(titles("Doing")).toEqual(["Book dentist", "Paint the shed"]));
    await fireEvent.dragStart(card("Paint the shed"));
    await fireEvent.drop(screen.getByRole("region", { name: "To do" }));
    await waitFor(() => expect(titles("To do")).toEqual(["Paint the shed", "Ask Sam"]));
    await fireEvent.dragStart(card("Ask Sam"));
    await fireEvent.drop(screen.getByRole("region", { name: "Done this week" }));
    await waitFor(() => expect(titles("Done")).toContain("Ask Sam"));

    expect(backend.of("set_card").map((c) => c.args.edit)).toEqual([
      { status: "in-progress" },
      { status: "todo" },
      { done: true },
    ]);
    expect(backend.pages["todo.md"]).toContain("* [ ] Book dentist [status: in-progress]\n");
    expect(backend.pages["Inbox/ask.md"]).toBe("* [x] Ask Sam [status: todo] [done: 2026-12-24]\n");
  });

  it("a Board read that answers late doesn't replace a newer one", async () => {
    const backend = await todoBoard();
    const before = backend.of("board").length;
    const releaseOld = backend.hold("board");
    await backend.outside({ "inbox/new.md": "* [ ] New [status: blocked]\n" });
    await waitFor(() => expect(backend.of("board").length).toBeGreaterThan(before));
    await new Promise((r) => setTimeout(r, 20));
    const asked = backend.of("board").length;
    const releaseNew = backend.hold("board");
    await userEvent.keyboard("v");
    await waitFor(() => expect(backend.of("board")).toHaveLength(asked + 1));

    releaseNew();
    await waitFor(() => expect(titles("To do")).toEqual(["Book dentist", "Ask Sam"]));
    releaseOld();
    await new Promise((r) => setTimeout(r, 50));

    expect(titles("To do")).toEqual(["Book dentist", "Ask Sam"]);
  });

  it("a in the Personal view adds a plain task to todo.md", async () => {
    const backend = await personal();

    await userEvent.keyboard("a");
    await userEvent.type(screen.getByRole("textbox", { name: "New todo" }), "Call the bank{Enter}");

    await waitFor(() => expect(titles("To do")).toContain("Call the bank"));
    expect(backend.of("add_todo").map((c) => c.args)).toEqual([{ space: "notes", title: "Call the bank" }]);
    expect(backend.pages["todo.md"]).toBe(`${TODOS}* [ ] Call the bank\n`);
    expect(selectedTitle()).toBe("Call the bank");
  });

  it("P makes a plan from the todo: an Inbox plan, the todo ticked with a link to it", async () => {
    const backend = await personal();

    await userEvent.keyboard("P");

    await waitFor(() => expect(titles("Done")).toContain("[[inbox/Book dentist]]"));
    expect(backend.of("make_plan").map((c) => c.args)).toEqual([{ space: "notes", id: "todo.md:3:* [ ] Book dentist" }]);
    expect(backend.pages["inbox/Book dentist.md"]).toContain("type: plan");
    expect(within(screen.getByRole("main")).getByRole("status")).toHaveTextContent("Made the plan inbox/Book dentist.md");
  });

  it("G copies /sw:grill with the todo's slate link; P and G are for todos only", async () => {
    const backend = await personal();

    await userEvent.keyboard("G");
    await waitFor(() => expect(backend.system.clipboard).toBe("/sw:grill slate://notes/open/todo Book dentist"));

    await userEvent.keyboard("v");
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(3));
    await userEvent.keyboard("l");
    await userEvent.keyboard("P");
    expect(await screen.findByRole("alert")).toHaveTextContent("Make plan and Grill with Claude work on todos");
    expect(backend.of("make_plan")).toEqual([]);
  });
});

describe("the grill answer split", () => {
  async function openSplit() {
    const backend = await board();
    await userEvent.keyboard("jj{Enter}");
    const split = await screen.findByRole("region", { name: "Grill answers" });
    await waitFor(() => expect(split).toHaveTextContent("Q2"));
    return { backend, split };
  }

  it("<cr> on a grill Card opens the first open question below the Board, with its suggestion and notes", async () => {
    const { split } = await openSplit();

    expect(split).toHaveTextContent("round-02 · Q2 of 3");
    expect(split).toHaveTextContent("Done dates?");
    expect(split).toHaveTextContent("suggestion: ISO dates");
    expect(split).toHaveTextContent("why: they sort");
    expect(within(split).getByTestId("grill-counts")).toHaveTextContent("1 answered · 2 open");
    expect(screen.getByRole("textbox", { name: "Answer Q2" })).toHaveFocus();
    // The Board stays visible above it.
    expect(column("Awaiting you")).toBeVisible();
    expect(appMode()).toHaveTextContent("PLAN");
  });

  it("<c-s> saves the answer through answer_grill and moves on; <c-y> accepts a suggestion; answering the last closes it", async () => {
    const { backend } = await openSplit();

    await userEvent.type(screen.getByRole("textbox", { name: "Answer Q2" }), "ISO, always");
    await userEvent.keyboard("{Control>}s{/Control}");

    const q3 = await screen.findByRole("textbox", { name: "Answer Q3" });
    expect(q3).toHaveFocus();
    await waitFor(() => expect(titles("Awaiting you")).toContain("round 2: 1 of 3 open"));

    await userEvent.keyboard("{Control>}y{/Control}");

    await waitFor(() => expect(screen.queryByRole("region", { name: "Grill answers" })).toBeNull());
    expect(within(screen.getByRole("main")).getByRole("status")).toHaveTextContent("round-02 answered");
    expect(backend.of("answer_grill").map((c) => [c.args.question, c.args.answer])).toEqual([
      ["Q2", "ISO, always"],
      ["Q3", null],
    ]);
    expect(backend.pages[ROUND]).toContain("* [x] **Q2 — Done dates?**");
    expect(backend.pages[ROUND]).toContain("  * answer: ISO, always");
    expect(backend.pages[ROUND]).toContain("status: answered");
    await waitFor(() => expect(titles("Awaiting you")).toEqual(["Draft spec", "Fix login"]));
  });

  it("an empty answer isn't saved", async () => {
    const { backend } = await openSplit();

    await userEvent.keyboard("{Control>}s{/Control}");

    expect(screen.getByRole("alert")).toHaveTextContent("Type an answer first");
    expect(backend.of("answer_grill")).toEqual([]);
  });

  it("<esc> leaves the answer line; ]q and [q move between questions; <esc> again closes the split", async () => {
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
    // Back on the Board, keys move Cards again.
    await userEvent.keyboard("k");
    expect(selectedTitle()).toBe("Fix login");
  });
});

describe("the plans sidebar", () => {
  it("shows each plan with its plan.md, grill rounds with open counts, and tickets with their state", async () => {
    await board();
    const sidebar = screen.getByRole("complementary", { name: "Sidebar" });

    const plans = await within(sidebar).findByRole("list", { name: "Plans" });
    await waitFor(() => expect(within(plans).getByRole("button", { name: /v1/ })).toBeInTheDocument());
    const rows = within(plans)
      .getAllByRole("listitem")
      .map((li) => li.textContent?.replace(/\s+/g, " ").trim());
    expect(rows).toEqual(["▾ v1 active", "plan.md", "▾ grill rounds", "round-02 2 open", "▾ tickets", "TICK-001 doing"]);
  });

  it("opens a Page in WRITE from the tree; <C-o> comes back to PLAN", async () => {
    await board();
    const sidebar = screen.getByRole("complementary", { name: "Sidebar" });
    const round = await within(sidebar).findByRole("button", { name: /round-02/ });

    await userEvent.click(round);

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(pages()[ROUND]));
    editorView().focus();
    await userEvent.keyboard("{Control>}o{/Control}");
    expect(appMode()).toHaveTextContent("PLAN");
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
