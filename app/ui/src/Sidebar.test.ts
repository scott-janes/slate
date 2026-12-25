// The expanding sidebar (neo-tree style): a rail when collapsed, SPC e to
// expand it, content per app mode, WRITE's Files / Buffers / Git sources
// switched with < and >, inline keys for Page files (through slate-core
// commands), and SPC z zen.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend, spaceInfo } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const sidebar = () => screen.getByRole("complementary", { name: "Sidebar" });
const tree = () => screen.queryByRole("tree", { name: "Pages" });

async function openPage(name: string) {
  await userEvent.click(await screen.findByRole("button", { name }));
  const content = await waitFor(() => {
    const content = document.querySelector(".cm-content");
    if (!content) throw new Error("no editor yet");
    return content as HTMLElement;
  });
  content.focus();
  return content;
}

/** Focuses the sidebar row for `path` (a Page or a folder). */
function focusRow(path: string) {
  const row = sidebar().querySelector<HTMLElement>(`[data-path="${path}"]`);
  if (!row) throw new Error(`no row ${path}`);
  row.focus();
}

const rows = () =>
  Array.from(sidebar().querySelectorAll<HTMLElement>("[data-path]")).map((r) => r.getAttribute("data-path"));

describe("the sidebar", () => {
  it("starts expanded on Files; SPC e collapses it to the rail and expands it again", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");
    expect(sidebar()).toHaveAttribute("data-expanded", "true");
    expect(screen.getByRole("tab", { name: "Files", selected: true })).toBeInTheDocument();

    await userEvent.keyboard(" e");

    expect(sidebar()).toHaveAttribute("data-expanded", "false");
    expect(tree()).toBeNull();
    expect(within(sidebar()).getByRole("toolbar", { name: "Sidebar rail" })).toBeInTheDocument();

    await userEvent.keyboard(" e");
    expect(sidebar()).toHaveAttribute("data-expanded", "true");
    expect(tree()).toBeInTheDocument();
  });

  it("a rail button expands the sidebar on its source", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");
    await userEvent.keyboard(" e");

    await userEvent.click(within(sidebar()).getByRole("button", { name: "Buffers" }));

    expect(sidebar()).toHaveAttribute("data-expanded", "true");
    expect(screen.getByRole("tab", { name: "Buffers", selected: true })).toBeInTheDocument();
  });

  it("shows what the mode registers: WRITE's sources, and every other mode's", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");

    await userEvent.keyboard(" 2");

    expect(tree()).toBeNull();
    expect(screen.getByRole("tab", { name: "Plans", selected: true })).toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: "Files" })).toBeNull();

    await userEvent.keyboard(" 3");
    expect(screen.getByRole("tab", { name: "Changed", selected: true })).toBeInTheDocument();
    await userEvent.keyboard(" 4");
    expect(screen.getByRole("tab", { name: "Dashboards", selected: true })).toBeInTheDocument();
    await userEvent.keyboard(" 5");
    expect(screen.getByRole("tab", { name: "Lists", selected: true })).toBeInTheDocument();

    await userEvent.keyboard(" 1");
    expect(tree()).toBeInTheDocument();
  });

  it("< and > switch between Files, Buffers (Pages opened here), Git (uncommitted Pages), Pins, Backlinks and Similar", async () => {
    fakeBackend(
      { "a.md": "A\n", "b.md": "B\n", "plans/c.md": "C\n" },
      {
        git: {
          branch: "main",
          uncommitted: 2,
          pages: [
            { path: "a.md", status: "modified" },
            { path: "plans/new.md", status: "new" },
          ],
        },
      },
    );
    render(App);
    await openPage("b");
    await openPage("a");
    focusRow("a.md");

    await userEvent.keyboard(">");
    expect(screen.getByRole("tab", { name: "Buffers", selected: true })).toBeInTheDocument();
    expect(rows()).toEqual(["a.md", "b.md"]);

    await userEvent.keyboard(">");
    expect(screen.getByRole("tab", { name: "Git", selected: true })).toBeInTheDocument();
    expect(rows()).toEqual(["a.md", "plans/new.md"]);
    expect(within(sidebar()).getByTitle("new")).toHaveTextContent("N");

    await userEvent.keyboard(">");
    expect(screen.getByRole("tab", { name: "Pins", selected: true })).toBeInTheDocument();
    await userEvent.keyboard(">");
    expect(screen.getByRole("tab", { name: "Backlinks", selected: true })).toBeInTheDocument();
    await userEvent.keyboard(">");
    expect(screen.getByRole("tab", { name: "Similar", selected: true })).toBeInTheDocument();
    await userEvent.keyboard(">");
    expect(screen.getByRole("tab", { name: "Files", selected: true })).toBeInTheDocument();
    await userEvent.keyboard("<");
    expect(screen.getByRole("tab", { name: "Similar", selected: true })).toBeInTheDocument();
  });

  it("j and k move between rows, and Enter opens a Page", async () => {
    fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
    render(App);
    await screen.findByRole("button", { name: "a" });
    focusRow("a.md");

    await userEvent.keyboard("j");
    expect(document.activeElement).toHaveAttribute("data-path", "b.md");
    await userEvent.keyboard("k");
    expect(document.activeElement).toHaveAttribute("data-path", "a.md");

    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(document.querySelector(".cm-editor")).not.toBeNull());
  });

  it("the footer lists the first inline keys, then ? for the rest", async () => {
    fakeBackend({ "a.md": "A\n" });
    render(App);
    await screen.findByRole("button", { name: "a" });

    const hints = within(sidebar()).getByRole("note", { name: "Sidebar keys" });
    for (const hint of ["a add", "r rename", "d delete", "? more"]) {
      expect(hints).toHaveTextContent(hint);
    }
  });
});

