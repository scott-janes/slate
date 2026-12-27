// TODAY, the start screen (as ModeToday): a one-line header with the
// core's date and the counts, this Space's todos (x toggles, a adds, T pushes to tomorrow, P makes
// a plan, G makes the plan if needed and copies "Grill with Claude"), and
// beside them two titled sections, Awaiting you and Doing / Blocked (across
// every Space, grouped by Space), with Harpoon under them once something is
// pinned, then recent Pages;
// one navigation scheme (j/k and <cr>, or a click; a right-click opens the
// row's menu), todos first; the sidebar's todo lists (a
// adds, d deletes, > pushes); and live updates from any Space.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { defaultSettings, fakeBackend, spaceInfo } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const notes = (): Record<string, string> => ({
  "plans/v1/work.md": "# Plan\n\n* [ ] Review the spec [status: awaiting-you]\n* [ ] Build it [status: in-progress] [priority: 1]\n",
  "inbox/later.md": "* [ ] Renew the cert [status: blocked]\n* [x] Shipped [status: awaiting-you] [done: 2026-12-24]\n",
  "scratch.md": "# Scratch\n",
  "todo.md": TODOS,
});

const TODOS =
  "# Todo\n\n* [ ] Book dentist\n* [ ] Draft slate modes [priority: 1]\n* [ ] Plan the trip [due: 2026-12-28]\n* [x] Buy milk [done: 2026-12-24]\n";

const work = {
  "inbox/dana.md": "* [ ] Answer Dana [status: awaiting-you] [priority: 2]\n",
  "todo.md": "* [ ] Work todo\n",
};

const appMode = () => screen.getByTestId("status-app-mode");

async function start() {
  const backend = fakeBackend(notes(), {
    mode: "today",
    spaces: [spaceInfo("notes", { default: true }), spaceInfo("work"), spaceInfo("gone", { exists: false })],
    spacePages: { work },
  });
  render(App);
  await screen.findByText("Review the spec");
  return backend;
}

/** The item showing `text`. */
function item(text: string) {
  return { button: screen.getByText(text).closest("button")! };
}

/** The todo row showing `title` in the Todos panel. */
const todo = (title: string) =>
  within(screen.getByRole("region", { name: "Todos" }))
    .getByText(title)
    .closest("button")!;
const todoTitles = () =>
  within(screen.getByRole("region", { name: "Todos" }))
    .queryAllByRole("button")
    .filter((b) => b.querySelector("[data-title]"))
    .map((b) => [b.querySelector("[data-box]")?.textContent, b.querySelector("[data-title]")?.textContent?.trim()]);

function editorView(): EditorView {
  return EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
}

