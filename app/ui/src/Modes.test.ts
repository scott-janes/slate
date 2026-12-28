// App modes: SPC 1-4 switch what the window shows (WRITE, BOARD, REVIEW,
// TODAY; INSIGHTS is a mode with no tab: SPC t i, the palette, Settings), lualine's first block
// names the mode in its theme colour, modes not built yet name their
// ticket, the open Page and its editor survive a switch, and each window's
// mode is kept in the session.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";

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

const appMode = () => screen.getByTestId("status-app-mode");
const view = () => screen.getByRole("main");

describe("app modes", () => {
  it("open in WRITE, named in lualine's first block in the mode's colour, the Vim mode beside it", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");

    expect(appMode()).toHaveTextContent("WRITE");
    expect(appMode().style.background).toBe("var(--modes-write)");
    expect(appMode().style.color).toBe("var(--modes-fg)");
    const blocks = Array.from(screen.getByRole("status", { name: "Status bar" }).children);
    expect(blocks.slice(0, 2).map((b) => b.getAttribute("data-testid"))).toEqual(["status-app-mode", "status-mode"]);
    // The mode tabs in the title bar: the active one selected.
    const tabs = screen.getByRole("tablist", { name: "Modes" });
    expect(within(tabs).getAllByRole("tab").map((t) => t.textContent)).toEqual(["1Write", "2Board", "3Review", "4Today"]);
    expect(within(tabs).getByRole("tab", { selected: true })).toHaveTextContent("Write");
  });

  it("a mode tab in the title bar switches to its mode", async () => {
    const backend = fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");

    await userEvent.click(screen.getByRole("tab", { name: "4Today" }));

    expect(appMode()).toHaveTextContent("TODAY");
    expect(screen.getByRole("tab", { name: "4Today", selected: true })).toBeInTheDocument();
    expect(backend.of("set_mode").map((c) => c.args)).toEqual([{ mode: "today" }]);
  });

  it("SPC 2 switches to BOARD (the Board) and records the mode", async () => {
    const backend = fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");

    await userEvent.keyboard(" 2");

    expect(appMode()).toHaveTextContent("BOARD");
    expect(appMode().style.background).toBe("var(--modes-plan)");
    expect(view()).toHaveAccessibleName("BOARD");
    expect(await screen.findByRole("list", { name: "Awaiting you" })).toBeInTheDocument();
    expect(screen.getByTestId("editor-pane")).not.toBeVisible();
    expect(backend.of("set_mode").map((c) => c.args)).toEqual([{ mode: "plan" }]);
  });

  it("REVIEW is SPC 3, TODAY SPC 4; INSIGHTS (its tiles) is SPC t i", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    await screen.findByRole("button", { name: "a" });

    await userEvent.keyboard(" 3");
    expect(appMode()).toHaveTextContent("REVIEW");
    expect(view()).toHaveAccessibleName("REVIEW");
    // REVIEW loads the first time it opens.
    expect(await within(view()).findByRole("region", { name: "Review" })).toBeInTheDocument();
    await userEvent.keyboard(" 4");
    expect(appMode()).toHaveTextContent("TODAY");
    expect(screen.getByTestId("today-header")).toBeInTheDocument();
    await userEvent.keyboard(" ti");
    expect(appMode()).toHaveTextContent("INSIGHTS");
    expect(await within(view()).findByText("Done per day")).toBeInTheDocument();
    // No tab is selected: INSIGHTS has none.
    expect(within(screen.getByRole("tablist", { name: "Modes" })).queryByRole("tab", { selected: true })).toBeNull();
  });

  it("INSIGHTS opens from the palette (Insights) and from Settings' Insights section", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    await screen.findByRole("button", { name: "a" });

    await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");
    const palette = await screen.findByRole("dialog", { name: "Commands" });
    await userEvent.keyboard("insights");
    const option = await waitFor(() => within(palette).getAllByRole("option").find((o) => o.textContent?.includes("Insights"))!);
    expect(option).toHaveTextContent("SPC t i");
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(appMode()).toHaveTextContent("INSIGHTS"));

    await userEvent.keyboard(" 1");
    await userEvent.click(screen.getByRole("button", { name: "Settings" }));
    await userEvent.click(within(await screen.findByRole("navigation", { name: "Settings sections" })).getByRole("button", { name: "Insights" }));
    expect(screen.getByRole("button", { name: "Write the weekly review" })).toHaveAttribute("data-action", "weekly-review");
    await userEvent.click(screen.getByRole("button", { name: "Open Insights" }));
    await waitFor(() => expect(appMode()).toHaveTextContent("INSIGHTS"));
    expect(screen.queryByRole("navigation", { name: "Settings sections" })).toBeNull();
  });

  it("switching away and back keeps the open Page and its editor: text, unsaved edits and cursor", async () => {
    const backend = fakeBackend({ "a.md": "hello\nworld\n" });
    render(App);
    await openPage("a");
    // Vim's j needs layout jsdom hasn't got: put the cursor on line 2 directly.
    editorView().dispatch({ selection: { anchor: 6 } });
    await userEvent.keyboard("x");
    const before = editorView();
    expect(before.state.doc.toString()).toBe("hello\norld\n");

    await userEvent.keyboard(" 3");
    await userEvent.keyboard(" 1");

    expect(appMode()).toHaveTextContent("WRITE");
    expect(screen.getByTestId("editor-pane")).toBeVisible();
    expect(editorView()).toBe(before);
    expect(editorView().state.doc.toString()).toBe("hello\norld\n");
    expect(editorView().state.selection.main.head).toBe(6);
    expect(backend.of("read_page")).toHaveLength(1);
    await waitFor(() => expect(backend.pages["a.md"]).toBe("hello\norld\n"));
  });

  it("SPC b b opens the Board (BOARD mode) and SPC b t opens TODAY", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    await screen.findByRole("button", { name: "a" });

    await userEvent.keyboard(" bb");
    expect(appMode()).toHaveTextContent("BOARD");
    await userEvent.keyboard(" bt");
    expect(appMode()).toHaveTextContent("TODAY");
  });

  it("a window opens in the mode its session had", async () => {
    fakeBackend({ "a.md": "hello\n" }, { mode: "insights", page: "a.md" });
    render(App);

    await waitFor(() => expect(appMode()).toHaveTextContent("INSIGHTS"));
    expect(await within(view()).findByText("Cycle time")).toBeInTheDocument();
  });

  it("the which-key panel lists the modes as ready", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    await openPage("a");

    await userEvent.keyboard(" ");
    const panel = await screen.findByRole("dialog", { name: "Leader keys" }, { timeout: 1000 });

    for (const label of ["WRITE", "BOARD", "REVIEW", "TODAY"]) {
      const item = Array.from(panel.querySelectorAll("li")).find((li) => li.textContent?.includes(label))!;
      expect(item, label).toBeDefined();
      expect(item).not.toHaveTextContent("not yet");
    }
    await userEvent.keyboard("{Escape}");
  });

  it("Settings' Mode accents shows the four mode tabs, then Insights labelled apart", async () => {
    fakeBackend({ "a.md": "hello\n" });
    render(App);
    await screen.findByRole("button", { name: "a" });

    await userEvent.click(screen.getByRole("button", { name: "Settings" }));

    const accents = await screen.findByTestId("mode-accents");
    expect(Array.from(accents.querySelectorAll("[data-mode]")).map((m) => m.textContent?.trim())).toEqual(["Write", "Board", "Review", "Today"]);
    expect(within(accents).getByTestId("accent-insights")).toHaveTextContent("Insights (no tab)");
  });
});
