// Every shortcut can be clicked where it makes sense, and the click runs the
// same action as the key (both go through `lib/actions.ts`): the title
// bar's mode tabs, Find and Help, the status bar's mode block and branch
// menus, WRITE's header (back, zen, pin, copy, close) and the editor's
// right-click menu.
import { EditorView } from "@codemirror/view";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const pages = () => ({
  "a.md": "# A\n\nSee [[b]].\n",
  "b.md": "# B\n",
  "notes/ask.md": "---\nstatus: awaiting-you\n---\n# Ask me\n",
});
const ROOT = "/Users/me/notes";

const appMode = () => screen.getByTestId("status-app-mode");
const view = () => EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
const docText = () => view().state.doc.toString();
const menu = (name: string) => screen.getByRole("menu", { name });

async function openPage(name: string) {
  await userEvent.click(await screen.findByRole("button", { name }));
  const content = await waitFor(() => {
    const content = document.querySelector(".cm-content");
    if (!content) throw new Error("no editor yet");
    return content as HTMLElement;
  });
  content.focus();
}

describe("the title bar", () => {
  it("a mode tab switches modes as SPC 1-4 do", async () => {
    fakeBackend(pages());
    render(App);
    await openPage("a");

    await userEvent.keyboard(" 2");
    expect(appMode()).toHaveTextContent("BOARD");
    await userEvent.click(screen.getByRole("tab", { name: /Today/ }));
    expect(appMode()).toHaveTextContent("TODAY");
  });

  it("Find lists the pickers with their keys; Quick switcher opens what SPC f f does", async () => {
    fakeBackend(pages());
    render(App);
    await openPage("a");

    await userEvent.click(screen.getByRole("button", { name: "Find" }));
    const find = menu("Find");
    expect(within(find).getAllByRole("menuitem").map((i) => i.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "Quick switcher SPC f f",
      "Search all Pages SPC f g",
      "Open or recent Pages SPC f b",
      "Resume last search SPC f r",
      "Command palette SPC :",
    ]);
    await userEvent.click(within(find).getByRole("menuitem", { name: /Quick switcher/ }));
    expect(await screen.findByRole("dialog", { name: "Find Pages" })).toBeInTheDocument();
  });

  it("Help opens Help, as SPC ? does", async () => {
    fakeBackend(pages());
    render(App);
    await openPage("a");

    await userEvent.click(screen.getByRole("button", { name: "Help" }));
    expect(await screen.findByRole("heading", { name: "Help", level: 1 })).toBeInTheDocument();
  });
});

describe("the status bar", () => {
  it("the mode block opens the modes menu: a mode, the palette, the panels", async () => {
    fakeBackend(pages());
    render(App);
    await openPage("a");

    await userEvent.click(appMode());
    const modes = menu("Modes");
    expect(within(modes).getByRole("menuitem", { name: /Command palette/ })).toHaveTextContent("SPC :");
    await userEvent.keyboard("{ArrowDown}{ArrowDown}{Enter}");
    expect(appMode()).toHaveTextContent("REVIEW");
  });

  it("the branch opens History in REVIEW, as SPC g g does", async () => {
    fakeBackend(pages(), { git: { branch: "main", uncommitted: 0, pages: [] } });
    render(App);
    await openPage("a");

    await userEvent.click(await screen.findByRole("button", { name: /branch main/ }));
    await userEvent.click(within(menu("History")).getByRole("menuitem", { name: /^History/ }));
    await waitFor(() => expect(appMode()).toHaveTextContent("REVIEW"));
    // REVIEW loads the first time it opens, then History shows.
    expect(await screen.findByRole("tab", { name: "History", selected: true })).toBeInTheDocument();
  });
});