describe("TODAY", () => {
  it("is the start screen: a one-line header with the core's date and the counts, then Awaiting you across every Space, grouped by Space", async () => {
    await start();

    expect(appMode()).toHaveTextContent("TODAY");
    // No banner: one line says the date and the counts, its buttons beside them.
    expect(screen.queryByRole("img", { name: "slate" })).toBeNull();
    // The fake's core clock says 2026-12-24, whatever the machine's says.
    await waitFor(() => expect(screen.getByTestId("today-date")).toHaveTextContent("Thursday 24 December"));
    const header = screen.getByTestId("today-header");
    expect(header).toHaveTextContent(/Thursday 24 December · notes · 1 of 3 done · \d+ awaiting you/);
    expect(within(header).getByRole("button", { name: "New Page" })).toBeInTheDocument();
    const today = screen.getByRole("region", { name: "Awaiting you" });
    const groups = within(today)
      .getAllByRole("region")
      .map((g) => g.getAttribute("aria-label"));
    expect(groups).toEqual(["notes", "work"]);

    const here = within(today).getByRole("region", { name: "notes" });
    expect(within(within(here).getByRole("list", { name: "Awaiting you" })).getByText("Review the spec")).toBeInTheDocument();
    const active = within(screen.getByRole("region", { name: "Doing / Blocked" })).getByRole("region", { name: "notes" });
    expect(within(within(active).getByRole("list", { name: "Doing" })).getByText("Build it")).toBeInTheDocument();
    expect(within(within(active).getByRole("list", { name: "Blocked" })).getByText("Renew the cert")).toBeInTheDocument();
    expect(within(today).queryByText("Shipped")).toBeNull();
    const there = within(today).getByRole("region", { name: "work" });
    expect(within(there).getByText("Answer Dana")).toBeInTheDocument();
    // Only P1 shows, as on a compact Board card: P2 and P3 would crowd the row.
    expect(within(there).queryByText("P2")).toBeNull();
    expect(within(within(active).getByRole("list", { name: "Doing" })).getByText("P1")).toBeInTheDocument();
  });

  it("lists the Page cards awaiting you (the Board's Awaiting you) first, with their type and the Board's action label; <cr> opens the Page", async () => {
    const backend = fakeBackend(
      {
        ...notes(),
        "plans/v2/plan.md": "---\ntype: plan\nstate: draft\n---\n# Plan v2\n\n* [x] one\n* [ ] two\n",
        "plans/v2/tickets/TICK-009.md": "---\ntype: ticket\nstate: todo\n---\n# TICK-009\n",
        "plans/v2/grill/round-03.md":
          "---\ntype: grill-round\nstatus: awaiting-you\n---\n# R\n\n* [ ] **Q1 — A?**\n  * answer:\n* [ ] **Q2 — B?**\n  * answer:\n",
      },
      { mode: "today" },
    );
    render(App);
    await screen.findByText("Plan v2");

    const awaitingYou = within(screen.getByRole("region", { name: "Awaiting you" }));
    const awaiting = within(within(awaitingYou.getByRole("region", { name: "notes" })).getByRole("list", { name: "Awaiting you" }));
    const rows = awaiting.getAllByRole("button");
    expect(rows.map((r) => r.querySelector("[data-title]")?.textContent)).toEqual(["Grill: Plan v2 #3", "Plan v2", "Review the spec"]);
    expect(within(rows[1]).getByText("plan")).toHaveAttribute("data-key", "kind");
    expect(within(rows[0]).getByTestId("action")).toHaveTextContent("Answer 2 questions");
    expect(within(rows[1]).getByTestId("action")).toHaveTextContent("Review plan");
    expect(screen.queryByText("TICK-009")).toBeNull();
    expect(backend.of("today")).not.toEqual([]);

    await userEvent.keyboard("jjjj");
    expect(rows[1]).toHaveAttribute("aria-current", "true");
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toContain("# Plan v2"));
  });

  it("<cr> on an Awaiting you card does its action, as on the Board: a grill round full screen, a spec to approve, a ticket in REVIEW", async () => {
    const backend = fakeBackend(
      {
        ...notes(),
        "plans/v2/plan.md": "---\ntype: plan\nstate: active\n---\n# Plan v2\n",
        "plans/v2/spec/SPEC-002.md": "---\ntype: spec\nstate: draft\n---\n# SPEC-002 — CSV\n\nParse it.\n",
        "plans/v2/tickets/TICK-011.md": "---\ntype: ticket\nstate: review\n---\n# TICK-011\n",
        "plans/v2/grill/round-03.md":
          "---\ntype: grill-round\nstatus: awaiting-you\n---\n# R\n\n* [ ] **Q1 — A?**\n  * answer:\n",
      },
      { mode: "today", git: { branch: "main", uncommitted: 0, pages: [] } },
    );
    render(App);
    await screen.findByText("SPEC-002 — CSV");
    const awaiting = () =>
      within(
        within(within(screen.getByRole("region", { name: "Awaiting you" })).getByRole("region", { name: "notes" })).getByRole("list", {
          name: "Awaiting you",
        }),
      );
    const open = async (title: string) => {
      await userEvent.click(awaiting().getByText(title));
    };

    await open("Grill: Plan v2 #3");
    expect(await screen.findByRole("region", { name: "Grill answers" })).toBeInTheDocument();
    expect(appMode()).toHaveTextContent("TODAY");
    await userEvent.keyboard("{Escape}{Escape}");
    await waitFor(() => expect(screen.queryByRole("region", { name: "Grill answers" })).toBeNull());

    await open("SPEC-002 — CSV");
    const approve = await screen.findByRole("region", { name: "Approve spec" });
    await waitFor(() => expect(within(approve).getByTestId("spec-text")).toHaveTextContent("Parse it."));
    await userEvent.keyboard("a");
    await waitFor(() => expect(backend.of("approve_spec").map((c) => c.args.path)).toEqual(["plans/v2/spec/SPEC-002.md"]));
    await waitFor(() => expect(screen.queryByRole("region", { name: "Approve spec" })).toBeNull());

    await open("TICK-011");
    await waitFor(() => expect(appMode()).toHaveTextContent("REVIEW"));
    await waitFor(() => expect(backend.of("review_diff").map((c) => c.args.path)).toContain("plans/v2/tickets/TICK-011.md"));
  });

  it("Doing and Blocked are the Board's: Page cards first, a line Card on a Page card's Page not again", async () => {
    fakeBackend(
      {
        "plans/v2/plan.md": "---\ntype: plan\nstate: active\n---\n# Plan v2\n\n* [ ] Step [status: in-progress]\n",
        "plans/v2/tickets/TICK-009.md": "---\ntype: ticket\nstate: blocked\n---\n# TICK-009\n",
        "inbox/loose.md": "* [ ] Loose [status: in-progress]\n",
      },
      { mode: "today" },
    );
    render(App);
    await screen.findByText("Plan v2");

    const here = within(within(screen.getByRole("region", { name: "Doing / Blocked" })).getByRole("region", { name: "notes" }));
    const titles = (list: string) =>
      within(here.getByRole("list", { name: list }))
        .getAllByRole("button")
        .map((b) => b.querySelector("[data-title]")?.textContent);
    expect(titles("Doing")).toEqual(["Plan v2", "Loose"]);
    expect(titles("Blocked")).toEqual(["TICK-009"]);
  });

  it("has one hint place: 6 keys and ? more", async () => {
    fakeBackend(notes(), { mode: "today" });
    render(App);
    const start = await screen.findByLabelText("Start keys");
    expect(screen.queryByLabelText("Todo keys")).toBeNull();
    expect(start.querySelectorAll(".hint-key[title]").length).toBeLessThanOrEqual(8);
    expect(start).toHaveTextContent("? more");
  });

  it("the Capture button's tooltip shows the quick-capture shortcut from the settings", async () => {
    const settings = defaultSettings();
    settings.keys.shortcuts["quick-capture"] = "cmd+alt+k";
    fakeBackend(notes(), { mode: "today", settings });
    render(App);

    const capture = await screen.findByRole("button", { name: "Capture" });
    await waitFor(() => expect(capture).toHaveAttribute("title", "Quick capture (⌘⌥K)"));
  });

  it("puts Awaiting you and Doing / Blocked beside the todos (no Harpoon without pins), and lists recent Pages", async () => {
    await start();

    const side = screen.getByRole("region", { name: "Awaiting you" }).parentElement!;
    expect(side.parentElement).toBe(screen.getByRole("region", { name: "Todos" }).parentElement);
    expect([...side.children].map((c) => c.getAttribute("aria-label"))).toEqual(["Awaiting you", "Doing / Blocked"]);
    expect(screen.queryByRole("region", { name: "Harpoon" })).toBeNull();
    expect(screen.queryByRole("region", { name: "Today" })).toBeNull();
    const recent = within(screen.getByRole("region", { name: "Recent Pages" }))
      .getAllByRole("button")
      .map((b) => b.getAttribute("data-path"));
    expect(recent).toEqual(["todo.md", "scratch.md", "inbox/later.md", "plans/v1/work.md"]);
  });

  it("has one navigation scheme: no letter on any row, and a letter that was a row's opens nothing", async () => {
    const backend = await start();

    expect(document.querySelector("kbd.today-key")).toBeNull();
    await userEvent.keyboard("sdfgw");
    expect(appMode()).toHaveTextContent("TODAY");
    expect(backend.of("read_page")).toEqual([]);
    expect(backend.of("open_space")).toEqual([]);
  });

  it("a click on a Card opens its Page at its line in WRITE; <C-o> comes back to TODAY", async () => {
    await start();

    await userEvent.click(item("Build it").button);

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(notes()["plans/v1/work.md"]));
    expect(editorView().state.doc.lineAt(editorView().state.selection.main.head).number).toBe(4);

    await userEvent.keyboard("{Control>}o{/Control}");
    expect(appMode()).toHaveTextContent("TODAY");
  });

  it("a Card in another Space brings that Space's window forward", async () => {
    const backend = await start();

    await userEvent.click(item("Answer Dana").button);

    await waitFor(() => expect(backend.of("open_space").map((c) => c.args)).toEqual([{ name: "work" }]));
    expect(appMode()).toHaveTextContent("TODAY");
    expect(screen.getByText(/Answer Dana is in work/)).toBeInTheDocument();
  });

  it("a click on a recent Page opens it in WRITE", async () => {
    await start();

    await userEvent.click(item("scratch.md").button);

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe("# Scratch\n"));
  });

  it("j/k move through the items, todos first, and <cr> opens the one under the cursor", async () => {
    await start();
    expect(todo("Book dentist")).toHaveAttribute("aria-current", "true");

    // Todos, then every Space's Awaiting you, then Doing / Blocked.
    await userEvent.keyboard("jjjjjjk");
    expect(item("Build it").button).toHaveAttribute("aria-current", "true");
    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    expect(editorView().state.doc.lineAt(editorView().state.selection.main.head).number).toBe(4);
  });

  it("n makes a new Page and opens it", async () => {
    const backend = await start();

    await userEvent.keyboard("n");
    await userEvent.type(screen.getByRole("textbox", { name: "New Page" }), "inbox/idea{Enter}");

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    expect(backend.of("create_page").map((c) => c.args)).toEqual([{ space: "notes", path: "inbox/idea.md" }]);
  });

  it("updates live when any Space changes, this one or another", async () => {
    const backend = await start();

    await backend.outside({ "inbox/dana.md": "* [ ] Answer Dana [status: in-progress]\n* [ ] Book a room [status: blocked]\n" }, "work");
    const there = within(screen.getByRole("region", { name: "Doing / Blocked" })).getByRole("region", { name: "work" });
    await waitFor(() => expect(within(there).getByRole("list", { name: "Blocked" })).toHaveTextContent("Book a room"));
    expect(within(there).getByRole("list", { name: "Doing" })).toHaveTextContent("Answer Dana");

    await backend.outside({ "new.md": "* [ ] From Claude [status: awaiting-you]\n" });
    expect(await screen.findByText("From Claude")).toBeInTheDocument();
    await waitFor(() =>
      expect(within(screen.getByRole("region", { name: "Recent Pages" })).getAllByRole("button")[0]).toHaveAttribute(
        "data-path",
        "new.md",
      ),
    );
  });
});

