// The status bar's right side in every mode: `N awaiting · M doing`, this
// Space's Board (Agent view) counts, following every change in the Space.
// A click on either goes to the Board with that column selected (SPC 2,
// `mode-plan`, is its key). With nothing awaiting or doing, the plain
// "SPC keys ? help" hint shows instead.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { appMode, pages, selectedTitle } from "./Plan.fixture";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const bar = () => screen.getByRole("status", { name: "Status bar" });
const work = () => within(bar()).getByTestId("status-work");

describe("the status bar's work counts", () => {
  it("shows this Space's Board counts in every mode, instead of the plain hint", async () => {
    fakeBackend(pages(), { mode: "today" });
    render(App);

    await waitFor(() => expect(work()).toHaveTextContent("2 awaiting · 2 doing"));
    expect(within(bar()).queryByTestId("status-hint")).toBeNull();
    for (const [keys, mode] of [[" 2", "BOARD"], [" 3", "REVIEW"], [" ti", "INSIGHTS"], [" 1", "WRITE"]]) {
      await userEvent.keyboard(keys);
      await waitFor(() => expect(appMode()).toHaveTextContent(mode));
      expect(work()).toHaveTextContent("2 awaiting · 2 doing");
    }
  });

  it("a click on a count opens the Board with that column selected; each is the mode-plan action", async () => {
    fakeBackend(pages(), { mode: "today" });
    render(App);
    await waitFor(() => expect(work()).toHaveTextContent("2 awaiting"));

    const doing = within(work()).getByRole("button", { name: "2 doing" });
    expect(doing).toHaveAttribute("data-action", "mode-plan");
    expect(doing).toHaveAttribute("title", "The Board's Doing column (SPC 2)");
    await userEvent.click(doing);

    await waitFor(() => expect(appMode()).toHaveTextContent("BOARD"));
    await waitFor(() => expect(selectedTitle()).toBe("Plan — v1"));
    await userEvent.click(within(work()).getByRole("button", { name: "2 awaiting" }));
    await waitFor(() => expect(selectedTitle()).toBe("SPEC-001 — Board"));
  });

  it("follows changes in the Space", async () => {
    const backend = fakeBackend(pages(), { mode: "today" });
    render(App);
    await waitFor(() => expect(work()).toHaveTextContent("2 awaiting · 2 doing"));

    await backend.outside({ "notes/new.md": "---\nstatus: awaiting-you\n---\n# New\n" });

    await waitFor(() => expect(work()).toHaveTextContent("3 awaiting · 2 doing"));
  });

  it("with nothing awaiting or doing, the plain hint shows", async () => {
    fakeBackend({ "a.md": "# A\n" }, { mode: "today" });
    render(App);

    await waitFor(() => expect(within(bar()).getByTestId("status-hint")).toHaveTextContent("SPC keys ? help"));
    expect(within(bar()).queryByTestId("status-work")).toBeNull();
  });
});
