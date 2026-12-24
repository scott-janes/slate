// PLAN: the Board (one Page card per Page in the Agent view, todos as line
// Cards in Personal; columns, filters, the Done window, chips), moving
// cards by drag and by keyboard (a Page card's frontmatter, a todo's line),
// priority, ticking, <cr> into WRITE (a Page at its top, a todo at its
// line) and <C-o> back, a grill round full screen, adding a card, the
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
const SPEC = "Projects/slate/specs/SPEC-001-board.md";
const IDEAS = "Projects/slate/notes/ideas.md";
const KEYS = "Projects/slate/notes/keys.md";

const pages = (): Record<string, string> => ({
  [PLAN]: "---\ntype: plan\nstate: active\n---\n# Plan — v1\n\n* [x] Grill it\n* [ ] Build it\n",
  [ROUND]:
    "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill — round 2\n\n* [x] **Q1 — Card ids?**\n  * suggestion: slugs\n  * answer:\n* [ ] **Q2 — Done dates?**\n  * suggestion: ISO dates\n  * why: they sort\n  * answer:\n* [ ] **Q3 — Columns?**\n  * suggestion: four\n  * answer:\n",
  [TICKET]: "---\ntype: ticket\nstate: doing\n---\n# TICK-001: Board\n\n* [ ] Wire MCP [status: blocked] [kind: review]\n* [x] Columns\n",
  [SPEC]: "---\ntype: spec\nstate: draft\npriority: 1\n---\n# SPEC-001 — Board\n",
  [IDEAS]: "---\nstatus: todo\npriority: 2\n---\n# Ideas\n\n* [ ] Colours\n* [ ] Fonts\n* [x] Keys\n",
  [KEYS]: "---\nstatus: blocked\nagent: scott\n---\n# Keymap\n",
  "notes/release.md": "---\nstatus: done\ndone: 2026-12-23\n---\n# Release notes\n",
  "notes/monday.md": "---\nstatus: done\ndone: 2026-12-21\n---\n# Monday notes\n",
  "notes/old.md": "---\nstatus: done\ndone: 2026-12-16\n---\n# Last week thing\n",
  "notes/undated.md": "---\nstatus: done\n---\n# Undated\n",
  "scratch.md": "* [ ] A line Card [status: awaiting-you]\n",
});

const column = (name: string) => screen.getByRole("list", { name });
const titles = (name: string) =>
  Array.from(column(name).querySelectorAll("[data-card] [data-card-title]")).map((s) => s.textContent?.trim());
const selectedTitle = () =>
  document.querySelector("[aria-current=true] [data-card] [data-card-title]")?.textContent?.trim();
const card = (title: string) =>
  Array.from(document.querySelectorAll<HTMLElement>("[data-card]")).find(
    (c) => c.querySelector("[data-card-title]")?.textContent?.trim() === title,
  )!;
const appMode = () => screen.getByTestId("status-app-mode");
/** Opens the Board's Filters popover (view, agent, kind, Done window). */
const openFilters = async () => {
  if (screen.getByRole("button", { name: /^Filters/ }).getAttribute("aria-expanded") !== "true")
    await userEvent.click(screen.getByRole("button", { name: /^Filters/ }));
};

async function board(options: Parameters<typeof fakeBackend>[1] = {}) {
  const backend = fakeBackend(pages(), { mode: "plan", ...options });
  render(App);
  await waitFor(() => expect(titles("Awaiting you")).toHaveLength(2));
  return backend;
}

function editorView(): EditorView {
  return EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
}