describe("TODAY's todos", () => {
  it("lists this Space's todos for today in file order, then those done today; upcoming ones wait", async () => {
    await start();
    await waitFor(() => expect(todoTitles()).toHaveLength(3));

    expect(todoTitles()).toEqual([
      ["[ ]", "Book dentist"],
      ["[ ]", "Draft slate modes"],
      ["[x]", "Buy milk"],
    ]);
    expect(todo("Draft slate modes").querySelector("[data-key=priority]")).toHaveTextContent("P1");
    expect(screen.getByRole("region", { name: "Todos" })).toHaveTextContent("1 upcoming");
    expect(screen.getByText(/1 of 3 done/)).toBeInTheDocument();
  });

  it("x ticks the todo under the cursor with its Done date, and unticks a done one", async () => {
    const backend = await start();

    await userEvent.keyboard("x");
    await waitFor(() => expect(todoTitles().map(([box]) => box)).toEqual(["[ ]", "[x]", "[x]"]));
    expect(backend.pagesOf("notes")["todo.md"]).toContain("* [x] Book dentist [done: 2026-12-24]\n");
    await userEvent.keyboard("jjx");
    await waitFor(() => expect(backend.pagesOf("notes")["todo.md"]).toContain("* [ ] Buy milk\n"));

    expect(backend.of("set_task").map((c) => c.args.edit)).toEqual([{ done: true }, { done: false }]);
  });

  it("a (or t) adds a todo to todo.md", async () => {
    const backend = await start();

    await userEvent.keyboard("a");
    await userEvent.type(screen.getByRole("textbox", { name: "New todo" }), "Call the bank{Enter}");
    await waitFor(() => expect(todo("Call the bank")).toBeInTheDocument());
    await userEvent.keyboard("t");
    await userEvent.type(screen.getByRole("textbox", { name: "New todo" }), "Water the plants{Enter}");
    await waitFor(() => expect(todo("Water the plants")).toBeInTheDocument());

    expect(backend.of("add_todo").map((c) => c.args)).toEqual([
      { space: "notes", title: "Call the bank" },
      { space: "notes", title: "Water the plants" },
    ]);
    expect(backend.pagesOf("notes")["todo.md"]).toBe(`${TODOS}* [ ] Call the bank\n* [ ] Water the plants\n`);
  });

  it("T pushes the todo under the cursor to tomorrow, off today's list", async () => {
    const backend = await start();

    await userEvent.keyboard("T");

    await waitFor(() => expect(todoTitles().map(([, t]) => t)).toEqual(["Draft slate modes", "Buy milk"]));
    expect(backend.of("push_todo").map((c) => c.args)).toEqual([{ space: "notes", id: "todo.md:3:* [ ] Book dentist" }]);
    expect(backend.pagesOf("notes")["todo.md"]).toContain("* [ ] Book dentist [due: 2026-12-25]\n");
    expect(screen.getByRole("region", { name: "Todos" })).toHaveTextContent("2 upcoming");
  });

  it("P makes a plan from the todo (ticking it, linked)", async () => {
    const backend = await start();

    await userEvent.keyboard("j");
    await userEvent.keyboard("P");

    await waitFor(() => expect(todo("[[inbox/Draft slate modes]]")).toBeInTheDocument());
    expect(backend.of("make_plan").map((c) => c.args)).toEqual([{ space: "notes", id: "todo.md:4:* [ ] Draft slate modes [priority: 1]" }]);
    expect(backend.pagesOf("notes")["inbox/Draft slate modes.md"]).toContain("type: plan");
    expect(screen.getByText(/Made the plan inbox\/Draft slate modes.md/)).toBeInTheDocument();
  });

  it("G makes the todo's plan, then copies /sw:grill with the plan's absolute path, quoted; on a plan's todo it only copies", async () => {
    const backend = await start();

    await userEvent.keyboard("j");
    await userEvent.keyboard("G");

    await waitFor(() =>
      expect(backend.system.clipboard).toBe('/sw:grill "/Users/me/notes/inbox/Draft slate modes.md"'),
    );
    await waitFor(() => expect(todo("[[inbox/Draft slate modes]]")).toBeInTheDocument());
    expect(backend.of("make_plan")).toHaveLength(1);
    backend.system.clipboard = "";
    // The done plan todo now sits after Buy milk's open neighbours.
    await userEvent.keyboard("{Escape}");
    const at = todoTitles().findIndex(([, t]) => t === "[[inbox/Draft slate modes]]");
    await userEvent.keyboard("kkkkk" + "j".repeat(at) + "G");
    await waitFor(() =>
      expect(backend.system.clipboard).toBe('/sw:grill "/Users/me/notes/inbox/Draft slate modes.md"'),
    );
    expect(backend.of("make_plan")).toHaveLength(1);
  });

  it("the todo keys do nothing on a Card or a Page", async () => {
    const backend = await start();

    await userEvent.keyboard("jjj");
    expect(item("Review the spec").button).toHaveAttribute("aria-current", "true");
    await userEvent.keyboard("x>PG");

    expect(backend.of("set_task")).toEqual([]);
    expect(backend.of("push_todo")).toEqual([]);
    expect(backend.of("make_plan")).toEqual([]);
  });

  it("a right-click on a todo opens its menu: the todo keys, each with its key; an item runs what its key runs", async () => {
    const backend = await start();

    await userEvent.pointer({ keys: "[MouseRight]", target: todo("Draft slate modes") });
    const menu = await screen.findByRole("menu", { name: "Today menu: Draft slate modes" });
    expect(within(menu).getAllByRole("menuitem").map((i) => i.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "Open <cr>",
      "Toggle x",
      "Tomorrow T",
      "Plan P",
      "Grill G",
    ]);
    expect(todo("Draft slate modes")).toHaveAttribute("aria-current", "true");
    await userEvent.click(within(menu).getByRole("menuitem", { name: /Toggle/ }));

    await waitFor(() => expect(backend.pagesOf("notes")["todo.md"]).toContain("* [x] Draft slate modes [priority: 1] [done: 2026-12-24]\n"));
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("a right-click on a Card or a recent Page offers Open (<cr>)", async () => {
    await start();

    await userEvent.pointer({ keys: "[MouseRight]", target: item("scratch.md").button });
    const menu = await screen.findByRole("menu", { name: "Today menu: scratch.md" });
    expect(within(menu).getAllByRole("menuitem").map((i) => i.textContent?.replace(/\s+/g, " ").trim())).toEqual(["Open <cr>"]);
    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe("# Scratch\n"));
  });

  it("<cr> on a todo opens todo.md at its line in WRITE", async () => {
    await start();

    await userEvent.keyboard("j{Enter}");

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(TODOS));
    expect(editorView().state.doc.lineAt(editorView().state.selection.main.head).number).toBe(4);
  });

  it("updates live when Claude edits todo.md", async () => {
    const backend = await start();

    await backend.outside({ "todo.md": `${TODOS}* [ ] From Claude\n` });

    await waitFor(() => expect(todo("From Claude")).toBeInTheDocument());
  });
});

