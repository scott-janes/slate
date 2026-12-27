// The editor with the frontmatter hidden (WRITE's default, TICK-034): the
// YAML stays in the document, so line numbers stay true to the file, and
// Vim motions keep the cursor out of it: `gg` goes to the first body line.
// `zf` asks the window to show or hide it.
import { EditorView } from "@codemirror/view";
import { render, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { defaultSettings, fakeBackend } from "../test-fakes";
import Editor from "./Editor.svelte";
import type { EditorStatus } from "./editor";

const TEXT = "---\ntype: ticket\nstatus: doing\n---\n# Title\n\nBody line\nlast\n";

function setup(showFrontmatter = false) {
  fakeBackend({});
  const onstatus = vi.fn<(s: EditorStatus) => void>();
  const ontogglefrontmatter = vi.fn();
  const editor = { ...defaultSettings().editor, line_numbers: "absolute" as const };
  render(Editor, {
    props: { page: { path: "a.md", text: TEXT }, editor, showFrontmatter, onchange: () => {}, onstatus, ontogglefrontmatter },
  });
  (document.querySelector(".cm-content") as HTMLElement).focus();
  return { onstatus, ontogglefrontmatter };
}

const view = () => EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
const line = () => view().state.doc.lineAt(view().state.selection.main.head).number;

describe("hidden frontmatter", () => {
  it("opens with the cursor on the first body line, the YAML still in the document", () => {
    setup();
    expect(line()).toBe(5);
    expect(view().state.doc.toString()).toBe(TEXT);
    // Hidden without a marker: the header's pills show it.
    expect(document.querySelector(".cm-content")).not.toHaveTextContent("status: doing");
  });

  it("gg goes to the first body line, and k stops there", async () => {
    setup();
    await userEvent.keyboard("G");
    await waitFor(() => expect(line()).toBe(9));
    await userEvent.keyboard("gg");
    await waitFor(() => expect(line()).toBe(5));
    await userEvent.keyboard("k");
    expect(line()).toBe(5);
    await userEvent.keyboard("7gg");
    await waitFor(() => expect(line()).toBe(7));
  });

  it("line numbers stay true to the file: the status bar and the gutter say line 5 for the title", async () => {
    const { onstatus } = setup();
    await userEvent.keyboard("Ggg");
    await waitFor(() => expect(onstatus).toHaveBeenLastCalledWith(expect.objectContaining({ line: 5 })));
    const numbers = [...document.querySelectorAll(".cm-lineNumbers .cm-gutterElement")].map((e) => e.textContent);
    expect(numbers).toContain("5");
    expect(numbers).not.toContain("2");
  });

  it("shown, gg goes to the top as usual", async () => {
    setup(true);
    await userEvent.keyboard("Ggg");
    await waitFor(() => expect(line()).toBe(1));
  });

  it("zf asks to show or hide the frontmatter", async () => {
    const { ontogglefrontmatter } = setup();
    await userEvent.keyboard("zf");
    await waitFor(() => expect(ontogglefrontmatter).toHaveBeenCalledOnce());
  });
});
