import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import App from "./App.svelte";
import { SAVE_DELAY_MS } from "./lib/autosave";
import { defaultSettings, fakeBackend } from "./test-fakes";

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
    expect(items).toEqual(["▸plans", "alpha", "zebra"]);
    expect(screen.getByText("notes")).toBeInTheDocument();

    await userEvent.click(within(tree).getByRole("button", { name: /plans/ }));
    expect(within(tree).getByRole("button", { name: "TICK-005" })).toBeInTheDocument();
  });

  it("opening a Page reads it through the core and shows it in the editor with frontmatter hidden", async () => {
    const backend = fakeBackend({ "ticket.md": TICKET });
    render(App);

    const content = await openPage("ticket");

    expect(backend.of("read_page")).toEqual([{ cmd: "read_page", args: { path: "ticket.md" } }]);
    await waitFor(() => expect(content).toHaveTextContent("# App shell"));
    expect(content).not.toHaveTextContent("type: ticket");
    expect(content).toHaveTextContent("frontmatter");
    // The text is all still in the document; only the view hides it.
    expect(editorView().state.doc.toString()).toBe(TICKET);
  });

  it("the toggle shows and hides the frontmatter", async () => {
    fakeBackend({ "ticket.md": TICKET });
    render(App);
    const content = await openPage("ticket");

    await userEvent.click(screen.getByRole("button", { name: "Show frontmatter" }));
    await waitFor(() => expect(content).toHaveTextContent("type: ticket"));

    await userEvent.click(screen.getByRole("button", { name: "Hide frontmatter" }));
    await waitFor(() => expect(content).not.toHaveTextContent("type: ticket"));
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
    expect(backend.of("save_page")[0].args).toEqual({ path: "a.md", text: "hello\nworld" });
    await waitFor(() => expect(screen.getByText("Saved")).toBeInTheDocument());
  });

  it("opening another Page saves pending edits to the first one before reading the next", async () => {
    const backend = fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
    render(App);
    await openPage("a");

    typeAtEnd("more");
    await userEvent.click(screen.getByRole("button", { name: "b" }));

    await waitFor(() => expect(editorView().state.doc.toString()).toBe("B\n"));
    const order = backend.calls.map((c) => c.cmd).filter((c) => c !== "space" && c !== "settings");
    expect(order).toEqual(["read_page", "save_page", "read_page"]);
    expect(backend.pages["a.md"]).toBe("A\nmore");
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
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Theme" }), "Tokyo Night Day");
    await userEvent.click(screen.getByRole("checkbox", { name: "Vim keybindings" }));

    await waitFor(() => expect(backend.of("save_settings")).toHaveLength(2));
    expect(backend.of("save_settings")[1].args).toEqual({
      settings: {
        appearance: { theme: "tokyo-night-day", font_size: 14 },
        editor: { vim: false, line_width: "full", line_numbers: "relative" },
        preview: { layout: "side-by-side", scroll_sync: true },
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
});
