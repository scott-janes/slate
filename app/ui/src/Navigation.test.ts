// Keyboard-first navigation in the app (TICK-011): the Telescope-style
// picker as the quick switcher and command palette, the global shortcuts
// from [keys.shortcuts], wiki links and relative links followed from the
// preview and with `gd`, backlinks following the Space's changes, New from
// template / New template, Harpoon pins, and the Keybindings screen. The
// core's rules (fuzzy aside) are tested in Rust; `invoke` is faked.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { defaultSettings, fakeBackend, spaceInfo } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

/** Opens a Page from the file tree, expanding the folders on its path. */
async function openPage(name: string) {
  const path = Object.keys(PAGES_BY_NAME).includes(name) ? PAGES_BY_NAME[name] : name;
  const parts = path.split("/");
  const row = (kind: string, at: string) =>
    waitFor(() => {
      const found = document.querySelector<HTMLElement>(`[aria-label=Sidebar] [data-kind=${kind}][data-path="${at}"]`);
      if (!found) throw new Error(`no ${kind} row ${at}`);
      return found;
    });
  for (let i = 1; i < parts.length; i++) {
    const button = await row("folder", parts.slice(0, i).join("/"));
    if (button.closest("li")?.getAttribute("aria-expanded") === "false") await userEvent.click(button);
  }
  await userEvent.click(await row("page", `${path}.md`));
  return focusEditor();
}

/** The nested Pages tests open by name. */
const PAGES_BY_NAME: Record<string, string> = { plan: "plans/v1/plan", ideas: "Inbox/ideas" };

async function focusEditor() {
  const content = await waitFor(() => {
    const content = document.querySelector(".cm-content");
    if (!content) throw new Error("no editor yet");
    return content as HTMLElement;
  });
  content.focus();
  return content;
}

const editorView = () => EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
const docText = () => editorView().state.doc.toString();
const sidebar = () => screen.getByRole("complementary", { name: "Sidebar" });

const resultTexts = (dialog: HTMLElement) =>
  within(dialog)
    .queryAllByRole("option")
    .map((o) => o.querySelector("[data-testid=result-text]")?.textContent);

const PAGES = {
  "plans/v1/plan.md": "# v1 plan\n",
  "Inbox/ideas.md": "See [[plans/v1/plan|the plan]] and [[nowhere]].\n",
  "todo.md": "# Todo\n",
};

describe("the quick switcher", () => {
  it("SPC f f fuzzy-finds a Page and <cr> opens it", async () => {
    fakeBackend(PAGES);
    render(App);
    await openPage("todo");

    await userEvent.keyboard(" ff");
    const picker = await screen.findByRole("dialog", { name: "Find Pages" });
    await userEvent.keyboard("v1pl");
    await waitFor(() => expect(resultTexts(picker)).toEqual(["plans/v1/plan.md"]));
    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(docText()).toBe("# v1 plan\n"));
    expect(screen.queryByRole("dialog", { name: "Find Pages" })).toBeNull();
  });

  it("⌘P opens it and closes it again, from the editor too", async () => {
    fakeBackend(PAGES);
    render(App);
    await openPage("todo");

    await userEvent.keyboard("{Meta>}p{/Meta}");
    expect(await screen.findByRole("dialog", { name: "Find Pages" })).toBeInTheDocument();
    await userEvent.keyboard("{Meta>}p{/Meta}");
    expect(screen.queryByRole("dialog", { name: "Find Pages" })).toBeNull();
  });

  it("⌘P still closes it from the picker's normal mode", async () => {
    fakeBackend(PAGES);
    render(App);
    await openPage("todo");

    await userEvent.keyboard("{Meta>}p{/Meta}");
    await screen.findByRole("dialog", { name: "Find Pages" });
    await userEvent.keyboard("{Escape}{Meta>}p{/Meta}");

    expect(screen.queryByRole("dialog", { name: "Find Pages" })).toBeNull();
  });

  it("follows a remapped shortcut, and the old one does nothing", async () => {
    const settings = defaultSettings();
    settings.keys.shortcuts["quick-switcher"] = "ctrl+alt+f";
    fakeBackend(PAGES, { settings });
    render(App);
    await openPage("todo");

    await userEvent.keyboard("{Meta>}p{/Meta}");
    expect(screen.queryByRole("dialog", { name: "Find Pages" })).toBeNull();
    await userEvent.keyboard("{Control>}{Alt>}f{/Alt}{/Control}");
    expect(await screen.findByRole("dialog", { name: "Find Pages" })).toBeInTheDocument();
  });
});

