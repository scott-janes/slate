import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { SAVE_DELAY_MS } from "./lib/autosave";
import { FLASH_MS } from "./lib/decorations";
import { defaultSettings, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: '<svg data-testid="diagram"></svg>' }) },
}));

const TICKET = "---\ntype: ticket\nid: TICK-005\n---\n# App shell\n";

async function openPage(name: string) {
  await userEvent.click(await screen.findByRole("button", { name }));
  return await waitFor(() => {
    const content = document.querySelector(".cm-content");
    if (!content) throw new Error("no editor yet");
    return content as HTMLElement;
  });
}

function editorView(): EditorView {
  return EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
}

/** Puts the cursor at `column` (0-based) of 1-based `line`. */
function cursorTo(line: number, column: number) {
  const view = editorView();
  view.dispatch({ selection: { anchor: view.state.doc.line(line).from + column } });
}

function cursor(): { line: number; column: number } {
  const view = editorView();
  const head = view.state.selection.main.head;
  const line = view.state.doc.lineAt(head);
  return { line: line.number, column: head - line.from };
}

/** Types `text` at 1-based `line`, `column`, as a user would. */
function typeAt(line: number, column: number, text: string) {
  const view = editorView();
  const at = view.state.doc.line(line).from + column;
  view.dispatch({ changes: { from: at, insert: text }, userEvent: "input.type" });
}

const settle = (ms = SAVE_DELAY_MS * 2) => new Promise((r) => setTimeout(r, ms));

/** Types as a user would: through the view, appending at the end. */
function typeAtEnd(text: string) {
  const view = editorView();
  view.dispatch({ changes: { from: view.state.doc.length, insert: text }, userEvent: "input.type" });
}

