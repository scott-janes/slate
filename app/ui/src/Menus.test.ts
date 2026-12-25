// Right-click menus and the sidebar's header: each item does what its key
// does, on the thing under the pointer (a sidebar row, a REVIEW hunk, a
// grill question), and every sidebar source is a click away.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const sidebar = () => screen.getByRole("complementary", { name: "Sidebar" });
const row = (path: string) => {
  const found = sidebar().querySelector<HTMLElement>(`[data-path="${CSS.escape(path)}"]`);
  if (!found) throw new Error(`no row ${path}`);
  return found;
};
const items = (menu: HTMLElement) => within(menu).getAllByRole("menuitem").map((i) => i.textContent?.replace(/\s+/g, " ").trim());

async function openPage(name: string) {
  await userEvent.click(await screen.findByRole("button", { name }));
  await waitFor(() => {
    if (!document.querySelector(".cm-content")) throw new Error("no editor yet");
  });
}

describe("the tree's right-click menu", () => {
  it("lists the row's actions with their keys", async () => {
    fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
    render(App);
    await openPage("a");

    fireEvent.contextMenu(row("b.md"), { clientX: 120, clientY: 90 });
    const menu = screen.getByRole("menu", { name: "Row menu: b.md" });
    expect(items(menu)).toEqual([
      "Open <cr>",
      "Add a",
      "Dir A",
      "Rename r",
      "Move m",
      "Delete d",
      "File f",
      "Pin SPC h a",
      "Copy link SPC y y",
    ]);
    await waitFor(() => expect(document.activeElement).toBe(menu));
  });

  it("rename asks for the row's new name, as r on it does", async () => {
    fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
    render(App);
    await openPage("a");

    fireEvent.contextMenu(row("b.md"));
    await userEvent.click(screen.getByRole("menuitem", { name: /rename/i }));

    expect(within(sidebar()).getByRole("textbox", { name: "Rename" })).toHaveValue("b.md");
  });

  it("delete asks to confirm for the row, as d does; Pin and Copy link act on the row's Page", async () => {
    const backend = fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
    render(App);
    await openPage("a");

    fireEvent.contextMenu(row("b.md"));
    await userEvent.keyboard("d");
    expect(within(sidebar()).getByRole("alertdialog", { name: "Delete Page" })).toHaveTextContent("Delete b.md?");
    await userEvent.keyboard("n");

    fireEvent.contextMenu(row("b.md"));
    await userEvent.click(screen.getByRole("menuitem", { name: /Pin/ }));
    await waitFor(() => expect(backend.pins.notes).toEqual(["b.md"]));

    fireEvent.contextMenu(row("b.md"));
    await userEvent.click(screen.getByRole("menuitem", { name: /Copy link/ }));
    await waitFor(() => expect(backend.of("copy_link").map((c) => c.args.path)).toEqual(["b.md"]));
  });

  it("<esc> closes the menu and gives the row its focus back", async () => {
    fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
    render(App);
    await openPage("a");

    fireEvent.contextMenu(row("b.md"));
    await userEvent.keyboard("{Escape}");

    expect(screen.queryByRole("menu")).toBeNull();
    expect(document.activeElement).toBe(row("b.md"));
  });
});

describe("the sidebar's header", () => {
  it("every source is a tab in reach (Similar too), with its name as a tooltip", async () => {
    fakeBackend({ "a.md": "A\n" });
    render(App);
    await openPage("a");

    const tabs = within(sidebar()).getAllByRole("tab");
    expect(tabs.map((t) => t.getAttribute("aria-label"))).toEqual(["Files", "Buffers", "Git", "Pins", "Backlinks", "Similar"]);
    await userEvent.click(within(sidebar()).getByRole("tab", { name: "Similar" }));
    expect(within(sidebar()).getByRole("tab", { name: "Similar", selected: true })).toHaveAttribute("title", "Similar (< >)");
  });

  it("+ New Page asks as a does; the filter button filters as / does; hide does what SPC e does", async () => {
    fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
    render(App);
    await openPage("a");

    await userEvent.click(within(sidebar()).getByRole("button", { name: "Add" }));
    const add = screen.getByRole("menu", { name: "Add" });
    expect(items(add)).toEqual(["Add a", "Dir A", "New from template SPC n t", "New template SPC n T"]);
    await userEvent.click(within(add).getByRole("menuitem", { name: /^add/i }));
    expect(within(sidebar()).getByRole("textbox", { name: "New Page" })).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");

    await userEvent.click(within(sidebar()).getByRole("button", { name: "Filter" }));
    expect(within(sidebar()).getByRole("textbox", { name: "Filter" })).toHaveFocus();
    await userEvent.keyboard("{Escape}");

    await userEvent.click(within(sidebar()).getByRole("button", { name: "Hide the sidebar" }));
    expect(sidebar()).toHaveAttribute("data-expanded", "false");
  });
});

describe("other sidebars' row menus", () => {
  it("TODAY's: toggle ticks the todo, as x does", async () => {
    const backend = fakeBackend({ "todo.md": "# Todo\n\n* [ ] Buy milk [due: 2026-12-28]\n" }, { mode: "today" });
    render(App);
    const todo = await waitFor(() => {
      const found = sidebar().querySelector<HTMLElement>("[data-card]");
      if (!found) throw new Error("no todo yet");
      return found;
    });

    fireEvent.contextMenu(todo);
    await userEvent.click(screen.getByRole("menuitem", { name: /toggle/i }));

    await waitFor(() => expect(backend.pagesOf("notes")["todo.md"]).toContain("* [x] Buy milk [due: 2026-12-28]"));
  });
});