describe("full-text search", () => {
  const TEXTS = {
    "plans/v1/plan.md": "# v1 plan\n\nUse tantivy.\n\nThe heron waits.\n",
    "Inbox/ideas.md": "# Ideas\n\nA heron by the pond.\n",
    "todo.md": "# Todo\n",
  };
  const cursorLine = () => editorView().state.doc.lineAt(editorView().state.selection.main.head).number;

  it("SPC f g searches every Page and <cr> opens the hit at its line", async () => {
    const backend = fakeBackend(TEXTS);
    render(App);
    await openPage("todo");

    await userEvent.keyboard(" fg");
    const picker = await screen.findByRole("dialog", { name: "Search all Pages" });
    await userEvent.keyboard("heron");
    await waitFor(() => expect(resultTexts(picker)).toEqual(["Inbox/ideas.md", "plans/v1/plan.md"]));
    expect(backend.of("search").at(-1)?.args).toMatchObject({ space: "notes", query: "heron" });
    await userEvent.keyboard("{Control>}j{/Control}{Enter}");

    await waitFor(() => expect(docText()).toBe(TEXTS["plans/v1/plan.md"]));
    expect(screen.queryByRole("dialog", { name: "Search all Pages" })).toBeNull();
    await waitFor(() => expect(cursorLine()).toBe(5));
  });

  it("a search that fails says why in a toast, not \"No Pages match\"", async () => {
    const backend = fakeBackend(TEXTS);
    render(App);
    await openPage("todo");
    backend.fail("search", "search index of `notes` is unreadable");

    await userEvent.keyboard(" fg");
    const picker = await screen.findByRole("dialog", { name: "Search all Pages" });
    await userEvent.keyboard("heron");

    expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't search: search index of `notes` is unreadable");
    expect(picker).toHaveTextContent("Couldn't search: search index of `notes` is unreadable");
    expect(picker).not.toHaveTextContent("No Pages match.");
  });

  it("says Searching… while a search runs, not \"No Pages match\"", async () => {
    const backend = fakeBackend(TEXTS);
    render(App);
    await openPage("todo");
    const release = backend.hold("search");

    await userEvent.keyboard(" fg");
    const picker = await screen.findByRole("dialog", { name: "Search all Pages" });
    await userEvent.keyboard("heron");
    await waitFor(() => expect(picker).toHaveTextContent("Searching…"));
    expect(picker).not.toHaveTextContent("No Pages match.");
    release();
    await waitFor(() => expect(resultTexts(picker)).toEqual(["Inbox/ideas.md", "plans/v1/plan.md"]));
  });

  it("says Indexing… while the Space's index is being built", async () => {
    const backend = fakeBackend(TEXTS);
    render(App);
    await openPage("todo");
    backend.indexing(true);
    const release = backend.hold("search");

    await userEvent.keyboard(" fg");
    const picker = await screen.findByRole("dialog", { name: "Search all Pages" });
    await userEvent.keyboard("pond");
    await waitFor(() => expect(picker).toHaveTextContent("Indexing… the first search of a Space builds its index"));
    expect(backend.of("search_indexing").at(-1)?.args).toMatchObject({ space: "notes", semantic: false });
    backend.indexing(false);
    release();
    await waitFor(() => expect(resultTexts(picker)).toEqual(["Inbox/ideas.md"]));
    expect(picker).not.toHaveTextContent("Indexing…");
  });

  it("in Semantic mode, a failed search is a toast and Indexing… asks about the vectors", async () => {
    const backend = fakeBackend(TEXTS, { semantic: true });
    render(App);
    await openPage("todo");
    backend.indexing(true);
    const release = backend.hold("semantic_search");

    await userEvent.keyboard(" fg");
    const picker = await screen.findByRole("dialog", { name: "Search all Pages" });
    await userEvent.keyboard("{Control>}s{/Control}pond");
    await waitFor(() => expect(picker).toHaveTextContent("Indexing… the first search of a Space builds its index"));
    expect(backend.of("search_indexing").at(-1)?.args).toMatchObject({ space: "notes", semantic: true });
    backend.indexing(false);
    backend.fail("semantic_search", "the model file is damaged");
    release();

    expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't search: the model file is damaged");
    expect(picker).toHaveTextContent("Couldn't search: the model file is damaged");
  });

  it("opens a hit from another mode in WRITE, at its line", async () => {
    const backend = fakeBackend(TEXTS, { mode: "plan" });
    render(App);
    await waitFor(() => expect(backend.of("board").length).toBeGreaterThan(0));

    await userEvent.keyboard(" fg");
    const picker = await screen.findByRole("dialog", { name: "Search all Pages" });
    await userEvent.keyboard("pond");
    await waitFor(() => expect(resultTexts(picker)).toEqual(["Inbox/ideas.md"]));
    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(docText()).toBe(TEXTS["Inbox/ideas.md"]));
    await waitFor(() => expect(cursorLine()).toBe(3));
  });

  it("SPC f r resumes the last search with its query and selection; SPC f g starts afresh", async () => {
    fakeBackend(TEXTS);
    render(App);
    await openPage("todo");
    await userEvent.keyboard(" fr");
    // Nothing to resume yet: an empty search.
    let picker = await screen.findByRole("dialog", { name: "Search all Pages" });
    expect(within(picker).getByRole("textbox", { name: "Prompt" })).toHaveValue("");
    await userEvent.keyboard("heron");
    await waitFor(() => expect(resultTexts(picker)).toHaveLength(2));
    await userEvent.keyboard("{Control>}j{/Control}{Control>}c{/Control}");
    expect(screen.queryByRole("dialog", { name: "Search all Pages" })).toBeNull();

    await focusEditor();
    await userEvent.keyboard(" fr");

    picker = await screen.findByRole("dialog", { name: "Search all Pages" });
    expect(within(picker).getByRole("textbox", { name: "Prompt" })).toHaveValue("heron");
    await waitFor(() =>
      expect(within(picker).getAllByRole("option").find((o) => o.getAttribute("aria-selected") === "true")).toHaveTextContent(
        "plans/v1/plan.md",
      ),
    );
    await userEvent.keyboard("{Control>}c{/Control}");

    await focusEditor();
    await userEvent.keyboard(" fg");
    picker = await screen.findByRole("dialog", { name: "Search all Pages" });
    expect(within(picker).getByRole("textbox", { name: "Prompt" })).toHaveValue("");
  });
});

