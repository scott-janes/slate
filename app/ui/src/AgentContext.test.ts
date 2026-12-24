// Agent context (TICK-024, after Takuya Matsuyama's agentic Neovim setup):
// SPC y f copies `<absolute path>#L<line>` (a range in visual mode), SPC y c
// copies the visual selection as a fenced block headed `<path>:<a>-<b>`;
// pasting or dropping an image saves it beside the Page through the core
// and inserts `![](assets/…)`, which the preview shows; `<!-- claude: -->`
// instructions are hidden in the preview. `invoke` is faked.
import { EditorView } from "@codemirror/view";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PAGE = "# Plan\n\nfirst\nsecond\nthird\nfourth\n";

/** Opens a top-level Page from the file tree and focuses the editor. */
async function openPage(path: string) {
  const row = await waitFor(() => {
    const found = document.querySelector<HTMLElement>(`[aria-label=Sidebar] [data-kind=page][data-path="${path}"]`);
    if (!found) throw new Error(`no page row ${path}`);
    return found;
  });
  await userEvent.click(row);
  const content = await waitFor(() => {
    const content = document.querySelector(".cm-content");
    if (!content) throw new Error("no editor yet");
    return content as HTMLElement;
  });
  content.focus();
  return content;
}

const view = () => EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
const docText = () => view().state.doc.toString();
const cursorTo = (line: number) => view().dispatch({ selection: { anchor: view().state.doc.line(line).from } });
/** The newest notice toast. */
const notice = () => screen.getAllByRole("status", { name: "Notice" }).at(-1);

/** The fake Space's folder (`spaceInfo`'s path for `notes`). */
const ROOT = "/Users/me/notes";

describe("SPC y f: a file:line reference", () => {
  it("copies <absolute path>#L<line> for the cursor's line", async () => {
    const backend = fakeBackend({ "a.md": PAGE });
    render(App);
    await openPage("a.md");
    cursorTo(4);

    await userEvent.keyboard(" yf");

    await waitFor(() => expect(backend.system.clipboard).toBe(`${ROOT}/a.md#L4`));
    expect(notice()).toHaveTextContent(`Copied: ${ROOT}/a.md#L4`);
  });

  it("in visual mode copies the range #L<a>-L<b> and leaves visual mode", async () => {
    const backend = fakeBackend({ "a.md": PAGE });
    render(App);
    await openPage("a.md");
    cursorTo(3);

    await userEvent.keyboard("V5G");
    expect(screen.getByTestId("status-mode")).toHaveTextContent("V-LINE");
    await userEvent.keyboard(" yf");

    await waitFor(() => expect(backend.system.clipboard).toBe(`${ROOT}/a.md#L3-L5`));
    expect(screen.getByTestId("status-mode")).toHaveTextContent("NORMAL");
  });
});

describe("SPC y c: the selection as a code block", () => {
  it("copies the selected lines fenced with the language from the extension, headed <path>:<a>-<b>", async () => {
    const backend = fakeBackend({ "a.md": PAGE });
    render(App);
    await openPage("a.md");
    cursorTo(4);

    await userEvent.keyboard("V5G yc");

    await waitFor(() =>
      expect(backend.system.clipboard).toBe(`${ROOT}/a.md:4-5\n\`\`\`markdown\nsecond\nthird\n\`\`\`\n`),
    );
  });

  it("uses a longer fence when the lines hold one", async () => {
    const backend = fakeBackend({ "a.md": "intro\n```ts\nx\n```\n" });
    render(App);
    await openPage("a.md");
    cursorTo(2);

    await userEvent.keyboard("V4G yc");

    await waitFor(() =>
      expect(backend.system.clipboard).toBe(`${ROOT}/a.md:2-4\n\`\`\`\`markdown\n\`\`\`ts\nx\n\`\`\`\n\`\`\`\`\n`),
    );
  });

  it("y is the Copy group in which-key, and both are in the palette", async () => {
    fakeBackend({ "a.md": PAGE });
    render(App);
    await openPage("a.md");

    await userEvent.keyboard(" y");
    const panel = await screen.findByRole("dialog", { name: "Leader keys" });
    const items = within(panel)
      .getAllByRole("listitem")
      .map((li) => li.textContent?.replace(/\s+/g, " ").trim());
    expect(items).toEqual(["c → Copy selection as code block", "f → Copy file:line reference", "y → Copy link"]);
    await userEvent.keyboard("{Escape}");

    await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");
    const palette = await screen.findByRole("dialog", { name: "Commands" });
    const options = await waitFor(() => within(palette).getAllByRole("option").map((o) => o.textContent ?? ""));
    expect(options.find((o) => o.includes("Copy file:line reference"))).toContain("SPC y f");
    expect(options.find((o) => o.includes("Copy selection as code block"))).toContain("SPC y c");
  });
});