describe("App", () => {
  it("shows the default Space's Pages as a tree, folders first", async () => {
    fakeBackend({ "zebra.md": "", "plans/TICK-005.md": TICKET, "alpha.md": "" });
    render(App);

    const tree = await screen.findByRole("tree", { name: "Pages" });
    const items = within(tree).getAllByRole("button").map((b) => b.textContent?.trim());
    expect(items).toEqual(["plans", "alpha", "zebra"]);
    expect(within(tree).getByRole("treeitem", { name: "plans" })).toHaveAttribute("aria-expanded", "false");
    expect(screen.getByRole("button", { name: "Switch Space (⌘⇧O): notes" })).toBeInTheDocument();

    await userEvent.click(within(tree).getByRole("button", { name: /plans/ }));
    expect(within(tree).getByRole("button", { name: "TICK-005" })).toBeInTheDocument();
  });

  it("opening a Page reads it through the core and shows it in the editor with frontmatter hidden", async () => {
    const backend = fakeBackend({ "ticket.md": TICKET });
    render(App);

    const content = await openPage("ticket");

    expect(backend.of("read_page")).toEqual([{ cmd: "read_page", args: { space: "notes", path: "ticket.md" } }]);
    await waitFor(() => expect(content).toHaveTextContent("# App shell"));
    expect(content).not.toHaveTextContent("type: ticket");
    // No marker in its place: the header's pills show it.
    expect(content).not.toHaveTextContent("frontmatter · zf");
    // The text is all still in the document; only the view hides it.
    expect(editorView().state.doc.toString()).toBe(TICKET);
  });

  it("Vim keybindings are on by default: x in normal mode deletes a character", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    const content = await openPage("a");

    content.focus();
    await userEvent.keyboard("x");

    await waitFor(() => expect(editorView().state.doc.toString()).toBe("ello\n"));
  });

  it("typing saves the latest text through save_page once typing pauses", async () => {
    const backend = fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");

    typeAtEnd("w");
    typeAtEnd("orld");
    expect(backend.of("save_page")).toEqual([]);
    expect(await screen.findByText("Edited")).toBeInTheDocument();

    await waitFor(() => expect(backend.of("save_page")).toHaveLength(1), {
      timeout: SAVE_DELAY_MS * 3,
    });
    expect(backend.of("save_page")[0].args).toEqual({
      space: "notes",
      path: "a.md",
      base: "hello\n",
      text: "hello\nworld",
    });
    await waitFor(() => expect(screen.getByText("Saved")).toBeInTheDocument());
  });

  it("opening another Page saves pending edits to the first one before reading the next", async () => {
    const backend = fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
    render(App);
    await openPage("a");

    typeAtEnd("more");
    await userEvent.click(screen.getByRole("button", { name: "b" }));

    await waitFor(() => expect(editorView().state.doc.toString()).toBe("B\n"));
    const order = backend.calls.map((c) => c.cmd).filter((c) => ["read_page", "save_page"].includes(c));
    expect(order).toEqual(["read_page", "save_page", "read_page"]);
    expect(backend.pages["a.md"]).toBe("A\nmore");
  });

  describe("a save the disk takes long over", () => {
    async function leftWhileSaving() {
      const backend = fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
      render(App);
      await openPage("a");
      const release = backend.hold("save_page");
      typeAtEnd("more");
      await waitFor(() => expect(backend.of("save_page")).toHaveLength(1), { timeout: SAVE_DELAY_MS * 3 });
      return { backend, release };
    }

    it("doesn't hold up opening another Page, and what was typed meanwhile is saved too", async () => {
      const { backend, release } = await leftWhileSaving();
      typeAtEnd(" and more");

      await userEvent.click(screen.getByRole("button", { name: "b" }));
      await waitFor(() => expect(editorView().state.doc.toString()).toBe("B\n"));
      expect(backend.pages["a.md"]).toBe("A\n");
      release();

      await waitFor(() => expect(backend.pages["a.md"]).toBe("A\nmore and more"));
      expect(backend.pages["b.md"]).toBe("B\n");
      expect(screen.queryByRole("alert")).toBeNull();
    });

    it("opens the Page itself again only once it is saved", async () => {
      const { backend, release } = await leftWhileSaving();
      await userEvent.click(screen.getByRole("button", { name: "b" }));
      await waitFor(() => expect(editorView().state.doc.toString()).toBe("B\n"));

      await userEvent.click(screen.getByRole("button", { name: "a" }));
      await settle();
      expect(editorView().state.doc.toString()).toBe("B\n");
      release();

      await waitFor(() => expect(editorView().state.doc.toString()).toBe("A\nmore"));
      expect(backend.of("read_page").map((c) => c.args.path)).toEqual(["a.md", "b.md", "a.md"]);
    });

    it("that fails once the Page is left keeps the edits and says where", async () => {
      const { backend, release } = await leftWhileSaving();
      await userEvent.click(screen.getByRole("button", { name: "b" }));
      await waitFor(() => expect(editorView().state.doc.toString()).toBe("B\n"));
      backend.fail("save_page", "the disk is full");
      release();

      expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't save a.md: the disk is full; your last edits are kept at");
      expect(JSON.stringify(backend.kept)).toContain("A\\nmore");
    });
  });

  it("a failed save is shown", async () => {
    const backend = fakeBackend({ "a.md": "A\n" });
    render(App);
    await openPage("a");
    delete backend.pages["a.md"];
    Object.defineProperty(backend.pages, "a.md", {
      set() {
        throw "the Page uid can't change";
      },
    });

    typeAtEnd("!");

    expect(
      await screen.findByRole("alert", {}, { timeout: SAVE_DELAY_MS * 3 }),
    ).toHaveTextContent("Couldn't save: the Page uid can't change");
  });

  it("save errors and changes made outside slate are toasts, stacked, not a bar", async () => {
    const backend = fakeBackend({ "a.md": "A\n" });
    render(App);
    await openPage("a");

    await backend.outside({ "a.md": null });
    const gone = await screen.findByRole("status", { name: "Notice" });
    expect(gone).toHaveTextContent("a.md was deleted or moved outside slate");
    backend.fail("save_page", "the disk is full");
    typeAtEnd("!");

    expect(await screen.findByRole("alert", {}, { timeout: SAVE_DELAY_MS * 3 })).toHaveTextContent("Couldn't save: the disk is full");
    expect(gone).toBeInTheDocument();
    for (const toast of [gone, screen.getByRole("alert")]) {
      expect(toast).toHaveClass("toast");
      expect(toast.closest("[aria-label=Notifications]")).not.toBeNull();
    }
  });

  it("applies the saved theme and font on start", async () => {
    fakeBackend(
      {},
      {
        settings: {
          ...defaultSettings(),
          appearance: { theme: "catppuccin-latte", font_family: "Menlo", font_size: 18 },
        },
      },
    );
    render(App);

    const root = document.documentElement;
    await waitFor(() => expect(root.style.getPropertyValue("--chrome-bg")).toBe("#eff1f5"));
    expect(root.style.getPropertyValue("--font-mono")).toContain('"Menlo"');
    expect(root.style.getPropertyValue("--font-size")).toBe("18px");
    expect(root.style.colorScheme).toBe("light");
  });

  it("Settings saves a change through save_settings and applies it", async () => {
    const backend = fakeBackend({ "a.md": "A\n" });
    render(App);
    await openPage("a");

    await userEvent.click(screen.getByRole("button", { name: "Settings" }));
    await userEvent.selectOptions(await screen.findByRole("combobox", { name: "Theme" }), "Tokyo Night Day");
    await userEvent.click(within(screen.getByRole("navigation", { name: "Settings sections" })).getByRole("button", { name: "Editor" }));
    await userEvent.click(screen.getByRole("checkbox", { name: "Vim keybindings" }));

    await waitFor(() => expect(backend.of("save_settings")).toHaveLength(2));
    expect(backend.of("save_settings")[1].args).toEqual({
      settings: {
        appearance: { theme: "tokyo-night-day", font_size: 14 },
        editor: { vim: false, line_width: "full", line_numbers: "relative", show_frontmatter: false },
        preview: { layout: "side-by-side", scroll_sync: true },
        startup: { restore_session: true },
        keys: defaultSettings().keys,
        agents: defaultSettings().agents,
        notifications: defaultSettings().notifications,
      },
    });
    expect(document.documentElement.style.getPropertyValue("--chrome-bg")).toBe("#e1e2e7");

    await userEvent.click(screen.getByRole("button", { name: "Done" }));
    const content = await waitFor(() => document.querySelector(".cm-content") as HTMLElement);
    content.focus();
    await userEvent.keyboard("x");
    // Without Vim, x is typed.
    await waitFor(() => expect(editorView().state.doc.toString()).toBe("xA\n"));
  });

  describe("preview", () => {
    const preview = () => screen.getByRole("article", { name: "Preview" });
    const editorPane = () => screen.getByTestId("editor-pane");

    it("shows beside the editor by default and updates as you type", async () => {
      fakeBackend({ "a.md": "# Hello\n" });
      render(App);
      await openPage("a");

      expect(within(preview()).getByRole("heading", { level: 1 })).toHaveTextContent("Hello");
      expect(editorPane()).toBeVisible();

      typeAtEnd("\n- [ ] new task\n");

      expect(await within(preview()).findByRole("checkbox", { name: "new task" })).not.toBeChecked();
    });

    it("the layout buttons switch the panes and save the layout", async () => {
      const backend = fakeBackend({ "a.md": "# Hello\n" });
      render(App);
      await openPage("a");
      const layout = screen.getByRole("group", { name: "Layout" });
      expect(within(layout).getByRole("button", { name: "Split" })).toHaveAttribute("aria-pressed", "true");

      await userEvent.click(within(layout).getByRole("button", { name: "Editor" }));
      await waitFor(() => expect(screen.queryByRole("article", { name: "Preview" })).toBeNull());
      expect(editorPane()).toBeVisible();

      await userEvent.click(within(layout).getByRole("button", { name: "Preview" }));
      await waitFor(() => expect(preview()).toBeInTheDocument());
      expect(editorPane()).not.toBeVisible();
      // The editor is only hidden: it still holds the Page.
      expect(editorView().state.doc.toString()).toBe("# Hello\n");

      expect(backend.of("save_settings").map((c) => (c.args.settings as { preview: unknown }).preview)).toEqual([
        { layout: "hidden", scroll_sync: true },
        { layout: "preview-only", scroll_sync: true },
      ]);
    });

    it("opens in the saved layout", async () => {
      fakeBackend(
        { "a.md": "# Hello\n" },
        { settings: { ...defaultSettings(), preview: { layout: "hidden", scroll_sync: false } } },
      );
      render(App);
      await openPage("a");

      expect(screen.queryByRole("article", { name: "Preview" })).toBeNull();
    });

    it("ticking a task saves pending edits, ticks it through the core and shows the result in the editor", async () => {
      const backend = fakeBackend({ "a.md": "# List\n- [ ] milk\n" });
      render(App);
      await openPage("a");
      typeAtEnd("- [ ] eggs\n");

      await userEvent.click(await within(preview()).findByRole("checkbox", { name: "eggs" }));

      await waitFor(() => expect(backend.of("toggle_task")).toHaveLength(1));
      expect(backend.of("toggle_task")[0].args).toEqual({ space: "notes", path: "a.md", line: 3, text: "- [ ] eggs" });
      const order = backend.calls.map((c) => c.cmd).filter((c) => c === "save_page" || c === "toggle_task");
      expect(order).toEqual(["save_page", "toggle_task"]);
      await waitFor(() => expect(editorView().state.doc.toString()).toBe("# List\n- [ ] milk\n- [x] eggs\n"));
      expect(within(preview()).getByRole("checkbox", { name: "eggs" })).toBeChecked();

      // The core wrote it: it isn't saved again.
      await new Promise((r) => setTimeout(r, SAVE_DELAY_MS * 2));
      expect(backend.of("save_page")).toHaveLength(1);
      expect(screen.getByText("Saved")).toBeInTheDocument();
    });

    it("a tick the core refuses is shown and changes nothing", async () => {
      const backend = fakeBackend({ "a.md": "- [ ] milk\n" });
      render(App);
      await openPage("a");
      backend.pages["a.md"] = "- [ ] changed on disk\n";

      await userEvent.click(within(preview()).getByRole("checkbox", { name: "milk" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't tick the task: line 1 of `a.md` has changed");
      expect(editorView().state.doc.toString()).toBe("- [ ] milk\n");
    });
  });

  describe("changes made outside slate", () => {
    const notice = () => screen.queryByRole("region", { name: "Changed outside slate" });

    it("reload the open Page keeping the cursor, and flash the changed lines", async () => {
      const backend = fakeBackend({ "a.md": "one\ntwo\nthree\n" });
      render(App);
      const content = await openPage("a");
      cursorTo(3, 2);

      await backend.outside({ "a.md": "one, edited\nadded\ntwo\nthree\n" });

      await waitFor(() => expect(editorView().state.doc.toString()).toBe("one, edited\nadded\ntwo\nthree\n"));
      expect(cursor()).toEqual({ line: 4, column: 2 });
      const flashed = () => Array.from(content.querySelectorAll(".cm-changed-line")).map((l) => l.textContent);
      expect(flashed()).toEqual(["one, edited", "added"]);
      expect(within(screen.getByRole("article", { name: "Preview" })).getByText("added", { exact: false })).toBeInTheDocument();
      await waitFor(() => expect(flashed()).toEqual([]), { timeout: FLASH_MS * 2 });
      // It came from disk: it isn't saved back.
      expect(backend.of("save_page")).toEqual([]);
      expect(screen.getByText("Saved")).toBeInTheDocument();
    });

    it("leave the open Page alone when another Page changed", async () => {
      const backend = fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
      render(App);
      await openPage("a");

      await backend.outside({ "b.md": "B, edited\n" });
      await settle(50);

      expect(backend.of("read_page")).toHaveLength(1);
      expect(editorView().state.doc.toString()).toBe("A\n");
    });

    it("keep unsaved edits, hold saving and offer to reload from disk", async () => {
      const backend = fakeBackend({ "a.md": "one\n" });
      render(App);
      await openPage("a");
      typeAtEnd("mine\n");

      await backend.outside({ "a.md": "one\ntheirs\n" });

      expect(await screen.findByRole("region", { name: "Changed outside slate" })).toHaveTextContent(
        "a.md changed outside slate while you were editing",
      );
      expect(editorView().state.doc.toString()).toBe("one\nmine\n");
      await settle();
      expect(backend.of("save_page")).toEqual([]);
      expect(backend.pages["a.md"]).toBe("one\ntheirs\n");

      await userEvent.click(screen.getByRole("button", { name: /Reload from disk/ }));

      await waitFor(() => expect(editorView().state.doc.toString()).toBe("one\ntheirs\n"));
      expect(notice()).toBeNull();
      // The edits dropped are kept in the Space's data folder, and it says where.
      expect(backend.kept.map(({ space, path, text }) => ({ space, path, text }))).toEqual([
        { space: "notes", path: "a.md", text: "one\nmine\n" },
      ]);
      expect(screen.getByText("Your edits are kept at /data/notes/conflicts/a.2026-12-24T09-30-00.md")).toBeInTheDocument();
      await settle();
      expect(backend.of("save_page")).toEqual([]);
      expect(screen.getByText("Saved")).toBeInTheDocument();
    });

    it("keeping my edits saves them over the outside change", async () => {
      const backend = fakeBackend({ "a.md": "one\n" });
      render(App);
      await openPage("a");
      typeAtEnd("mine\n");
      await backend.outside({ "a.md": "one\ntheirs\n" });
      await screen.findByRole("region", { name: "Changed outside slate" });

      await userEvent.click(screen.getByRole("button", { name: /Keep my edits/ }));

      await waitFor(() => expect(backend.of("save_page")).toHaveLength(1));
      expect(backend.pages["a.md"]).toBe("one\nmine\n");
      expect(notice()).toBeNull();
      // The disk's text written over is kept in the Space's data folder, and it says where.
      expect(backend.kept.map(({ path, text }) => ({ path, text }))).toEqual([{ path: "a.md", text: "one\ntheirs\n" }]);
      expect(
        await screen.findByText("The version from disk is kept at /data/notes/conflicts/a.2026-12-24T09-30-00.md"),
      ).toBeInTheDocument();
    });

    it("a save the core refuses, because the Page changed on disk before the app heard, shows the notice instead of writing over it", async () => {
      const backend = fakeBackend({ "a.md": "one\n" });
      render(App);
      await openPage("a");
      typeAtEnd("mine\n");
      // Written outside slate; the watcher hasn't told the app yet.
      backend.pages["a.md"] = "one\ntheirs\n";

      expect(
        await screen.findByRole("region", { name: "Changed outside slate" }, { timeout: SAVE_DELAY_MS * 3 }),
      ).toHaveTextContent("a.md changed outside slate while you were editing");
      expect(backend.of("save_page")[0].args).toMatchObject({ base: "one\n", text: "one\nmine\n" });
      expect(backend.pages["a.md"]).toBe("one\ntheirs\n");
      expect(editorView().state.doc.toString()).toBe("one\nmine\n");
      expect(screen.getByText("Edited")).toBeInTheDocument();
      await settle();
      expect(backend.of("save_page")).toHaveLength(1);

      await userEvent.click(screen.getByRole("button", { name: /Reload from disk/ }));

      await waitFor(() => expect(editorView().state.doc.toString()).toBe("one\ntheirs\n"));
      expect(backend.pages["a.md"]).toBe("one\ntheirs\n");
    });

    it("update the tree when Pages are added, removed or renamed", async () => {
      const backend = fakeBackend({ "a.md": "A\n", "old.md": "O\n" });
      render(App);
      const tree = await screen.findByRole("tree", { name: "Pages" });
      await within(tree).findByRole("button", { name: "old" });

      await backend.outside({ "old.md": null, "renamed.md": "O\n", "new.md": "N\n" });

      await waitFor(() =>
        expect(within(tree).getAllByRole("button").map((b) => b.textContent?.trim())).toEqual(["a", "new", "renamed"]),
      );
    });
  });

  describe("chips", () => {
    const PAGE = "# Plan\n* [ ] Ship [status: awaiting-you] [priority: 1] [id: TICK-007]\n- [ ] plain [estimate: 3]\n";

    it("show Card attributes as chips in the editor, and the raw text on the cursor's line", async () => {
      fakeBackend({ "a.md": PAGE });
      render(App);
      const content = await openPage("a");
      const line2 = () => content.querySelectorAll(".cm-line")[1] as HTMLElement;

      await waitFor(() => expect(line2().querySelectorAll(".chip")).toHaveLength(3));
      const chips = Array.from(line2().querySelectorAll<HTMLElement>(".chip"));
      expect(chips.map((c) => [c.getAttribute("aria-label"), c.textContent])).toEqual([
        ["status: awaiting-you", "awaiting-you"],
        ["priority: 1", "P1"],
        ["id: TICK-007", "TICK-007"],
      ]);
      expect(chips[0].style.getPropertyValue("--chip-color")).toBe("var(--chips-awaiting-you)");
      expect(chips[1]).toHaveClass("chip-filled");
      expect(line2()).not.toHaveTextContent("[status:");
      expect(content).toHaveTextContent("plain [estimate: 3]");

      cursorTo(2, 0);

      await waitFor(() => expect(line2().querySelectorAll(".chip")).toHaveLength(0));
      expect(line2()).toHaveTextContent("* [ ] Ship [status: awaiting-you] [priority: 1] [id: TICK-007]");
      // Only the view changes: the text is all still there.
      expect(editorView().state.doc.toString()).toBe(PAGE);
    });

    it("show in the preview", async () => {
      fakeBackend({ "a.md": PAGE });
      render(App);
      await openPage("a");

      const preview = screen.getByRole("article", { name: "Preview" });
      expect(within(preview).getByLabelText("status: awaiting-you")).toHaveTextContent("awaiting-you");
      expect(within(preview).getByLabelText("priority: 1")).toHaveClass("chip-filled");
    });
  });

  describe("typing while a tick is in flight", () => {
    const preview = () => screen.getByRole("article", { name: "Preview" });

    it("keeps what was typed and merges the tick into it", async () => {
      const backend = fakeBackend({ "a.md": "- [ ] milk\n- [ ] eggs\n" });
      render(App);
      await openPage("a");
      const release = backend.hold("toggle_task");

      await userEvent.click(within(preview()).getByRole("checkbox", { name: "milk" }));
      await waitFor(() => expect(backend.of("toggle_task")).toHaveLength(1));
      typeAtEnd("bread\n");
      release();

      await waitFor(() => expect(editorView().state.doc.toString()).toBe("- [x] milk\n- [ ] eggs\nbread\n"));
      await waitFor(() => expect(backend.pages["a.md"]).toBe("- [x] milk\n- [ ] eggs\nbread\n"), {
        timeout: SAVE_DELAY_MS * 3,
      });
      expect(within(preview()).getByRole("checkbox", { name: "milk" })).toBeChecked();
    });

    it("refuses the tick, keeping the typing, if the task's line was edited meanwhile", async () => {
      const backend = fakeBackend({ "a.md": "- [ ] milk\n- [ ] eggs\n" });
      render(App);
      await openPage("a");
      const release = backend.hold("toggle_task");

      await userEvent.click(within(preview()).getByRole("checkbox", { name: "milk" }));
      await waitFor(() => expect(backend.of("toggle_task")).toHaveLength(1));
      typeAt(1, 10, " and oat milk");
      release();

      expect(await screen.findByRole("alert")).toHaveTextContent(
        "Didn't tick the task: its line was edited while it was being ticked; tick it again",
      );
      expect(editorView().state.doc.toString()).toBe("- [ ] milk and oat milk\n- [ ] eggs\n");
      await waitFor(() => expect(backend.pages["a.md"]).toBe("- [ ] milk and oat milk\n- [ ] eggs\n"), {
        timeout: SAVE_DELAY_MS * 3,
      });

      // The core's tick is in the undo history, one step back.
      (document.querySelector(".cm-content") as HTMLElement).focus();
      await userEvent.keyboard("u");
      await waitFor(() => expect(editorView().state.doc.toString()).toBe("- [x] milk\n- [ ] eggs\n"));
      await waitFor(() => expect(backend.pages["a.md"]).toBe("- [x] milk\n- [ ] eggs\n"), {
        timeout: SAVE_DELAY_MS * 3,
      });
    });

    it("a tick that comes back after another Page opened leaves that Page alone", async () => {
      const backend = fakeBackend({ "a.md": "- [ ] milk\n", "b.md": "B\n" });
      render(App);
      await openPage("a");
      const release = backend.hold("toggle_task");

      await userEvent.click(within(preview()).getByRole("checkbox", { name: "milk" }));
      await waitFor(() => expect(backend.of("toggle_task")).toHaveLength(1));
      await userEvent.click(screen.getByRole("button", { name: "b" }));
      await waitFor(() => expect(editorView().state.doc.toString()).toBe("B\n"));
      release();
      await settle();

      expect(editorView().state.doc.toString()).toBe("B\n");
      expect(backend.pages["b.md"]).toBe("B\n");
      expect(screen.queryByRole("alert")).toBeNull();
      typeAtEnd("more");
      await waitFor(() => expect(backend.pages["b.md"]).toBe("B\nmore"), { timeout: SAVE_DELAY_MS * 3 });
    });
  });
});
