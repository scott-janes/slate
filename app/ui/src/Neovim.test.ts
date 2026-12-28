// The app as the user's Neovim setup has it: Space as the leader with a
// which-key popup dispatching leader bindings, <C-h/j/k/l> moving focus
// between the panes, and the lualine-style status bar.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { SAVE_DELAY_MS } from "./lib/autosave";
import { LEADER_POPUP_MS } from "./lib/leader";
import { defaultSettings, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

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

function editorView(): EditorView {
  return EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
}

const popup = () => screen.queryByRole("dialog", { name: "Leader keys" });

describe("the leader", () => {
  it("Space shows the which-key panel after a moment, with features not built yet marked", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");

    await userEvent.keyboard(" ");
    expect(popup()).toBeNull();
    const shown = await screen.findByRole("dialog", { name: "Leader keys" }, { timeout: LEADER_POPUP_MS * 3 });

    const lines = within(shown)
      .getAllByRole("listitem")
      .map((li) => li.textContent?.replace(/\s+/g, " ").trim());
    expect(lines).toEqual([
      "a → +Agents",
      "b → +Board",
      "f → +Find",
      "g → +History",
      "h → +Harpoon",
      "n → +New",
      "t → +Insights",
      "y → +Copy",
      "1 → WRITE",
      "2 → BOARD",
      "3 → REVIEW",
      "4 → TODAY",
      ", → Settings",
      ": → Command palette",
      "? → Help",
      "= → Format Page",
      "c → Copy for Claude",
      "e → Sidebar",
      "p → Toggle preview",
      "q → Close Page",
      "z → Zen",
    ]);
    // Space wasn't passed to Vim (it would move the cursor).
    expect(editorView().state.selection.main.head).toBe(0);

    await userEvent.keyboard("f");
    const find = within(popup()!)
      .getAllByRole("listitem")
      .map((li) => li.textContent?.replace(/\s+/g, " ").trim());
    expect(find).toEqual([
      "b → Open or recent Pages",
      "f → Quick switcher",
      "g → Search all Pages",
      "r → Resume last search",
    ]);

    await userEvent.keyboard("{Escape}");
    expect(popup()).toBeNull();
  });

  it("a binding typed before the popup shows runs straight away: p toggles the preview", async () => {
    const backend = fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");
    expect(screen.getByRole("article", { name: "Preview" })).toBeInTheDocument();

    await userEvent.keyboard(" p");

    expect(popup()).toBeNull();
    await waitFor(() => expect(screen.queryByRole("article", { name: "Preview" })).toBeNull());
    expect(backend.of("save_settings").at(-1)!.args).toMatchObject({
      settings: { preview: { layout: "hidden" } },
    });

    await userEvent.keyboard(" p");
    await waitFor(() => expect(screen.getByRole("article", { name: "Preview" })).toBeInTheDocument());
    expect(editorView().state.doc.toString()).toBe("hello\n");
  });

  it("e toggles the sidebar", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");

    await userEvent.keyboard(" e");
    expect(screen.queryByRole("tree", { name: "Pages" })).toBeNull();

    await userEvent.keyboard(" e");
    expect(await screen.findByRole("tree", { name: "Pages" })).toBeInTheDocument();
  });

  it("q closes the Page, saving it first", async () => {
    const backend = fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");
    await userEvent.keyboard("x");

    await userEvent.keyboard(" q");

    await waitFor(() => expect(document.querySelector(".cm-editor")).toBeNull());
    expect(backend.pages["a.md"]).toBe("ello\n");
    expect(backend.of("set_open_page").at(-1)!.args).toEqual({ path: null });
  });

  it("f b lists the recent Pages first and opens the one chosen", async () => {
    fakeBackend({ "a.md": "A\n", "b.md": "B\n", "plans/c.md": "C\n" });
    render(App);
    await openPage("b");
    await openPage("a");

    await userEvent.keyboard(" fb");
    const list = await screen.findByRole("dialog", { name: "Open or recent Pages" });
    await waitFor(() =>
      expect(
        within(list)
          .getAllByRole("option")
          .map((o) => o.querySelector("[data-testid=result-text]")?.textContent),
      ).toEqual(["a.md", "b.md", "plans/c.md"]),
    );

    await userEvent.keyboard("c.md");
    await waitFor(() => expect(within(list).getAllByRole("option")).toHaveLength(1));
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(editorView().state.doc.toString()).toBe("C\n"));
    expect(screen.queryByRole("dialog", { name: "Open or recent Pages" })).toBeNull();
  });

  // Every leader action is built now (SPC g g, the last, is History), so
  // what's left to check is a leader key bound to nothing.
  it("a leader key bound to nothing does nothing", async () => {
    const backend = fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");
    const before = backend.calls.length;

    await userEvent.keyboard(" x");

    expect(popup()).toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(backend.calls.slice(before).map((c) => c.cmd)).toEqual([]);
    expect(editorView().state.doc.toString()).toBe("hello\n");
  });

  it("the leader and bindings come from the [keys] settings", async () => {
    const settings = defaultSettings();
    settings.keys.leader = ",";
    settings.keys.leader_bindings["toggle-tree"] = "t";
    fakeBackend({ "a.md": "hello\n" }, { settings });
    render(App);
    await openPage("a");

    await userEvent.keyboard(",t");

    expect(screen.queryByRole("tree", { name: "Pages" })).toBeNull();
  });

  it("without Vim there is no leader: Space types a space", async () => {
    const settings = defaultSettings();
    settings.editor.vim = false;
    fakeBackend({ "a.md": "hello" }, { settings });
    render(App);
    await openPage("a");

    await userEvent.keyboard(" e");

    expect(popup()).toBeNull();
    expect(screen.getByRole("tree", { name: "Pages" })).toBeInTheDocument();
  });

  it("works from the file tree too", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");
    screen.getByRole("button", { name: "a" }).focus();

    await userEvent.keyboard(" p");

    await waitFor(() => expect(screen.queryByRole("article", { name: "Preview" })).toBeNull());
  });
});