describe("WRITE's header", () => {
  it("Zen and Close do what SPC z and SPC q do", async () => {
    fakeBackend(pages());
    render(App);
    await openPage("a");

    await userEvent.click(screen.getByRole("button", { name: "Zen" }));
    expect(screen.getByTestId("editor-pane")).toHaveAttribute("data-zen", "true");
    await userEvent.keyboard(" z");
    expect(screen.getByTestId("editor-pane")).toHaveAttribute("data-zen", "false");

    await userEvent.click(screen.getByRole("button", { name: "Close Page" }));
    expect(await screen.findByText("Open a Page from the tree.")).toBeInTheDocument();
  });

  it("Pin pins the open Page, and the Copy menu copies its link, as SPC h a and SPC y y do", async () => {
    const backend = fakeBackend(pages());
    render(App);
    await openPage("a");

    await userEvent.click(screen.getByRole("button", { name: "Pin this Page" }));
    await waitFor(() => expect(backend.pins.notes).toEqual(["a.md"]));

    await userEvent.click(screen.getByRole("button", { name: "Copy" }));
    const copy = menu("Copy");
    expect(within(copy).getAllByRole("menuitem").map((i) => i.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "Copy link SPC y y",
      "Copy file:line reference SPC y f",
      "Copy selection as code block SPC y c",
      "Copy for Claude SPC c",
    ]);
    await userEvent.click(within(copy).getByRole("menuitem", { name: /Copy link/ }));
    await waitFor(() => expect(backend.system.clipboard).toMatch(/^slate:\/\//));
  });

  it("the back button goes back to the mode a view opened the Page from, as <C-o> does", async () => {
    fakeBackend(pages(), { mode: "plan" });
    render(App);
    await userEvent.click(await screen.findByRole("button", { name: /Ask me/ }));
    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));

    await userEvent.click(screen.getByRole("button", { name: /BOARD/, description: undefined }));
    await waitFor(() => expect(appMode()).toHaveTextContent("BOARD"));
    expect(screen.queryByTitle(/<C-o>/)).toBeNull();
  });
});

describe("the editor's right-click menu", () => {
  it("copies a file:line reference for the line, as SPC y f does", async () => {
    const backend = fakeBackend(pages());
    render(App);
    await openPage("a");
    const line3 = document.querySelectorAll(".cm-line")[2];

    fireEvent.contextMenu(line3, { clientX: 40, clientY: 40 });
    const editor = menu("Editor menu");
    await userEvent.click(within(editor).getByRole("menuitem", { name: /Copy file:line reference/ }));

    await waitFor(() => expect(backend.system.clipboard).toBe(`${ROOT}/a.md#L3`));
  });

  it("on a link offers Open link (gd), which opens its Page as gd does", async () => {
    fakeBackend(pages());
    render(App);
    await openPage("a");
    // A selection the point is inside of stays (here: the link's text).
    const at = docText().indexOf("[[b]]");
    view().dispatch({ selection: { anchor: at + 2, head: at + 3 } });

    fireEvent.contextMenu(document.querySelectorAll(".cm-line")[2], { clientX: 40, clientY: 40 });
    const item = within(menu("Editor menu")).getByRole("menuitem", { name: /Open link/ });
    expect(item).toHaveTextContent("gd");
    await userEvent.click(item);

    await waitFor(() => expect(docText()).toBe("# B\n"));
  });
});

describe("the Board's header", () => {
  it("Filters' view switch picks a view (v cycles them); Recently modified and Add do r and a", async () => {
    fakeBackend(pages(), { mode: "plan" });
    render(App);
    await userEvent.click(await screen.findByRole("button", { name: /^Filters/ }));
    const views = screen.getByRole("group", { name: "Board view" });

    expect(within(views).getByRole("button", { name: "Agent" })).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(within(views).getByRole("button", { name: "All" }));
    expect(within(views).getByRole("button", { name: "All" })).toHaveAttribute("aria-pressed", "true");
    await userEvent.keyboard("v");
    expect(within(views).getByRole("button", { name: "Agent" })).toHaveAttribute("aria-pressed", "true");

    await userEvent.click(screen.getByRole("checkbox", { name: "Recently modified" }));
    expect(await screen.findByRole("list", { name: "Recently modified" })).toBeInTheDocument();
    await userEvent.click(screen.getByTitle("Add a card (a)"));
    expect(screen.getByRole("textbox", { name: "New card" })).toHaveFocus();
  });
});

describe("TODAY", () => {
  it("New Page, Add todo and Capture do what n, a and the capture shortcut do", async () => {
    fakeBackend(pages(), { mode: "today" });
    render(App);
    const start = await screen.findByRole("paragraph", { name: "Start" }).catch(() => screen.getByLabelText("Start"));

    await userEvent.click(within(start).getByRole("button", { name: "Add todo" }));
    expect(screen.getByRole("textbox", { name: "New todo" })).toHaveFocus();
    await userEvent.keyboard("{Escape}");

    await userEvent.click(within(start).getByRole("button", { name: "New Page" }));
    expect(screen.getByRole("textbox", { name: "New Page" })).toHaveFocus();
    await userEvent.keyboard("{Escape}");

    await userEvent.click(within(start).getByRole("button", { name: "Capture" }));
    expect(await screen.findByRole("dialog", { name: "Quick capture" })).toBeInTheDocument();
  });
});