describe("the sidebar's inline keys", () => {
  it("a adds a Page in the focused row's folder and opens it", async () => {
    const backend = fakeBackend({ "plans/a.md": "A\n" });
    render(App);
    await userEvent.click(await screen.findByRole("button", { name: /plans/ }));
    focusRow("plans/a.md");

    await userEvent.keyboard("a");
    const name = within(sidebar()).getByRole("textbox", { name: "New Page" });
    expect(name).toHaveValue("plans/");
    await userEvent.type(name, "idea{Enter}");

    await waitFor(() => expect(backend.of("create_page").map((c) => c.args)).toEqual([{ space: "notes", path: "plans/idea.md" }]));
    await waitFor(() => expect(backend.of("set_open_page").at(-1)?.args).toEqual({ path: "plans/idea.md" }));
    expect(rows()).toContain("plans/idea.md");
  });

  it("A adds a folder, which shows while empty", async () => {
    const backend = fakeBackend({ "a.md": "A\n" });
    render(App);
    await screen.findByRole("button", { name: "a" });
    focusRow("a.md");

    await userEvent.keyboard("A");
    await userEvent.type(within(sidebar()).getByRole("textbox", { name: "New folder" }), "inbox{Enter}");

    await waitFor(() => expect(backend.of("create_folder").map((c) => c.args)).toEqual([{ space: "notes", path: "inbox" }]));
    await waitFor(() => expect(rows()).toContain("inbox"));
  });

  it("r renames the open Page, which stays open at its new path", async () => {
    const backend = fakeBackend({ "plans/a.md": "A\n" });
    render(App);
    await userEvent.click(await screen.findByRole("button", { name: /plans/ }));
    await openPage("a");
    focusRow("plans/a.md");

    await userEvent.keyboard("r");
    const name = within(sidebar()).getByRole("textbox", { name: "Rename" });
    expect(name).toHaveValue("a.md");
    await userEvent.clear(name);
    await userEvent.type(name, "b{Enter}");

    await waitFor(() =>
      expect(backend.of("move_page").map((c) => c.args)).toEqual([{ space: "notes", from: "plans/a.md", to: "plans/b.md" }]),
    );
    await waitFor(() => expect(backend.of("set_open_page").at(-1)?.args).toEqual({ path: "plans/b.md" }));
    expect(rows()).toEqual(["plans", "plans/b.md"]);
  });

  it("m moves a Page to another path", async () => {
    const backend = fakeBackend({ "a.md": "A\n" });
    render(App);
    await screen.findByRole("button", { name: "a" });
    focusRow("a.md");

    await userEvent.keyboard("m");
    const to = within(sidebar()).getByRole("textbox", { name: "Move to" });
    expect(to).toHaveValue("a.md");
    await userEvent.clear(to);
    await userEvent.type(to, "archive/a.md{Enter}");

    await waitFor(() => expect(backend.pages).toEqual({ "archive/a.md": "A\n" }));
    expect(backend.of("move_page").map((c) => c.args)).toEqual([{ space: "notes", from: "a.md", to: "archive/a.md" }]);
  });

  it("d deletes a Page only once confirmed with y; n keeps it", async () => {
    const backend = fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
    render(App);
    await screen.findByRole("button", { name: "a" });
    focusRow("a.md");

    await userEvent.keyboard("d");
    expect(within(sidebar()).getByRole("alertdialog", { name: "Delete Page" })).toHaveTextContent("Delete a.md?");
    await userEvent.keyboard("n");
    expect(within(sidebar()).queryByRole("alertdialog")).toBeNull();
    expect(backend.of("delete_page")).toEqual([]);

    focusRow("a.md");
    await userEvent.keyboard("d");
    await userEvent.keyboard("y");

    await waitFor(() => expect(backend.of("delete_page").map((c) => c.args)).toEqual([{ space: "notes", path: "a.md" }]));
    await waitFor(() => expect(rows()).toEqual(["b.md"]));
    // Deleting keeps a copy first, and says where.
    expect(screen.getByRole("status", { name: "Notice" })).toHaveTextContent(
      "Deleted a.md; a copy is kept at /cache/notes/trash/a.2026-12-24T09-30-00.md",
    );
  });

  it("pins follow a Page moved or deleted from the sidebar", async () => {
    const backend = fakeBackend({ "a.md": "A\n", "b.md": "B\n", "c.md": "C\n" }, { pins: { notes: ["a.md", "b.md", "c.md"] } });
    render(App);
    await screen.findByRole("button", { name: "a" });
    focusRow("a.md");
    await userEvent.keyboard("m");
    const to = within(sidebar()).getByRole("textbox", { name: "Move to" });
    await userEvent.clear(to);
    await userEvent.type(to, "archive/a.md{Enter}");
    await waitFor(() => expect(backend.pages).toHaveProperty(["archive/a.md"]));
    focusRow("b.md");
    await userEvent.keyboard("dy");
    await waitFor(() => expect(rows()).not.toContain("b.md"));

    await userEvent.click(within(sidebar()).getByRole("tab", { name: "Pins" }));
    const pins = within(sidebar()).getByRole("list", { name: "Pins" });
    await waitFor(() => expect(within(pins).getAllByRole("button").map((b) => b.dataset.path)).toEqual(["archive/a.md", "c.md"]));
  });

  it("deleting the open Page closes it", async () => {
    const backend = fakeBackend({ "a.md": "A\n" });
    render(App);
    await openPage("a");
    focusRow("a.md");

    await userEvent.keyboard("dy");

    await waitFor(() => expect(document.querySelector(".cm-editor")).toBeNull());
    expect(backend.of("set_open_page").at(-1)?.args).toEqual({ path: null });
  });

  it("the open Page isn't deleted or moved while its edits can't be saved", async () => {
    const backend = fakeBackend({ "a.md": "A\n" });
    render(App);
    await openPage("a");
    backend.fail("save_page", "the disk is full");
    const view = EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
    view.dispatch({ changes: { from: view.state.doc.length, insert: "typed" } });
    focusRow("a.md");

    await userEvent.keyboard("dy");
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("the disk is full"));
    focusRow("a.md");
    await userEvent.keyboard("m");
    const to = within(sidebar()).getByRole("textbox", { name: "Move to" });
    await userEvent.clear(to);
    await userEvent.type(to, "b.md{Enter}");
    await new Promise((r) => setTimeout(r, 50));

    expect(backend.of("delete_page")).toEqual([]);
    expect(backend.of("move_page")).toEqual([]);
    expect(view.state.doc.toString()).toBe("A\ntyped");
    expect(backend.pages["a.md"]).toBe("A\n");
  });

  it("a delete waiting on the open Page's save acts on the Space it was asked in, even if the window switches meanwhile", async () => {
    const backend = fakeBackend(
      { "a.md": "notes A\n" },
      { spaces: [spaceInfo("notes", { default: true }), spaceInfo("work")], spacePages: { work: { "a.md": "work A\n" } } },
    );
    render(App);
    await openPage("a");
    const release = backend.hold("save_page");
    const view = EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
    view.dispatch({ changes: { from: view.state.doc.length, insert: "typed" } });
    focusRow("a.md");
    await userEvent.keyboard("dy");
    await userEvent.keyboard("{Meta>}{Shift>}o{/Shift}{/Meta}");
    await screen.findByRole("dialog", { name: "Switch Space" });
    await userEvent.keyboard("{ArrowDown}{Meta>}{Enter}{/Meta}");

    release();

    await waitFor(() => expect(backend.of("delete_page")).toHaveLength(1));
    expect(backend.of("delete_page")[0].args).toEqual({ space: "notes", path: "a.md" });
    expect(backend.pagesOf("work")["a.md"]).toBe("work A\n");
  });

  it("a refused change is shown and changes nothing", async () => {
    const backend = fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
    render(App);
    await screen.findByRole("button", { name: "a" });
    focusRow("a.md");

    await userEvent.keyboard("r");
    const name = within(sidebar()).getByRole("textbox", { name: "Rename" });
    await userEvent.clear(name);
    await userEvent.type(name, "b.md{Enter}");

    expect(await screen.findByRole("alert")).toHaveTextContent("there is already a Page `b.md` in Space `notes`");
    expect(backend.pages).toEqual({ "a.md": "A\n", "b.md": "B\n" });
  });

  it("/ filters the rows; Escape clears the filter", async () => {
    fakeBackend({ "a.md": "A\n", "plans/idea.md": "I\n", "plans/other.md": "O\n" });
    render(App);
    await screen.findByRole("button", { name: "a" });
    focusRow("a.md");

    await userEvent.keyboard("/");
    await userEvent.keyboard("ide");

    expect(rows()).toEqual(["plans", "plans/idea.md"]);
    await userEvent.keyboard("{Escape}");
    expect(rows()).toEqual(["plans", "a.md"]);
  });

  it("the keys do nothing while the editor has focus", async () => {
    const backend = fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");

    await userEvent.keyboard("d");

    expect(within(sidebar()).queryByRole("alertdialog")).toBeNull();
    expect(backend.of("delete_page")).toEqual([]);
  });
});

