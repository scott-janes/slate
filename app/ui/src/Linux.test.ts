// The window on Linux (Windows is the same): Ctrl is the shortcuts' key,
// also over the Vim editor; the picker keeps its own Ctrl keys; and there
// are no traffic lights to leave room for.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import App from "./App.svelte";
import { setOs } from "./lib/platform";
import { fakeBackend } from "./test-fakes";

beforeAll(() => void setOs("linux"));
afterAll(() => void setOs("mac"));

const PAGES = { "todo.md": "- [ ] Ship it\n", "ideas.md": "# Ideas\n" };

async function editor() {
  render(App);
  await userEvent.click(
    await waitFor(() => {
      const row = document.querySelector<HTMLElement>('[aria-label=Sidebar] [data-kind=page][data-path="todo.md"]');
      if (!row) throw new Error("no todo row");
      return row;
    }),
  );
  const content = await waitFor(() => {
    const found = document.querySelector<HTMLElement>(".cm-content");
    if (!found) throw new Error("no editor yet");
    return found;
  });
  content.focus();
}

describe("on Linux", () => {
  it("Ctrl+P opens the picker from the Vim editor; in it Ctrl+P is the picker's", async () => {
    fakeBackend(PAGES);
    await editor();
    await userEvent.keyboard("{Control>}p{/Control}");
    const picker = await screen.findByRole("dialog", { name: "Find Pages" });
    await userEvent.keyboard("{Control>}p{/Control}");
    expect(picker).toBeInTheDocument();
    await userEvent.keyboard("{Control>}c{/Control}");
    expect(screen.queryByRole("dialog", { name: "Find Pages" })).toBeNull();
  });

  it("Ctrl+Shift+O opens the Space switcher from the editor, and Super+P is nothing", async () => {
    fakeBackend(PAGES);
    await editor();
    await userEvent.keyboard("{Meta>}p{/Meta}");
    expect(screen.queryByRole("dialog")).toBeNull();
    await userEvent.keyboard("{Control>}{Shift>}O{/Shift}{/Control}");
    expect(await screen.findByText("Ctrl+Enter")).toBeInTheDocument();
  });

  it("the title bar names Ctrl and leaves no room for traffic lights", async () => {
    fakeBackend(PAGES);
    render(App);
    expect(await screen.findByRole("button", { name: /Switch Space \(Ctrl\+Shift\+O\)/ })).toBeInTheDocument();
    expect(screen.queryByTestId("traffic-lights")).toBeNull();
  });

  it("the palette shows them as this keyboard has them", async () => {
    fakeBackend(PAGES);
    await editor();
    await userEvent.keyboard("{Control>}{Shift>}P{/Shift}{/Control}");
    const palette = await screen.findByRole("dialog", { name: "Commands" });
    expect(within(palette).getByRole("option", { name: /Quick switcher/ })).toHaveTextContent("Ctrl+P");
  });
});