/** A paste (or drop) event carrying `files`. */
function transfer(files: File[]) {
  return { files, types: ["Files"], getData: () => "", items: files.map((f) => ({ kind: "file", type: f.type, getAsFile: () => f })) };
}

describe("pasted and dropped images", () => {
  it("a pasted image is saved beside the Page through the core and ![](assets/…) goes in at the cursor (insert mode)", async () => {
    const backend = fakeBackend({ "a.md": PAGE });
    render(App);
    const content = await openPage("a.md");
    cursorTo(3);
    await userEvent.keyboard("i");

    fireEvent.paste(content, { clipboardData: transfer([new File(["png!"], "image.png", { type: "image/png" })]) });

    await waitFor(() => expect(docText()).toBe("# Plan\n\n![](assets/a-1.png)first\nsecond\nthird\nfourth\n"));
    expect(backend.of("save_image").map((c) => c.args)).toEqual([
      { space: "notes", path: "a.md", ext: "png", data: btoa("png!") },
    ]);
    expect(backend.images["assets/a-1.png"]).toBe(btoa("png!"));
  });

  it("a dropped image goes in too, the next number, and the preview shows it as a data URL from the core", async () => {
    const backend = fakeBackend({ "a.md": "# Plan\n\n![](assets/a-1.png)\n" }, { images: { "assets/a-1.png": btoa("one") } });
    render(App);
    const content = await openPage("a.md");
    view().dispatch({ selection: { anchor: docText().length } });

    fireEvent.drop(content, { dataTransfer: transfer([new File(["two"], "shot.jpeg", { type: "image/jpeg" })]) });

    await waitFor(() => expect(docText()).toBe("# Plan\n\n![](assets/a-1.png)\n![](assets/a-2.jpg)"));
    const preview = screen.getByTestId("preview");
    await waitFor(() => {
      const srcs = Array.from(preview.querySelectorAll("img")).map((i) => i.getAttribute("src"));
      expect(srcs).toEqual([`data:image/png;base64,${btoa("one")}`, `data:image/jpeg;base64,${btoa("two")}`]);
    });
    expect(backend.of("page_image").map((c) => c.args)[0]).toEqual({ space: "notes", path: "a.md", link: "assets/a-1.png" });
  });

  it("a paste without an image is the editor's own; a failed save says why and inserts nothing", async () => {
    const backend = fakeBackend({ "a.md": "# A\n" });
    backend.fail("save_image", "slate saves png, jpg, jpeg, gif and webp images, not `tiff`");
    render(App);
    const content = await openPage("a.md");

    fireEvent.paste(content, { clipboardData: transfer([new File(["x"], "x.tiff", { type: "image/tiff" })]) });

    expect(await screen.findByRole("alert")).toHaveTextContent("not `tiff`");
    expect(docText()).toBe("# A\n");
  });
});

describe("<!-- claude: --> instructions", () => {
  it("are hidden in the preview and dimmed in the editor", async () => {
    fakeBackend({ "a.md": "# A\n\n<!-- claude: fill this in -->\nBody\n" });
    render(App);
    await openPage("a.md");

    const preview = screen.getByTestId("preview");
    await waitFor(() => expect(preview).toHaveTextContent("Body"));
    expect(preview).not.toHaveTextContent("fill this in");
    expect(document.querySelector(".cm-claude-comment")).toHaveTextContent("<!-- claude: fill this in -->");
  });
});