describe("the TODAY sidebar", () => {
  const sidebar = () => screen.getByRole("complementary", { name: "Sidebar" });
  const lists = () => within(sidebar()).getByRole("list", { name: "Todo lists" });
  const rowTexts = (list: HTMLElement) =>
    within(list)
      .getAllByRole("button")
      .map((b) => b.textContent?.replace(/\s+/g, " ").trim());

  it("lists every Space's todo list with today's done count, then this Space's upcoming todos", async () => {
    await start();

    expect(screen.getByRole("tab", { name: "Lists", selected: true })).toBeInTheDocument();
    await waitFor(() => expect(rowTexts(lists())).toEqual(["notes/todo.md 1/3", "work/todo.md 0/1"]));
    const upcoming = within(sidebar()).getByRole("list", { name: "Upcoming" });
    expect(rowTexts(upcoming)).toEqual(["Plan the trip 12-28"]);
  });

  it("<cr> on this Space's list opens todo.md in WRITE; another Space's brings its window forward", async () => {
    const backend = await start();
    await waitFor(() => expect(rowTexts(lists())).toHaveLength(2));

    within(lists()).getByRole("button", { name: /work/ }).focus();
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(backend.of("open_space").map((c) => c.args)).toEqual([{ name: "work" }]));

    within(lists()).getByRole("button", { name: /notes/ }).focus();
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(TODOS));
  });

  it("> shows Done: what was ticked today in every Space; x there unticks one of this Space's", async () => {
    const backend = await start();
    await waitFor(() => expect(rowTexts(lists())).toHaveLength(2));
    within(lists()).getAllByRole("button")[0].focus();

    await userEvent.keyboard(">");

    expect(screen.getByRole("tab", { name: "Done", selected: true })).toBeInTheDocument();
    const done = await within(sidebar()).findByRole("list", { name: "Done today" });
    expect(rowTexts(done)).toEqual(["Buy milk notes"]);
    within(done).getAllByRole("button")[0].focus();
    await userEvent.keyboard("x");
    await waitFor(() => expect(backend.pagesOf("notes")["todo.md"]).toContain("* [ ] Buy milk\n"));
  });

  it("a adds a todo to this Space's todo.md", async () => {
    const backend = await start();
    await waitFor(() => expect(rowTexts(lists())).toHaveLength(2));
    within(lists()).getAllByRole("button")[0].focus();

    await userEvent.keyboard("a");
    await userEvent.type(within(sidebar()).getByRole("textbox", { name: "New todo" }), "Ring Sam{Enter}");

    await waitFor(() => expect(rowTexts(lists())).toEqual(["notes/todo.md 1/4", "work/todo.md 0/1"]));
    expect(backend.of("add_todo").map((c) => c.args)).toEqual([{ space: "notes", title: "Ring Sam" }]);
    await waitFor(() => expect(todo("Ring Sam")).toBeInTheDocument());
  });

  it("d deletes the todo under the cursor once confirmed with y; n keeps it", async () => {
    const backend = await start();
    const upcoming = await within(sidebar()).findByRole("list", { name: "Upcoming" });
    within(upcoming).getAllByRole("button")[0].focus();

    await userEvent.keyboard("d");
    expect(within(sidebar()).getByRole("alertdialog", { name: "Delete todo" })).toHaveTextContent("Delete Plan the trip?");
    await userEvent.keyboard("n");
    expect(backend.of("delete_todo")).toEqual([]);
    within(upcoming).getAllByRole("button")[0].focus();
    await userEvent.keyboard("dy");

    await waitFor(() => expect(backend.pagesOf("notes")["todo.md"]).not.toContain("Plan the trip"));
    expect(backend.of("delete_todo").map((c) => c.args)).toEqual([{ space: "notes", id: "todo.md:5:* [ ] Plan the trip [due: 2026-12-28]" }]);
    await waitFor(() => expect(within(sidebar()).getByRole("list", { name: "Upcoming" })).toHaveTextContent("Nothing pushed to later."));
  });

  it("T on a todo pushes it to tomorrow; > always switches the source, on a todo too", async () => {
    const backend = await start();
    const upcoming = await within(sidebar()).findByRole("list", { name: "Upcoming" });
    within(upcoming).getAllByRole("button")[0].focus();

    await userEvent.keyboard("T");

    await waitFor(() => expect(backend.pagesOf("notes")["todo.md"]).toContain("* [ ] Plan the trip [due: 2026-12-25]\n"));
    expect(screen.getByRole("tab", { name: "Lists", selected: true })).toBeInTheDocument();
    await waitFor(() => expect(rowTexts(within(sidebar()).getByRole("list", { name: "Upcoming" }))).toEqual(["Plan the trip 12-25"]));

    within(within(sidebar()).getByRole("list", { name: "Upcoming" })).getAllByRole("button")[0].focus();
    await userEvent.keyboard(">");
    expect(screen.getByRole("tab", { name: "Done", selected: true })).toBeInTheDocument();
    expect(backend.pagesOf("notes")["todo.md"]).toContain("* [ ] Plan the trip [due: 2026-12-25]\n");
  });

  it("has no footer of its own: TODAY's names its keys", async () => {
    await start();

    expect(within(sidebar()).queryByRole("note", { name: "Sidebar keys" })).toBeNull();
    const footer = screen.getByRole("note", { name: "Start keys" });
    for (const k of ["a add", "x toggle", "T tomorrow", "? more"]) expect(footer).toHaveTextContent(k);
  });

  it("follows changes in any Space", async () => {
    const backend = await start();
    await waitFor(() => expect(rowTexts(lists())).toHaveLength(2));

    await backend.outside({ "todo.md": "* [ ] Work todo\n* [x] Sent it [done: 2026-12-24]\n" }, "work");

    await waitFor(() => expect(rowTexts(lists())).toEqual(["notes/todo.md 1/3", "work/todo.md 1/2"]));
  });
});