describe("<C-h/j/k/l>", () => {
  it("<C-h>/<C-l> move focus left and right between the tree, the editor and the preview", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    const content = await openPage("a");
    const preview = screen.getByRole("article", { name: "Preview" });
    const tree = screen.getByRole("tree", { name: "Pages" });

    await userEvent.keyboard("{Control>}l{/Control}");
    expect(document.activeElement).toBe(preview);
    await userEvent.keyboard("{Control>}l{/Control}");
    expect(document.activeElement).toBe(preview);

    await userEvent.keyboard("{Control>}h{/Control}");
    expect(content.contains(document.activeElement)).toBe(true);

    await userEvent.keyboard("{Control>}h{/Control}");
    expect(tree.contains(document.activeElement)).toBe(true);

    await userEvent.keyboard("{Control>}l{/Control}");
    expect(content.contains(document.activeElement)).toBe(true);
    // Vim didn't see them.
    expect(editorView().state.doc.toString()).toBe("hello\n");
  });

  it("<C-j>/<C-k> go to the pane below or above, and do nothing when there is none (the panes sit side by side)", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    const content = await openPage("a");

    await userEvent.keyboard("{Control>}j{/Control}");
    expect(content.contains(document.activeElement)).toBe(true);
    await userEvent.keyboard("{Control>}k{/Control}");
    expect(content.contains(document.activeElement)).toBe(true);
    // Vim didn't see them.
    expect(editorView().state.doc.toString()).toBe("hello\n");
  });
});

describe("the status bar", () => {
  it("shows the Vim mode, the Space and its git state, the Page's path, its open Cards and line:col", async () => {
    fakeBackend(
      { "plans/t.md": "# T\n\n- [ ] Build it [status: in-progress]\n- [ ] Review [status: awaiting-you]\n" },
      { git: { branch: "main", uncommitted: 2, pages: [{ path: "a.md", status: "modified" }, { path: "b.md", status: "new" }] } },
    );
    render(App);
    await userEvent.click(await screen.findByRole("button", { name: /plans/ }));
    await openPage("t");
    const bar = screen.getByRole("status", { name: "Status bar" });

    await waitFor(() => expect(within(bar).getByTestId("status-space")).toHaveTextContent("notes branch main 2 uncommitted"));
    expect(within(bar).getByTestId("status-mode")).toHaveTextContent("NORMAL");
    expect(within(bar).getByTestId("status-path")).toHaveTextContent("plans/t.md");
    await waitFor(() => expect(within(bar).getByTestId("status-cards")).toHaveTextContent("2 open tasks"));
    expect(within(bar).getByTestId("status-position")).toHaveTextContent("1:1");

    await userEvent.keyboard("4Gw");
    expect(within(bar).getByTestId("status-position")).toHaveTextContent("4:3");
    await userEvent.keyboard("i");
    expect(within(bar).getByTestId("status-mode")).toHaveTextContent("INSERT");
  });

  it("shows open grill questions, and follows edits", async () => {
    fakeBackend({
      "round.md": "---\ntype: grill-round\n---\n# Round\n\n* [ ] **Q1 — A?**\n* [x] **Q2 — B?**\n",
    });
    render(App);
    await openPage("round");
    const bar = screen.getByRole("status", { name: "Status bar" });
    await waitFor(() => expect(within(bar).getByTestId("status-questions")).toHaveTextContent("1 open question"));

    const view = editorView();
    view.dispatch({ changes: { from: view.state.doc.length, insert: "* [ ] **Q3 — C?**\n" }, userEvent: "input.type" });

    await waitFor(() => expect(within(bar).getByTestId("status-questions")).toHaveTextContent("2 open questions"), {
      timeout: SAVE_DELAY_MS * 4,
    });
  });

  it("a Space that isn't a git repo shows just its name; the git state follows saves", async () => {
    const backend = fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");
    const bar = screen.getByRole("status", { name: "Status bar" });
    expect(within(bar).getByTestId("status-space")).toHaveTextContent(/^notes$/);

    backend.setGit({ branch: "main", uncommitted: 1, pages: [{ path: "a.md", status: "modified" }] });
    await userEvent.keyboard("x");

    await waitFor(() => expect(within(bar).getByTestId("status-space")).toHaveTextContent("notes branch main 1 uncommitted"), {
      timeout: SAVE_DELAY_MS * 4,
    });
  });

  it("without Vim there is no mode, but the rest shows", async () => {
    const settings = defaultSettings();
    settings.editor.vim = false;
    fakeBackend({ "a.md": "hello" }, { settings });
    render(App);
    await openPage("a");
    const bar = screen.getByRole("status", { name: "Status bar" });

    await waitFor(() => expect(within(bar).getByTestId("status-position")).toHaveTextContent("1:1"));
    expect(within(bar).queryByTestId("status-mode")).toBeNull();
    expect(within(bar).getByTestId("status-path")).toHaveTextContent("a.md");
  });
});
