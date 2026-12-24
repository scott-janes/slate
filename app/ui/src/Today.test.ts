// TODAY, the start screen: the ASCII header, this Space's todos (x
// toggles, a adds, > pushes to tomorrow, P makes a plan, G copies "Grill
// with Claude"), Today (Awaiting you, In progress and Blocked across every
// Space, grouped by Space), recent Pages, Harpoon as an empty state naming
// its ticket, a single-key action per item, the sidebar's todo lists, and
// live updates from any Space.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend, spaceInfo } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const notes = (): Record<string, string> => ({
  "plans/v1/plan.md": "# Plan\n\n* [ ] Review the spec [status: awaiting-you]\n* [ ] Build it [status: in-progress] [priority: 1]\n",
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

/** The item showing `text`, and the key it has. */
function item(text: string) {
  const button = screen.getByText(text).closest("button")!;
  return { button, key: button.querySelector("kbd")!.textContent };
}

/** The todo row showing `title` in the Todos panel. */
const todo = (title: string) =>
  within(screen.getByRole("region", { name: "Todos" }))
    .getByText(title)
    .closest("button")!;
const todoTitles = () =>
  within(screen.getByRole("region", { name: "Todos" }))
    .queryAllByRole("button")
    .map((b) => [b.querySelector("[data-box]")?.textContent, b.querySelector("[data-title]")?.textContent?.trim()]);

function editorView(): EditorView {
  return EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
}