describe("the Board", () => {
  it("shows one Page card per Page in Awaiting you, To do, In progress, Blocked, Done this week and Recently modified", async () => {
    const backend = await board();

    const names = Array.from(document.querySelectorAll("section[data-column]")).map((s) => s.getAttribute("data-column"));
    expect(names).toEqual(["awaiting-you", "todo", "in-progress", "blocked", "done", "recent"]);
    expect(titles("Awaiting you")).toEqual(["SPEC-001 — Board", "Grill — round 2"]);
    expect(titles("To do")).toEqual(["Ideas"]);
    expect(titles("In progress")).toEqual(["Plan — v1", "TICK-001: Board"]);
    expect(titles("Blocked")).toEqual(["Keymap"]);
    expect(titles("Done")).toEqual(["Release notes", "Monday notes"]);
    expect(screen.getByRole("region", { name: "Done this week" })).toBeInTheDocument();
    // Line Cards (task lines with a status) aren't on the agent Board.
    expect(document.body).not.toHaveTextContent("Wire MCP");
    expect(document.body).not.toHaveTextContent("A line Card");
    // The core orders the columns (tested in Rust); the Board asks for this week's Done cards.
    expect(backend.of("board")[0].args.filter).toEqual({ project: null, agent: null, kind: null, done: "this-week", view: "agent" });
    expect(screen.getByRole("list", { name: "Recently modified" })).toBeInTheDocument();
  });

  it("a Page card shows its type, project, agent, age and progress; a grill round its open questions", async () => {
    await board();

    // The fake's Pages were modified a minute apart, the last (scratch.md) a minute ago.
    // The kind and progress (done of total) in the card's head, then project · agent · age.
    const plan = card("Plan — v1").parentElement!;
    expect(within(plan).getByTestId("kind")).toHaveTextContent("Plan");
    expect(plan).toHaveTextContent("slate · Claude · 11m");
    expect(within(plan).getByTestId("progress")).toHaveAccessibleName("1/2 open");
    expect(within(plan).getByTestId("progress")).toHaveTextContent("1/2");
    expect(within(card("Ideas").parentElement!).getByTestId("progress")).toHaveAccessibleName("2/3 open");
    expect(card("Keymap").parentElement).toHaveTextContent("Scott");
    expect(within(card("Grill — round 2").parentElement!).getByTestId("progress")).toHaveAccessibleName("2/3 questions open");
  });

  it("shows at most one pill on a card, priority by shape; the kind in the card's head", async () => {
    await board();

    expect(card("Release notes").querySelectorAll(".pill")).toHaveLength(0);
    const spec = card("SPEC-001 — Board");
    expect(spec.querySelectorAll(".pill")).toHaveLength(1);
    expect(spec.querySelector("[data-key=priority]")).toHaveClass("chip-filled");
    expect(spec.querySelector("[data-key=priority]")).toHaveTextContent("P1");
    expect(within(spec).getByTestId("kind")).toHaveTextContent("Spec");
    expect(card("Ideas").querySelector("[data-key=priority]")).toHaveClass("chip-outlined");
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

  it("d cycles the Done window from the keyboard", async () => {
    await board();

    await userEvent.keyboard("d");
    await waitFor(() => expect(titles("Done")).toEqual(["Last week thing"]));
    await userEvent.keyboard("d");
    await waitFor(() => expect(titles("Done")).toHaveLength(4));
    await userEvent.keyboard("d");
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
    ).toEqual(["all agents", "claude", "scott"]);

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Agent" }), "scott");
    await waitFor(() => expect(titles("Awaiting you")).toEqual([]));
    expect(titles("Blocked")).toEqual(["Keymap"]);

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Agent" }), "all agents");
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Kind" }), "grill");
    await waitFor(() => expect(titles("Awaiting you")).toEqual(["Grill — round 2"]));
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
    expect(selectedTitle()).toBe("Grill — round 2");
  });

  it("h/l move between columns and j/k between cards", async () => {
    await board();
    expect(selectedTitle()).toBe("SPEC-001 — Board");

    await userEvent.keyboard("j");
    expect(selectedTitle()).toBe("Grill — round 2");
    await userEvent.keyboard("j");
    expect(selectedTitle()).toBe("Grill — round 2");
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

      await waitFor(() => expect(scrolled.at(-1)).toBe(card("Grill — round 2").closest("li")));
      await userEvent.keyboard("lll");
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
    expect(selectedTitle()).toBe("Grill — round 2");
  });

  it("the key hint line is always there, so p, m and the selection never shift the Board", async () => {
    await board();
    const hints = () => screen.getByRole("note", { name: "Card keys" });
    const boardKeys = screen.getByLabelText("Board keys");
    expect(hints()).toHaveTextContent("<cr> open");
    // No hint inside a card: selecting one doesn't change its height.
    expect(card("SPEC-001 — Board").querySelector("[aria-label='Card keys']")).toBeNull();

    await userEvent.keyboard("p");
    expect(hints()).toHaveTextContent("priority: 1 2 3");
    expect(screen.getByLabelText("Board keys")).toBe(boardKeys);
    await userEvent.keyboard("2");
    await waitFor(() => expect(hints()).toHaveTextContent("<cr> open"));
    await userEvent.keyboard("m");
    expect(hints()).toHaveTextContent("move: h l");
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

    await waitFor(() => expect(titles("In progress")).toEqual(["SPEC-001 — Board", "Plan — v1", "TICK-001: Board"]));
    expect(selectedTitle()).toBe("SPEC-001 — Board");
    expect(backend.of("set_page").map((c) => [c.args.path, c.args.edit])).toEqual([[SPEC, { column: "in-progress" }]]);
    expect(backend.pages[SPEC]).toBe("---\ntype: spec\nstate: in-progress\npriority: 1\n---\n# SPEC-001 — Board\n");
    expect(backend.of("set_card")).toEqual([]);
  });

  it("m then l or h moves a Page card a column; p then 1, 2 or 3 sets its priority", async () => {
    const backend = await board();
    await userEvent.keyboard("l");
    expect(selectedTitle()).toBe("Ideas");

    await userEvent.keyboard("ml");
    await waitFor(() => expect(titles("In progress")).toContain("Ideas"));
    await userEvent.keyboard("ml");
    await waitFor(() => expect(titles("Blocked")).toContain("Ideas"));
    await userEvent.keyboard("p3");

    await waitFor(() => expect(backend.pages[IDEAS]).toContain("---\nstatus: blocked\npriority: 3\n---\n"));
    expect(backend.of("set_page").map((c) => c.args.edit)).toEqual([
      { column: "in-progress" },
      { column: "blocked" },
      { priority: 3 },
    ]);
    await waitFor(() => expect(card("Ideas").querySelector("[data-key=priority]")).toHaveClass("chip-plain"));
  });

  it("a ticket moves through its own states", async () => {
    const backend = await board();
    await userEvent.keyboard("llj");
    expect(selectedTitle()).toBe("TICK-001: Board");

    await userEvent.keyboard("ml");
    await waitFor(() => expect(titles("Blocked")).toContain("TICK-001: Board"));
    expect(backend.pages[TICKET]).toContain("---\ntype: ticket\nstate: blocked\n---\n");
  });

  it("x ticks a Page card: it lands in Done with today's Done date", async () => {
    const backend = await board();

    await userEvent.keyboard("x");

    await waitFor(() => expect(titles("Done")).toEqual(["SPEC-001 — Board", "Release notes", "Monday notes"]));
    expect(backend.of("set_page").map((c) => c.args.edit)).toEqual([{ done: true }]);
    expect(backend.pages[SPEC]).toBe("---\ntype: spec\nstate: done\npriority: 1\ndone: 2026-12-24\n---\n# SPEC-001 — Board\n");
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

    await fireEvent.dragStart(card("Grill — round 2"));
    await fireEvent.drop(screen.getByRole("region", { name: "Done this week" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("A grill round moves to Done once its questions are answered");
    expect(backend.of("set_page")).toEqual([]);
  });

  it("<cr> opens the Page card's Page at the top in WRITE, and <C-o> comes back to PLAN", async () => {
    await board();
    await userEvent.keyboard("ll");

    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(pages()[PLAN]));
    expect(editorView().state.selection.main.head).toBe(0);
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

  it("a adds a Page card, awaiting you, as a new Page in the Inbox", async () => {
    const backend = await board();

    await userEvent.keyboard("a");
    await userEvent.type(screen.getByRole("textbox", { name: "New Page card" }), "Call the bank{Enter}");

    await waitFor(() => expect(titles("Awaiting you")).toContain("Call the bank"));
    expect(backend.of("add_page_card").map((c) => c.args)).toEqual([{ space: "notes", title: "Call the bank" }]);
    expect(backend.pages["inbox/Call the bank.md"]).toBe("---\nstatus: awaiting-you\ncreated: 2026-12-24\n---\n# Call the bank\n");
    expect(within(screen.getByRole("main")).getByRole("status")).toHaveTextContent('Added "Call the bank" as inbox/Call the bank.md');
    expect(selectedTitle()).toBe("Call the bank");
  });

  it("Recently modified shows open Page cards from the newest Pages first; r hides it and shows it again", async () => {
    const backend = await board();

    await backend.outside({ "new.md": "---\nstatus: someday\n---\n# From Claude\n" });

    await waitFor(() => expect(titles("Recently modified")[0]).toBe("From Claude"));
    await userEvent.keyboard("r");
    expect(screen.queryByRole("list", { name: "Recently modified" })).toBeNull();
    await userEvent.keyboard("r");
    expect(screen.getByRole("list", { name: "Recently modified" })).toBeInTheDocument();
  });

  it("a click on a Page card opens its Page in WRITE at the top", async () => {
    await board();

    await userEvent.click(card("TICK-001: Board"));

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(pages()[TICKET]));
    expect(editorView().state.selection.main.head).toBe(0);
  });

  it(". opens the selected card's menu: j/k and <cr> pick priority, column, tick or open; <esc> closes it", async () => {
    const backend = await board();
    await userEvent.keyboard("l.");

    const menu = screen.getByRole("menu", { name: "Card menu: Ideas" });
    expect(within(menu).getAllByRole("menuitem").map((i) => i.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "Open <cr>",
      "Priority 1 1",
      "Priority 2 2",
      "Priority 3 3",
      "Awaiting you a",
      "In progress i",
      "Blocked b",
      "To do t",
      "Tick x",
    ]);
    await userEvent.keyboard("j{Enter}");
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
    await userEvent.click(within(menu).getByRole("menuitem", { name: /In progress/ }));

    await waitFor(() => expect(titles("In progress")).toContain("Keymap"));
    expect(backend.of("set_page").map((c) => c.args.edit)).toEqual([{ column: "in-progress" }]);
  });

  it("updates live when the watcher reports a change", async () => {
    const backend = await board();

    await backend.outside({ "inbox/claude.md": "---\nstatus: blocked\npriority: 1\n---\n# Review the diff\n" });

    await waitFor(() => expect(titles("Blocked")).toEqual(["Review the diff", "Keymap"]));
    expect(selectedTitle()).toBe("SPEC-001 — Board");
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
    const ticked = "---\ntype: spec\nstate: done\npriority: 1\ndone: 2026-12-24\n---\n# SPEC-001 — Board\n";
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

  async function todoBoard(extra: Record<string, string> = {}) {
    const backend = fakeBackend(
      { ...pages(), "todo.md": TODOS, "Inbox/ask.md": "* [ ] Ask Sam [status: todo]\n", ...extra },
      { mode: "plan" },
    );
    render(App);
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(2));
    return backend;
  }

  async function personal(extra: Record<string, string> = {}) {
    const backend = await todoBoard(extra);
    await userEvent.keyboard("v");
    await waitFor(() => expect(titles("To do")).toEqual(["Book dentist", "Ask Sam"]));
    return backend;
  }

  it("Agent (the default) is Page cards only; v switches to Personal (todos, one card per line) then All (both)", async () => {
    const backend = await todoBoard();
    expect(titles("To do")).toEqual(["Ideas"]);
    expect(titles("In progress")).toEqual(["Plan — v1", "TICK-001: Board"]);

    await userEvent.keyboard("v");
    await waitFor(() => expect(titles("To do")).toEqual(["Book dentist", "Ask Sam"]));
    expect(titles("Doing")).toEqual(["Paint the shed"]);
    expect(titles("Done")).toEqual(["Buy milk"]);
    expect(screen.queryByRole("list", { name: "Awaiting you" })).toBeNull();
    expect(screen.queryByRole("list", { name: "Blocked" })).toBeNull();
    await openFilters();
    expect(screen.getByRole("combobox", { name: "View" })).toHaveValue("personal");

    await userEvent.keyboard("v");
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(2));
    expect(titles("To do")).toEqual(["Ideas", "Book dentist", "Ask Sam"]);
    expect(titles("In progress")).toEqual(["Plan — v1", "TICK-001: Board", "Paint the shed"]);
    expect(titles("Blocked")).toEqual(["Keymap"]);
    expect(titles("Done")).toEqual(["Release notes", "Monday notes", "Buy milk"]);

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "View" }), "Agent");
    await waitFor(() => expect(titles("To do")).toEqual(["Ideas"]));
    expect(backend.of("board").map((c) => (c.args.filter as { view: string }).view)).toEqual([
      "agent",
      "personal",
      "all",
      "agent",
    ]);
  });

  it("drag, > and x work on todos as line Cards: Doing sets in-progress, x ticks with the Done date", async () => {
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
    expect(backend.of("set_page")).toEqual([]);
  });

  it("<cr> on a todo opens todo.md in WRITE at its line, scrolled into view and highlighted", async () => {
    const filler = Array.from({ length: 60 }, (_, i) => `filler line ${i + 1}`).join("\n");
    const backend = await personal({ "todo.md": `# Todo\n\n${filler}\n\n* [ ] Book dentist\n` });
    void backend;

    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.lines).toBeGreaterThan(60));
    const line = 64;
    expect(editorView().state.doc.lineAt(editorView().state.selection.main.head).number).toBe(line);
    await waitFor(() => expect(editorView().scrollDOM.scrollTop).toBeGreaterThan(0));
    const highlighted = () => Array.from(document.querySelectorAll(".cm-jump-line")).map((l) => l.textContent);
    await waitFor(() => expect(highlighted()).toEqual(["* [ ] Book dentist"]));
  });

  it("a Board read that answers late doesn't replace a newer one", async () => {
    const backend = await todoBoard();
    const before = backend.of("board").length;
    const releaseOld = backend.hold("board");
    await backend.outside({ "inbox/new.md": "---\nstatus: blocked\n---\n# New\n" });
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

  it("G makes the todo's plan if it has none and copies /sw:grill with the plan's absolute path, quoted; P and G are for todos only", async () => {
    const backend = await personal();

    await userEvent.keyboard("G");
    await waitFor(() => expect(backend.system.clipboard).toBe('/sw:grill "/Users/me/notes/inbox/Book dentist.md"'));
    expect(backend.of("make_plan")).toHaveLength(1);
    expect(backend.pages["inbox/Book dentist.md"]).toContain("type: plan");
    await waitFor(() => expect(titles("Done")).toContain("[[inbox/Book dentist]]"));
    // A todo already made into a plan links that plan.
    expect(selectedTitle()).toBe("[[inbox/Book dentist]]");
    backend.system.clipboard = "";
    await userEvent.keyboard("G");
    await waitFor(() => expect(backend.system.clipboard).toBe('/sw:grill "/Users/me/notes/inbox/Book dentist.md"'));
    expect(backend.of("make_plan")).toHaveLength(1);

    await userEvent.keyboard("v");
    // The new plan (a draft) is a Page card awaiting you.
    await waitFor(() => expect(titles("Awaiting you")).toContain("Book dentist"));
    await userEvent.keyboard("hhhhhhkk");
    expect(selectedTitle()).toBe("SPEC-001 — Board");
    await userEvent.keyboard("P");
    expect(await screen.findByRole("alert")).toHaveTextContent("Make plan and Grill with Claude work on todos");
    expect(backend.of("make_plan")).toHaveLength(1);
  });
});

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

    expect(split).toHaveTextContent("round-02");
    expect(split).toHaveTextContent("Q2 of 3");
    expect(split).toHaveTextContent("Done dates?");
    expect(split).toHaveTextContent("suggestion: ISO dates");
    expect(split).toHaveTextContent("why: they sort");
    expect(within(split).getByTestId("grill-counts")).toHaveTextContent("1 answered · 2 open");
    expect(screen.getByRole("textbox", { name: "Answer Q2" })).toHaveFocus();
    expect(split).toHaveAttribute("data-full", "true");
    expect(screen.queryByRole("list", { name: "Awaiting you" })).toBeNull();
    expect(screen.queryByLabelText("Filters")).toBeNull();
    expect(appMode()).toHaveTextContent("PLAN");
  });

  it("<c-s> saves the answer through answer_grill and moves on; <c-y> accepts a suggestion; answering the last goes back to the Board", async () => {
    const { backend } = await openSplit();

    await userEvent.type(screen.getByRole("textbox", { name: "Answer Q2" }), "ISO, always");
    await userEvent.keyboard("{Control>}s{/Control}");

    const q3 = await screen.findByRole("textbox", { name: "Answer Q3" });
    expect(q3).toHaveFocus();
    await waitFor(() => expect(within(screen.getByRole("region", { name: "Grill answers" })).getByTestId("grill-counts")).toHaveTextContent("2 answered · 1 open"));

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
      expect(backend.system.clipboard).toBe('/sw:grill "/Users/me/notes/Projects/slate/plans/v1/plan.md"'),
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

describe("the plans sidebar", () => {
  it("shows each plan with its plan.md, grill rounds with open counts, and tickets with their state", async () => {
    await board();
    const sidebar = screen.getByRole("complementary", { name: "Sidebar" });

    const plans = await within(sidebar).findByRole("list", { name: "Plans" });
    await waitFor(() => expect(within(plans).getByRole("button", { name: /v1/ })).toBeInTheDocument());
    const rows = within(plans)
      .getAllByRole("listitem")
      .map((li) => li.textContent?.replace(/\s+/g, " ").trim());
    expect(rows).toEqual(["v1 active", "plan.md", "grill rounds", "round-02 2 open", "tickets", "TICK-001 doing"]);
    expect(within(plans).getByRole("button", { name: /v1/ })).toHaveAttribute("aria-expanded", "true");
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
    await waitFor(() => expect(treeRows(sidebar)).toContain("TICK-002 todo"));
    expect(document.activeElement).toHaveAttribute("data-path", path);
  });

  it("g adds the plan's next grill round", async () => {
    const backend = await board();
    const sidebar = await onRow(/v1/);

    await userEvent.keyboard("g");

    await waitFor(() => expect(treeRows(sidebar)).toContain("round-03 1 open"));
    expect(backend.of("add_grill_round").map((c) => c.args)).toEqual([{ space: "notes", plan: "Projects/slate/plans/v1" }]);
  });

  it("s cycles the state of the plan or ticket under the cursor", async () => {
    const backend = await board();
    const sidebar = await onRow(/^v1/);

    await userEvent.keyboard("s");
    await waitFor(() => expect(treeRows(sidebar)[0]).toBe("v1 paused"));
    (await within(sidebar).findByRole("button", { name: /TICK-001/ })).focus();
    await userEvent.keyboard("s");
    await waitFor(() => expect(treeRows(sidebar)).toContain("TICK-001 todo"));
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
    for (const k of ["a ticket", "g round", "s state", "? more"]) expect(footer).toHaveTextContent(k);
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