describe("zen (SPC z)", () => {
  it("collapses the sidebar to its rail and centres the buffer alone; SPC z again brings both back", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");
    expect(screen.getByRole("article", { name: "Preview" })).toBeInTheDocument();

    await userEvent.keyboard(" z");

    expect(sidebar()).toHaveAttribute("data-expanded", "false");
    expect(screen.queryByRole("article", { name: "Preview" })).toBeNull();
    expect(screen.getByTestId("editor-pane")).toHaveAttribute("data-zen", "true");

    await userEvent.keyboard(" z");
    expect(sidebar()).toHaveAttribute("data-expanded", "true");
    expect(screen.getByRole("article", { name: "Preview" })).toBeInTheDocument();
    expect(screen.getByTestId("editor-pane")).toHaveAttribute("data-zen", "false");
  });
});

describe("Similar pages (WRITE's sidebar, with semantic search on)", () => {
  const PAGES = {
    "cats.md": "# Cats\n\nThe cat sleeps in the garden.\n",
    "garden.md": "# Garden\n\nRoses.\n\nA cat digs in the garden.\n",
    "rivers.md": "# Rivers\n\nAn otter swims.\n",
  };

  it("lists the Pages most like the open one, each opening at its closest paragraph", async () => {
    const backend = fakeBackend(PAGES, { semantic: true });
    render(App);
    await openPage("cats");

    await userEvent.click(screen.getByRole("tab", { name: "Similar" }));

    const list = await screen.findByRole("list", { name: "Similar pages" });
    await waitFor(() => expect(rows()).toEqual(["garden.md"]));
    expect(list).toHaveTextContent("A cat digs in the garden.");
    expect(backend.of("similar_pages").at(-1)?.args).toEqual({ space: "notes", path: "cats.md", limit: undefined });

    await userEvent.click(within(list).getByRole("button", { name: /garden\.md/ }));
    await waitFor(() => expect(document.querySelector(".cm-content")).toHaveTextContent("Roses."));
    await waitFor(() => expect(document.querySelector(".cm-jump-line")).toHaveTextContent("A cat digs in the garden."));
  });

  it("follows the open Page", async () => {
    fakeBackend(PAGES, { semantic: true });
    render(App);
    await openPage("cats");
    await userEvent.click(screen.getByRole("tab", { name: "Similar" }));
    await waitFor(() => expect(rows()).toEqual(["garden.md"]));

    await userEvent.click(screen.getByRole("tab", { name: "Files" }));
    await openPage("rivers");
    await userEvent.click(screen.getByRole("tab", { name: "Similar" }));

    await waitFor(() => expect(screen.getByRole("list", { name: "Similar pages" })).toHaveTextContent("Nothing like rivers.md yet."));
  });

  it("while semantic search is off it says so, with a button to Settings → Search", async () => {
    fakeBackend(PAGES);
    render(App);
    await openPage("cats");
    await userEvent.click(screen.getByRole("tab", { name: "Similar" }));

    const list = await screen.findByRole("list", { name: "Similar pages" });
    await waitFor(() => expect(list).toHaveTextContent("Semantic search is off."));
    await userEvent.click(within(list).getByRole("button", { name: "Turn it on in Settings" }));

    expect(await screen.findByRole("checkbox", { name: "Semantic search" })).toBeInTheDocument();
  });
});