describe("TODAY", () => {
  it("is the start screen: the slate header, then Today across every Space, grouped by Space", async () => {
    await start();

    expect(appMode()).toHaveTextContent("TODAY");
    expect(screen.getByRole("img", { name: "slate" })).toHaveTextContent("|___/_|");
    const today = screen.getByRole("region", { name: "Today" });
    const groups = within(today)
      .getAllByRole("region")
      .map((g) => g.getAttribute("aria-label"));
    expect(groups).toEqual(["notes", "work"]);

    const here = within(today).getByRole("region", { name: "notes" });
    expect(within(within(here).getByRole("list", { name: "Awaiting you" })).getByText("Review the spec")).toBeInTheDocument();
    expect(within(within(here).getByRole("list", { name: "In progress" })).getByText("Build it")).toBeInTheDocument();
    expect(within(within(here).getByRole("list", { name: "Blocked" })).getByText("Renew the cert")).toBeInTheDocument();
    expect(within(today).queryByText("Shipped")).toBeNull();
    const there = within(today).getByRole("region", { name: "work" });
    expect(within(there).getByText("Answer Dana")).toBeInTheDocument();
    expect(within(there).getByText("P2")).toHaveClass("chip-outlined");
  });

  it("names TICK-011 for Harpoon, and lists recent Pages", async () => {
    await start();

    expect(screen.getByRole("region", { name: "Harpoon" })).toHaveTextContent("TICK-011");
    const recent = within(screen.getByRole("region", { name: "Recent Pages" }))
      .getAllByRole("button")
      .map((b) => b.getAttribute("data-path"));
    expect(recent).toEqual(["todo.md", "scratch.md", "inbox/later.md", "plans/v1/plan.md"]);
  });

  it("gives every Card and Page its own key, in order, keeping a, x and t for todos", async () => {
    await start();

    expect(
      ["Review the spec", "Build it", "Renew the cert", "Answer Dana", "todo.md", "scratch.md"].map((t) => item(t).key),
    ).toEqual(["s", "d", "f", "g", "w", "e"]);
  });

  it("an item's key opens its Card's Page at its line in WRITE; <C-o> comes back to TODAY", async () => {
    await start();

    await userEvent.keyboard(item("Build it").key!);

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(notes()["plans/v1/plan.md"]));
    expect(editorView().state.doc.lineAt(editorView().state.selection.main.head).number).toBe(4);

    await userEvent.keyboard("{Control>}o{/Control}");
    expect(appMode()).toHaveTextContent("TODAY");
  });

  it("a Card in another Space brings that Space's window forward", async () => {
    const backend = await start();

    await userEvent.keyboard(item("Answer Dana").key!);

    await waitFor(() => expect(backend.of("open_space").map((c) => c.args)).toEqual([{ name: "work" }]));
    expect(appMode()).toHaveTextContent("TODAY");
    expect(screen.getByText(/Answer Dana is in work/)).toBeInTheDocument();
  });

  it("a recent Page's key opens it in WRITE", async () => {
    await start();

    await userEvent.keyboard(item("scratch.md").key!);

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe("# Scratch\n"));
  });

  it("j/k move through the items, todos first, and <cr> opens the one under the cursor", async () => {
    await start();
    expect(todo("Book dentist")).toHaveAttribute("aria-current", "true");

    await userEvent.keyboard("jjjjjk");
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
    const there = within(screen.getByRole("region", { name: "Today" })).getByRole("region", { name: "work" });
    await waitFor(() => expect(within(there).getByRole("list", { name: "Blocked" })).toHaveTextContent("Book a room"));
    expect(within(there).getByRole("list", { name: "In progress" })).toHaveTextContent("Answer Dana");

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

    expect(todoTitles()).toEqual([
      ["[ ]", "Book dentist"],
      ["[ ]", "Draft slate modes"],
      ["[x]", "Buy milk"],
    ]);
    expect(todo("Draft slate modes").querySelector("[data-key=priority]")).toHaveTextContent("P1");
    expect(todo("Book dentist").querySelector("kbd")).toBeNull();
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

    expect(backend.of("set_card").map((c) => c.args.edit)).toEqual([{ done: true }, { done: false }]);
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

  it("> pushes the todo under the cursor to tomorrow, off today's list", async () => {
    const backend = await start();

    await userEvent.keyboard(">");

    await waitFor(() => expect(todoTitles().map(([, t]) => t)).toEqual(["Draft slate modes", "Buy milk"]));
    expect(backend.of("push_todo").map((c) => c.args)).toEqual([{ space: "notes", id: "todo.md:3:* [ ] Book dentist" }]);
    expect(backend.pagesOf("notes")["todo.md"]).toContain("* [ ] Book dentist [due: 2026-12-25]\n");
    expect(screen.getByRole("region", { name: "Todos" })).toHaveTextContent("2 upcoming");
  });

  it("P makes a plan from the todo (ticking it, linked); G copies /sw:grill with its link", async () => {
    const backend = await start();

    await userEvent.keyboard("j");
    await userEvent.keyboard("G");
    await waitFor(() =>
      expect(backend.system.clipboard).toBe("/sw:grill slate://notes/open/todo Draft slate modes"),
    );
    await userEvent.keyboard("P");

    await waitFor(() => expect(todo("[[inbox/Draft slate modes]]")).toBeInTheDocument());
    expect(backend.of("make_plan").map((c) => c.args)).toEqual([{ space: "notes", id: "todo.md:4:* [ ] Draft slate modes [priority: 1]" }]);
    expect(backend.pagesOf("notes")["inbox/Draft slate modes.md"]).toContain("type: plan");
    expect(screen.getByText(/Made the plan inbox\/Draft slate modes.md/)).toBeInTheDocument();
  });

  it("the todo keys do nothing on a Card or a Page", async () => {
    const backend = await start();

    await userEvent.keyboard("jjj");
    expect(item("Review the spec").button).toHaveAttribute("aria-current", "true");
    await userEvent.keyboard("x>PG");

    expect(backend.of("set_card")).toEqual([]);
    expect(backend.of("push_todo")).toEqual([]);
    expect(backend.of("make_plan")).toEqual([]);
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
    expect(rowTexts(done)).toEqual(["✓ Buy milk notes"]);
    within(done).getAllByRole("button")[0].focus();
    await userEvent.keyboard("x");
    await waitFor(() => expect(backend.pagesOf("notes")["todo.md"]).toContain("* [ ] Buy milk\n"));
  });

  it("follows changes in any Space", async () => {
    const backend = await start();
    await waitFor(() => expect(rowTexts(lists())).toHaveLength(2));

    await backend.outside({ "todo.md": "* [ ] Work todo\n* [x] Sent it [done: 2026-12-24]\n" }, "work");

    await waitFor(() => expect(rowTexts(lists())).toEqual(["notes/todo.md 1/3", "work/todo.md 1/2"]));
  });
});
