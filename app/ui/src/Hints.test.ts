// Every key hint can be clicked, and a click does what its key does: the
// sidebar footers (on the focused row), the Board's hint lines, the
// which-key panel's entries, REVIEW's hunk float, the Harpoon menu and the
// grill's footer. A click presses the key (`lib/press.ts`), so both take
// the same path through the window's keys.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const sidebar = () => screen.getByRole("complementary", { name: "Sidebar" });
/** The clickable hint for `keys` inside `where`. */
const hint = (where: HTMLElement, keys: string) => {
  const found = where.querySelector<HTMLElement>(`button[data-keys="${CSS.escape(keys)}"]`);
  if (!found) throw new Error(`no hint ${keys}`);
  return found;
};

async function openPage(name: string) {
  await userEvent.click(await screen.findByRole("button", { name }));
  await waitFor(() => {
    if (!document.querySelector(".cm-content")) throw new Error("no editor yet");
  });
}

describe("clickable key hints", () => {
  it("a sidebar footer hint acts on the focused row, as its key does", async () => {
    fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
    render(App);
    await openPage("a");
    const footer = within(sidebar()).getByRole("note", { name: "Sidebar keys" });

    sidebar().querySelector<HTMLElement>('[data-path="b.md"]')!.focus();
    await userEvent.keyboard("r");
    expect(within(sidebar()).getByRole("textbox", { name: "Rename" })).toHaveValue("b.md");
    await userEvent.keyboard("{Escape}");
    expect(within(sidebar()).queryByRole("textbox", { name: "Rename" })).toBeNull();

    sidebar().querySelector<HTMLElement>('[data-path="b.md"]')!.focus();
    await userEvent.click(hint(footer, "r"));
    expect(within(sidebar()).getByRole("textbox", { name: "Rename" })).toHaveValue("b.md");
  });

  it("? more opens Help, as ? does", async () => {
    fakeBackend({ "a.md": "A\n" });
    render(App);
    await openPage("a");
    const footer = within(sidebar()).getByRole("note", { name: "Sidebar keys" });

    await userEvent.click(hint(footer, "?"));

    expect(await screen.findByRole("heading", { name: "Help", level: 1 })).toBeInTheDocument();
  });

  it("the Board's hints: v cycles the view and > moves the selected card on", async () => {
    const backend = fakeBackend(
      { "notes/ask.md": "---\nstatus: awaiting-you\n---\n# Ask me\n" },
      { mode: "plan" },
    );
    render(App);
    await screen.findByRole("button", { name: /Ask me/ });
    const view = () => document.querySelector("[aria-label='Board view'] [aria-pressed=true]")?.textContent?.toLowerCase();
    expect(view()).toBe("agent");

    await userEvent.click(hint(screen.getByLabelText("Board keys"), "v"));
    expect(view()).toBe("personal");
    (document.querySelector("[data-pane=view]") as HTMLElement).focus();
    await userEvent.keyboard("v");
    expect(view()).toBe("all");

    await userEvent.click(hint(screen.getByLabelText("Board keys"), "v"));
    // The footer holds 6 keys and ? more: the card's first 3 (x is in the card menu and Help).
    const cardKeys = screen.getByRole("note", { name: "Card keys" });
    expect(cardKeys.querySelectorAll("[data-keys]").length).toBeLessThanOrEqual(4);
    await userEvent.click(hint(cardKeys, ">"));
    await waitFor(() => expect(backend.of("set_page")).toHaveLength(1));
  });

  it("a which-key entry runs its action, and a group opens its keys", async () => {
    fakeBackend({ "a.md": "A\n" });
    render(App);
    await openPage("a");
    (document.querySelector(".cm-content") as HTMLElement).focus();

    await userEvent.keyboard(" ");
    const panel = await screen.findByRole("dialog", { name: "Leader keys" });
    await userEvent.click(within(panel).getByRole("button", { name: /\+Find/ }));
    await waitFor(() => expect(screen.getByRole("dialog", { name: "Leader keys" })).toHaveTextContent("f → Quick switcher"));
    await userEvent.click(hint(screen.getByRole("dialog", { name: "Leader keys" }), "<bs>"));
    await userEvent.click(within(screen.getByRole("dialog", { name: "Leader keys" })).getByRole("button", { name: /Zen/ }));

    expect(screen.getByTestId("editor-pane")).toHaveAttribute("data-zen", "true");
    expect(screen.queryByRole("dialog", { name: "Leader keys" })).toBeNull();
  });

  it("the Harpoon menu's d hint removes the pin in hand, as d does", async () => {
    const backend = fakeBackend({ "a.md": "A\n", "b.md": "B\n", "c.md": "C\n" }, { pins: { notes: ["a.md", "b.md", "c.md"] } });
    render(App);
    await openPage("a");
    (document.querySelector(".cm-content") as HTMLElement).focus();
    await userEvent.keyboard(" hh");
    const menu = await screen.findByRole("dialog", { name: "Harpoon" });

    await userEvent.keyboard("d");
    await waitFor(() => expect(backend.pins.notes).toEqual(["b.md", "c.md"]));
    await userEvent.click(hint(menu, "d"));
    await waitFor(() => expect(backend.pins.notes).toEqual(["c.md"]));
  });
});
