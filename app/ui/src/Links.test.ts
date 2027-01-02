// Links out of and into slate (TICK-012): Copy link (SPC y y, the palette)
// gives the open Page a UID through the core and copies its stable
// `slate://` link; Copy for agent (SPC c) copies the core's `/sw:` command
// for it; links in the preview open outside slate (http(s), mailto) or in
// it (`slate://`); and a `slate://` link followed elsewhere opens its Page
// in this window. The core's rules are tested in Rust; `invoke` is faked.
import { EditorView } from "@codemirror/view";
import { emit } from "@tauri-apps/api/event";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { OPEN_LINK_EVENT } from "./lib/api";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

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
}

const docText = () =>
  EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!.state.doc.toString();
/** The newest notice toast. */
const notice = () => screen.getAllByRole("status", { name: "Notice" }).at(-1);

describe("Copy link", () => {
  it("SPC y y gives the open Page a uid through the core, shows it in place, and copies its stable link", async () => {
    const backend = fakeBackend({ "a.md": "# A\n" });
    render(App);
    await openPage("a.md");

    await userEvent.keyboard(" yy");

    await waitFor(() => expect(backend.system.clipboard).toBe("slate://notes/page/fake0001"));
    expect(backend.pages["a.md"]).toBe("---\nuid: fake0001\n---\n# A\n");
    await waitFor(() => expect(docText()).toBe("---\nuid: fake0001\n---\n# A\n"));
    expect(notice()).toHaveTextContent("Copied: slate://notes/page/fake0001");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("a Page with a uid keeps it, and the palette's Copy link copies it too", async () => {
    const backend = fakeBackend({ "a.md": "---\nuid: k3f9x2qa\n---\n# A\n" });
    render(App);
    await openPage("a.md");

    await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");
    const palette = await screen.findByRole("dialog", { name: "Commands" });
    const option = await waitFor(() => within(palette).getAllByRole("option").find((o) => o.textContent?.includes("Copy link"))!);
    expect(option).toHaveTextContent("SPC y y");
    expect(option).not.toHaveTextContent("not yet");
    await userEvent.keyboard("copy link{Enter}");

    await waitFor(() => expect(backend.system.clipboard).toBe("slate://notes/page/k3f9x2qa"));
    expect(backend.pages["a.md"]).toBe("---\nuid: k3f9x2qa\n---\n# A\n");
  });

  it("with no Page open it says to open one", async () => {
    const backend = fakeBackend({ "a.md": "# A\n" });
    render(App);
    await screen.findByRole("button", { name: "a" });

    await userEvent.keyboard(" yy");

    expect(await screen.findByRole("alert")).toHaveTextContent("Open a Page to copy its link");
    expect(backend.of("copy_link")).toEqual([]);
  });
});

describe("Copy for agent", () => {
  it("SPC c copies the core's /sw: command for the open Page", async () => {
    const backend = fakeBackend({ "t.md": "---\ntype: ticket\n---\n# T\n" });
    render(App);
    await openPage("t.md");

    await userEvent.keyboard(" c");

    await waitFor(() => expect(backend.system.clipboard).toMatch(/^\/sw:build "slate:\/\/notes\/page\/[0-9a-z]{8}"$/));
    expect(backend.of("copy_for_agent").at(-1)!.args).toEqual({ space: "notes", path: "t.md", step: null });
    expect(notice()).toHaveTextContent('Copied: /sw:build "slate://notes/page/');
  });

  it("a Page with no command shows the core's reason and copies nothing", async () => {
    const backend = fakeBackend({ "idea.md": "# Idea\n" }, { clipboard: "before" });
    render(App);
    await openPage("idea.md");

    await userEvent.keyboard(" c");

    expect(await screen.findByRole("alert")).toHaveTextContent("Copy for agent has no `/sw:` command for `idea.md`");
    expect(backend.system.clipboard).toBe("before");
  });

  it("works on the Page open in WRITE: from another mode it says so", async () => {
    const backend = fakeBackend({ "t.md": "---\ntype: ticket\n---\n# T\n" }, { page: "t.md", mode: "plan" });
    render(App);
    await waitFor(() => expect(backend.of("read_page").length).toBeGreaterThan(0));
    await waitFor(() => expect(backend.of("board").length).toBeGreaterThan(0));

    await userEvent.keyboard(" c");

    expect(await screen.findByRole("alert")).toHaveTextContent("Copy for agent works on the Page open in WRITE (SPC 1)");
    expect(backend.of("copy_for_agent")).toEqual([]);
  });

  it("is built: the which-key panel no longer marks it not yet", async () => {
    fakeBackend({ "a.md": "# A\n" });
    render(App);
    await openPage("a.md");

    await userEvent.keyboard(" ");
    const panel = await screen.findByRole("dialog", { name: "Leader keys" }, { timeout: 1000 });
    const item = within(panel).getAllByRole("listitem").find((li) => li.textContent?.includes("Copy for agent"))!;
    expect(item).not.toHaveTextContent("not yet");
    await userEvent.keyboard("{Escape}");
  });
});

describe("links in the preview", () => {
  const PAGE = [
    "[site](https://example.com/a) [mail](mailto:me@example.com) [plan](slate://notes/page/k3f9x2qa) [b](b.md)",
    "",
    "bare: slate://work/open/inbox/x",
    "",
  ].join("\n");

  it("http(s) and mailto links open outside slate; slate:// links open in slate; relative ones open their Page", async () => {
    const backend = fakeBackend({ "a.md": PAGE, "b.md": "# B\n" });
    render(App);
    await openPage("a.md");
    const preview = screen.getByRole("article", { name: "Preview" });

    await userEvent.click(within(preview).getByRole("link", { name: "site" }));
    await userEvent.click(within(preview).getByRole("link", { name: "mail" }));
    await userEvent.click(within(preview).getByRole("link", { name: "plan" }));
    await userEvent.click(within(preview).getByRole("link", { name: "slate://work/open/inbox/x" }));

    await waitFor(() => expect(backend.of("open_link")).toHaveLength(2));
    expect(backend.of("open_external").map((c) => c.args.url)).toEqual(["https://example.com/a", "mailto:me@example.com"]);
    expect(backend.of("open_link").map((c) => c.args.link)).toEqual([
      "slate://notes/page/k3f9x2qa",
      "slate://work/open/inbox/x",
    ]);
    expect(docText()).toBe(PAGE);

    await userEvent.click(within(preview).getByRole("link", { name: "b" }));
    await waitFor(() => expect(docText()).toBe("# B\n"));
    expect(backend.of("open_external")).toHaveLength(2);
  });

  it("a slate:// link that can't open shows why", async () => {
    const backend = fakeBackend({ "a.md": PAGE });
    backend.fail("open_link", "`slate://notes/page/k3f9x2qa` names no Page");
    render(App);
    await openPage("a.md");

    await userEvent.click(within(screen.getByRole("article", { name: "Preview" })).getByRole("link", { name: "plan" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("names no Page");
  });
});

describe("a slate:// link followed elsewhere", () => {
  it("opens its Page in this window, in WRITE, even from another mode and when the Page is new to the tree", async () => {
    const backend = fakeBackend({ "a.md": "# A\n" }, { mode: "plan" });
    render(App);
    await waitFor(() => expect(backend.of("board").length).toBeGreaterThan(0));
    backend.pages["inbox/new.md"] = "# New\n";

    await emit(OPEN_LINK_EVENT, "inbox/new.md");

    await waitFor(() => expect(docText()).toBe("# New\n"));
    expect(backend.of("set_mode").at(-1)!.args).toEqual({ mode: "write" });
  });
});