describe("the picker's marked Pages", () => {
  it("<tab> marks Pages in the quick switcher and <c-q> opens them as the Buffers list, the first in WRITE", async () => {
    fakeBackend(PAGES);
    render(App);
    await openPage("todo");

    await userEvent.keyboard(" ff");
    const picker = await screen.findByRole("dialog", { name: "Find Pages" });
    await waitFor(() => expect(resultTexts(picker)).toHaveLength(3));
    const [first, second] = resultTexts(picker);
    await userEvent.keyboard("{Tab}{Tab}{Control>}q{/Control}");

    expect(screen.queryByRole("dialog", { name: "Find Pages" })).toBeNull();
    const buffers = await within(sidebar()).findByRole("list", { name: "Buffers" });
    await waitFor(() =>
      expect(within(buffers).getAllByRole("button").map((b) => b.dataset.path)).toEqual([first, second]),
    );
    await waitFor(() => expect(docText()).toBe(PAGES[first as keyof typeof PAGES]));
  });
});

describe("the command palette", () => {
  it("⌘⇧P lists every built slate action with its keys (not the ones not built yet), and runs one", async () => {
    fakeBackend(PAGES);
    render(App);
    await openPage("todo");

    await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");
    const palette = await screen.findByRole("dialog", { name: "Commands" });
    await waitFor(() => expect(resultTexts(palette)).toContain("Zen"));
    const texts = resultTexts(palette);
    for (const label of ["Quick switcher", "Open or recent Pages", "Pin this Page", "New from template", "Board", "Settings"])
      expect(texts).toContain(label);
    const option = (label: string) => within(palette).getAllByRole("option").find((o) => o.textContent?.includes(label))!;
    expect(option("Quick switcher")).toHaveTextContent("SPC f f ⌘P");
    expect(texts).toContain("Search all Pages");
    expect(texts).toContain("Resume last search");
    expect(texts).toContain("History");
    // Commands not built yet aren't listed.
    expect(texts).not.toContain("Quick capture");

    await userEvent.keyboard("zen{Enter}");

    await waitFor(() => expect(screen.getByTestId("editor-pane")).toHaveAttribute("data-zen", "true"));
  });

  /** Opens the palette and runs the command labelled `label`. */
  async function runCommand(label: string) {
    await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");
    const palette = await screen.findByRole("dialog", { name: "Commands" });
    await waitFor(() => expect(resultTexts(palette)).toContain(label));
    const option = within(palette)
      .getAllByRole("option")
      .find((o) => o.querySelector("[data-testid=result-text]")?.textContent === label)!;
    await userEvent.click(option);
  }

  it("lists new Page, Keybindings, the file actions and the grill actions too", async () => {
    fakeBackend(PAGES);
    render(App);
    await openPage("todo");

    await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");
    const palette = await screen.findByRole("dialog", { name: "Commands" });
    await waitFor(() => expect(resultTexts(palette)).toContain("Zen"));
    for (const label of [
      "New Page",
      "New folder",
      "Keybindings",
      "Move or rename Page",
      "Delete Page",
      "Grill: accept suggestion",
      "Grill: save answer",
      "Grill: reopen",
      "Grill: ask Claude to rephrase",
      "Grill: copy next",
      "Grill: next question",
      "Grill: previous question",
    ])
      expect(resultTexts(palette)).toContain(label);
  });

  it("New Page asks for its path, makes it and opens it", async () => {
    const backend = fakeBackend({ ...PAGES });
    render(App);
    await openPage("todo");

    await runCommand("New Page");
    const prompt = await screen.findByRole("dialog", { name: "New Page" });
    await userEvent.type(within(prompt).getByRole("textbox"), "Inbox/fresh{Enter}");

    await waitFor(() => expect(backend.of("create_page").map((c) => c.args.path)).toEqual(["Inbox/fresh.md"]));
    await waitFor(() => expect(backend.of("set_open_page").at(-1)?.args).toEqual({ path: "Inbox/fresh.md" }));
  });

  it("Move or rename Page moves the open Page, which follows; Delete Page deletes it once confirmed", async () => {
    const backend = fakeBackend({ ...PAGES });
    render(App);
    await openPage("todo");

    await runCommand("Move or rename Page");
    const to = within(await screen.findByRole("dialog", { name: "Move or rename Page" })).getByRole("textbox");
    expect(to).toHaveValue("todo.md");
    await userEvent.clear(to);
    await userEvent.type(to, "done/todo.md{Enter}");
    await waitFor(() => expect(backend.of("set_open_page").at(-1)?.args).toEqual({ path: "done/todo.md" }));

    await runCommand("Delete Page");
    const confirm = within(await screen.findByRole("dialog", { name: "Delete Page" })).getByRole("textbox");
    await userEvent.type(confirm, "n{Enter}");
    expect(backend.of("delete_page")).toEqual([]);
    await runCommand("Delete Page");
    await userEvent.type(within(await screen.findByRole("dialog", { name: "Delete Page" })).getByRole("textbox"), "y{Enter}");
    await waitFor(() => expect(backend.of("delete_page").map((c) => c.args.path)).toEqual(["done/todo.md"]));
    await waitFor(() => expect(document.querySelector(".cm-editor")).toBeNull());
  });

  it("Keybindings opens Settings at the Keybindings screen", async () => {
    fakeBackend(PAGES);
    render(App);
    await openPage("todo");

    await runCommand("Keybindings");

    expect(await screen.findByRole("table", { name: "Leader keys" })).toBeInTheDocument();
  });

  it("the grill commands act on the grill round open in WRITE, and say so when there is none", async () => {
    const backend = fakeBackend({
      ...PAGES,
      "grill/round-01.md": "---\ntype: grill-round\nstatus: awaiting-you\n---\n* [ ] **Q1 — Which?**\n  * suggestion: yes\n  * answer:\n",
    });
    render(App);
    await openPage("todo");
    await runCommand("Grill: accept suggestion");
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("Open a grill round in WRITE"));

    await openPage("grill/round-01");
    await screen.findByTestId("grill-form");
    await runCommand("Grill: accept suggestion");

    await waitFor(() => expect(backend.of("answer_grill").map((c) => [c.args.question, c.args.answer])).toEqual([["Q1", null]]));
  });

  it("SPC : opens it too", async () => {
    fakeBackend(PAGES);
    render(App);
    await openPage("todo");

    await userEvent.keyboard(" :");

    expect(await screen.findByRole("dialog", { name: "Commands" })).toBeInTheDocument();
  });
});

describe("links", () => {
  it("clicking a wiki link in the preview opens its Page; a missing one says so", async () => {
    fakeBackend(PAGES);
    render(App);
    await openPage("ideas");

    const preview = screen.getByRole("article", { name: "Preview" });
    await userEvent.click(within(preview).getByRole("link", { name: "nowhere" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("There's no Page nowhere.md yet");

    await userEvent.click(within(preview).getByRole("link", { name: "the plan" }));
    await waitFor(() => expect(docText()).toBe("# v1 plan\n"));
  });

  it("gd on a link in the editor opens its Page", async () => {
    fakeBackend(PAGES);
    render(App);
    await openPage("ideas");
    editorView().dispatch({ selection: { anchor: 8 } });

    await userEvent.keyboard("gd");

    await waitFor(() => expect(docText()).toBe("# v1 plan\n"));
  });
});

describe("backlinks", () => {
  it("WRITE's Backlinks source lists the Pages linking to the open one, follows changes, and opens one at its line", async () => {
    const backend = fakeBackend(PAGES);
    render(App);
    await openPage("plan");
    await userEvent.click(within(sidebar()).getByRole("tab", { name: "Backlinks" }));
    const list = () => within(sidebar()).getByRole("list", { name: "Backlinks" });
    await waitFor(() => expect(list()).toHaveTextContent("Inbox/ideas.md:1"));

    await backend.outside({ "notes/new.md": "# New\n\nback to [the plan](../plans/v1/plan.md)\n" });

    await waitFor(() => expect(list()).toHaveTextContent("notes/new.md:3"));
    expect(list()).toHaveTextContent("back to [the plan](../plans/v1/plan.md)");
    await userEvent.click(within(list()).getByText(/^notes\/new\.md/));
    await waitFor(() => expect(docText()).toContain("# New"));
    const head = editorView().state.selection.main.head;
    expect(editorView().state.doc.lineAt(head).number).toBe(3);
  });
});

describe("backlinks with titles, and unlinked mentions", () => {
  // A fresh copy each time: link it changes the Pages it is given.
  const dayPages = () => ({ ...PAGES, "notes/day.md": "# Monday\n\nWe shipped the V1 plan today, `v1 plan` in code.\n" });

  it("each backlink shows the linking Page's title, then where, then its line", async () => {
    fakeBackend(dayPages());
    render(App);
    await openPage("plan");
    await userEvent.click(within(sidebar()).getByRole("tab", { name: "Backlinks" }));
    const row = await within(sidebar()).findByRole("button", { name: /Inbox\/ideas\.md:1/ });
    expect(row.textContent).toMatch(/^ideas\s*Inbox\/ideas\.md:1\s*See \[\[plans\/v1\/plan\|the plan\]\]/);
  });

  it("lists where other Pages name the title without linking it, and link it makes one a backlink", async () => {
    const backend = fakeBackend(dayPages());
    render(App);
    await openPage("plan");
    await userEvent.click(within(sidebar()).getByRole("tab", { name: "Backlinks" }));
    const mentions = () => within(sidebar()).getByRole("list", { name: "Unlinked mentions" });
    await waitFor(() => expect(mentions()).toHaveTextContent("Monday notes/day.md:3"));
    expect(mentions()).toHaveTextContent("We shipped the V1 plan today");
    expect(within(mentions()).getAllByRole("button", { name: /link it/ })).toHaveLength(1);

    await userEvent.click(within(mentions()).getByRole("button", { name: /link it/ }));

    await waitFor(() =>
      expect(backend.pages["notes/day.md"]).toBe("# Monday\n\nWe shipped the [[plans/v1/plan|V1 plan]] today, `v1 plan` in code.\n"),
    );
    const links = within(sidebar()).getByRole("list", { name: "Backlinks" });
    await waitFor(() => expect(links).toHaveTextContent("notes/day.md:3"));
    await waitFor(() => expect(mentions()).toHaveTextContent("No unlinked mentions of v1 plan."));
  });

  it("link it on a line changed since the list was read is refused, with why", async () => {
    const backend = fakeBackend(dayPages());
    render(App);
    await openPage("plan");
    await userEvent.click(within(sidebar()).getByRole("tab", { name: "Backlinks" }));
    const mentions = () => within(sidebar()).getByRole("list", { name: "Unlinked mentions" });
    await waitFor(() => expect(mentions()).toHaveTextContent("notes/day.md:3"));
    backend.pages["notes/day.md"] = "# Monday\n\nRewritten.\n";

    await userEvent.click(within(mentions()).getByRole("button", { name: /link it/ }));

    expect(await screen.findByRole("alert")).toHaveTextContent('`notes/day.md` changed: line 3 no longer says "V1 plan" there');
    expect(backend.pages["notes/day.md"]).toBe("# Monday\n\nRewritten.\n");
  });

  it("a Page with no title has no unlinked mentions", async () => {
    fakeBackend(dayPages());
    render(App);
    await openPage("ideas");
    await userEvent.click(within(sidebar()).getByRole("tab", { name: "Backlinks" }));
    const mentions = () => within(sidebar()).getByRole("list", { name: "Unlinked mentions" });
    await waitFor(() => expect(mentions()).toHaveTextContent("Inbox/ideas.md has no title"));
  });
});

describe("templates", () => {
  it("SPC n t picks a template, asks for a title and opens the new Page from the Inbox", async () => {
    const backend = fakeBackend(PAGES);
    render(App);
    await openPage("todo");

    await userEvent.keyboard(" nt");
    const picker = await screen.findByRole("dialog", { name: "New from template" });
    await waitFor(() => expect(resultTexts(picker)[0]).toBe("Plan"));
    await userEvent.keyboard("spec{Enter}");
    const prompt = await screen.findByRole("dialog", { name: "New from Spec" });
    expect(prompt).toHaveTextContent("Goes to the Inbox");
    await userEvent.keyboard("Cache layer{Enter}");

    await waitFor(() => expect(docText()).toContain("# Cache layer"));
    expect(backend.of("create_from_template").at(-1)!.args).toEqual({
      space: "notes",
      template: "Spec",
      title: "Cache layer",
      path: null,
    });
    expect(backend.pages["inbox/Cache layer.md"]).toBeDefined();
    expect(await screen.findByRole("button", { name: "Cache layer" })).toBeInTheDocument();
  });

  it("SPC n T makes a template Page in templates/ and opens it; a refusal is shown", async () => {
    const backend = fakeBackend({ ...PAGES, "templates/Taken.md": "x\n" });
    render(App);
    await openPage("todo");

    await userEvent.keyboard(" nT");
    await screen.findByRole("dialog", { name: "New template" });
    await userEvent.keyboard("Meeting{Enter}");
    await waitFor(() => expect(docText()).toContain("type: template"));
    expect(backend.pages["templates/Meeting.md"]).toContain("type: template");

    await userEvent.keyboard("{Escape} nT");
    await screen.findByRole("dialog", { name: "New template" });
    await userEvent.keyboard("Taken{Enter}");
    expect(await screen.findByRole("alert")).toHaveTextContent("already exists");
  });
});

describe("Harpoon", () => {
  it("SPC h a pins the open Page, SPC h 1–2 jump, and a fifth pin is refused", async () => {
    const backend = fakeBackend({ ...PAGES, "a.md": "A\n", "b.md": "B\n" });
    render(App);
    await openPage("plan");
    await userEvent.keyboard(" ha");
    await openPage("todo");
    await userEvent.keyboard(" ha");
    await waitFor(() => expect(screen.getAllByRole("status", { name: "Notice" }).at(-1)).toHaveTextContent("Pinned todo.md as 2"));

    await userEvent.keyboard(" h1");
    await waitFor(() => expect(docText()).toBe("# v1 plan\n"));
    await userEvent.keyboard(" h2");
    await waitFor(() => expect(docText()).toBe("# Todo\n"));
    expect(backend.pins.notes).toEqual(["plans/v1/plan.md", "todo.md"]);

    await userEvent.keyboard(" h3");
    expect(await screen.findByRole("alert")).toHaveTextContent("No pin 3");

    for (const page of ["a", "b"]) {
      await openPage(page);
      await userEvent.keyboard(" ha");
    }
    await openPage("ideas");
    await userEvent.keyboard(" ha");
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("already has 4 pins"));
    expect(backend.pins.notes).toHaveLength(4);
  });

  it("SPC h h opens the pin menu: J/K reorder, d removes, <cr> opens", async () => {
    const backend = fakeBackend({ ...PAGES, "a.md": "A\n" }, { pins: { notes: ["a.md", "todo.md", "plans/v1/plan.md"] } });
    render(App);
    await openPage("ideas");

    await userEvent.keyboard(" hh");
    const menu = await screen.findByRole("dialog", { name: "Harpoon" });
    const pins = () => within(menu).getAllByRole("option").map((o) => o.textContent?.replace(/\s+/g, " ").trim());
    expect(pins()).toEqual(["1 a.md", "2 todo.md", "3 plans/v1/plan.md"]);

    await userEvent.keyboard("J");
    await waitFor(() => expect(backend.pins.notes).toEqual(["todo.md", "a.md", "plans/v1/plan.md"]));
    await userEvent.keyboard("jd");
    await waitFor(() => expect(backend.pins.notes).toEqual(["todo.md", "a.md"]));
    expect(pins()).toEqual(["1 todo.md", "2 a.md"]);
    await userEvent.keyboard("K{Enter}");

    await waitFor(() => expect(docText()).toBe("A\n"));
    expect(backend.pins.notes).toEqual(["a.md", "todo.md"]);
    expect(screen.queryByRole("dialog", { name: "Harpoon" })).toBeNull();
  });

  it("TODAY's Harpoon panel and WRITE's Pins source list the pins and open one", async () => {
    fakeBackend(PAGES, { mode: "today", pins: { notes: ["Inbox/ideas.md", "todo.md"] } });
    render(App);

    const panel = await screen.findByRole("region", { name: "Harpoon" });
    await waitFor(() => expect(panel).toHaveTextContent(/1\s*Inbox\/ideas\.md\s*SPC h1/));
    await userEvent.click(within(panel).getByText("todo.md"));
    await waitFor(() => expect(docText()).toBe("# Todo\n"));

    await userEvent.click(within(sidebar()).getByRole("tab", { name: "Pins" }));
    const list = within(sidebar()).getByRole("list", { name: "Pins" });
    expect(list).toHaveTextContent("Inbox/ideas.md");
    await userEvent.click(within(list).getByText("Inbox/ideas.md"));
    await waitFor(() => expect(docText()).toContain("See [[plans/v1/plan"));
  });

  it("pins are the Space's: switching Space reads the other Space's pins", async () => {
    fakeBackend(PAGES, {
      spaces: [spaceInfo("notes", { default: true }), spaceInfo("work")],
      spacePages: { work: { "w.md": "W\n" } },
      pins: { notes: ["todo.md"], work: ["w.md"] },
    });
    render(App);
    await openPage("todo");
    await userEvent.click(within(sidebar()).getByRole("tab", { name: "Pins" }));
    const pins = () => within(sidebar()).getByRole("list", { name: "Pins" });
    await waitFor(() => expect(pins()).toHaveTextContent("todo.md"));

    await userEvent.keyboard("{Meta>}{Shift>}o{/Shift}{/Meta}");
    await screen.findByRole("dialog", { name: "Switch Space" });
    await userEvent.keyboard("{ArrowDown}{Meta>}{Enter}{/Meta}");

    await waitFor(() => expect(pins()).toHaveTextContent("w.md"));
    expect(pins()).not.toHaveTextContent("todo.md");
  });
});

describe("the Keybindings screen", () => {
  async function openKeybindings() {
    const backend = fakeBackend(PAGES);
    render(App);
    await openPage("todo");
    await userEvent.keyboard("{Meta>},{/Meta}");
    await userEvent.click(within(await screen.findByRole("navigation", { name: "Settings sections" })).getByRole("button", { name: "Keybindings" }));
    await screen.findByRole("group", { name: "Keybindings" });
    return backend;
  }

  it("records a new shortcut for the quick switcher, saved through the core, and it works", async () => {
    const backend = await openKeybindings();

    await userEvent.click(screen.getByRole("button", { name: "Record: shortcut Quick switcher" }));
    await userEvent.keyboard("{Meta>}k{/Meta}");

    await waitFor(() => expect(screen.getByLabelText("Shortcut: Quick switcher")).toHaveTextContent("⌘K"));
    expect(backend.of("save_settings").at(-1)!.args).toMatchObject({
      settings: { keys: { shortcuts: { "quick-switcher": "cmd+k" } } },
    });
    expect(within(screen.getByRole("group", { name: "Keybindings" })).getByRole("status")).toHaveTextContent(
      "Quick switcher is ⌘K",
    );
    await userEvent.keyboard("{Meta>}k{/Meta}");
    expect(await screen.findByRole("dialog", { name: "Find Pages" })).toBeInTheDocument();
  });

  it("refuses a shortcut another action has, or one slate already uses, with the core's message", async () => {
    await openKeybindings();

    await userEvent.click(screen.getByRole("button", { name: "Record: shortcut Toggle preview" }));
    await userEvent.keyboard("{Meta>}p{/Meta}");
    expect(await screen.findByRole("alert", { name: "Keybindings problem" })).toHaveTextContent(
      'shortcuts quick-switcher and toggle-preview are both "cmd+p"',
    );
    expect(screen.getByLabelText("Shortcut: Toggle preview")).toHaveTextContent("⌘\\");

    await userEvent.click(screen.getByRole("button", { name: "Record: shortcut Command palette" }));
    await userEvent.keyboard("{Meta>}{Shift>}o{/Shift}{/Meta}");
    expect(await screen.findByRole("alert", { name: "Keybindings problem" })).toHaveTextContent("Space switcher");
  });

  it("a shortcut needs a modifier; <esc> cancels recording", async () => {
    const backend = await openKeybindings();
    const saves = backend.of("save_settings").length;

    await userEvent.click(screen.getByRole("button", { name: "Record: shortcut Quick switcher" }));
    await userEvent.keyboard("k");
    expect(screen.getByRole("alert", { name: "Keybindings problem" })).toHaveTextContent("needs ⌘, ⌃ or ⌥");
    await userEvent.keyboard("{Escape}");

    expect(screen.getByRole("button", { name: "Record: shortcut Quick switcher" })).toBeInTheDocument();
    expect(backend.of("save_settings")).toHaveLength(saves);
  });

  it("records a leader binding until <cr>, refuses one that is the start of another, and resets to the default", async () => {
    const backend = await openKeybindings();

    await userEvent.click(screen.getByRole("button", { name: "Record: Zen" }));
    await userEvent.keyboard("h{Enter}");
    expect(await screen.findByRole("alert", { name: "Keybindings problem" })).toHaveTextContent("zen");
    expect(screen.getByRole("alert", { name: "Keybindings problem" })).toHaveTextContent("harpoon-add");

    await userEvent.click(screen.getByRole("button", { name: "Record: Zen" }));
    await userEvent.keyboard("zx{Backspace}Z{Enter}");
    await waitFor(() => expect(screen.getByLabelText("Keys: Zen")).toHaveTextContent("SPC z Z"));
    expect(backend.of("save_settings").at(-1)!.args).toMatchObject({
      settings: { keys: { leader_bindings: { zen: "zZ" } } },
    });

    await userEvent.click(screen.getByRole("button", { name: "Reset: Zen" }));
    await waitFor(() => expect(screen.getByLabelText("Keys: Zen")).toHaveTextContent("SPC z"));
    expect(backend.of("save_settings").at(-1)!.args).toMatchObject({
      settings: { keys: { leader_bindings: { zen: "z" } } },
    });
  });

  it("lists every leader action and the fixed shortcuts", async () => {
    await openKeybindings();

    const leader = screen.getByRole("table", { name: "Leader keys" });
    for (const label of ["Command palette", "Pin 4", "New template", "Board", "Zen"]) expect(leader).toHaveTextContent(label);
    const shortcuts = screen.getByRole("table", { name: "Shortcuts" });
    for (const label of ["Quick switcher", "Command palette", "Quick capture", "Toggle preview"]) expect(shortcuts).toHaveTextContent(label);
    const reserved = screen.getByRole("table", { name: "Reserved shortcuts" });
    for (const label of ["Settings", "the Space switcher"]) expect(reserved).toHaveTextContent(label);
  });

  it("lists the shortcuts slate-core reserves, the grill's and the picker's ctrl keys too", async () => {
    await openKeybindings();

    const reserved = screen.getByRole("table", { name: "Reserved shortcuts" });
    expect(reserved).toHaveTextContent("accept the grill suggestion");
    expect(within(reserved).getByText("⌃Y")).toBeInTheDocument();
    expect(reserved).toHaveTextContent("open the picker's marked Pages as the Buffers list");
    expect(reserved).toHaveTextContent("Copy");
  });
});
