// Quick capture (TICK-016): ⌘⇧Space (in the window, or from any app
// through the system-wide shortcut) opens a float that saves one line into
// the default Space: `Tab` switches Todo / Note, <cr> saves, <esc> cancels,
// and it shows where it saves. The core's rules (the note's name, never
// writing over a Page) are tested in Rust; `invoke` is faked.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend, spaceInfo } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PAGES = { "todo.md": "# Todo\n\n* [ ] Book dentist\n", "Inbox/ideas.md": "# Ideas\n" };

const float = () => screen.findByRole("dialog", { name: "Quick capture" });
const savesTo = (dialog: HTMLElement) => dialog.querySelector("[data-saves-to]")?.textContent?.trim();
const kindPressed = (dialog: HTMLElement) =>
  within(within(dialog).getByRole("group", { name: "Todo or note" }))
    .getAllByRole("button")
    .find((b) => b.getAttribute("aria-pressed") === "true")
    ?.textContent?.trim();

/** Opens the float on `kind` (it opens on the kind saved last; Note at first). */
async function openCapture(kind: "Todo" | "Note" = "Note") {
  render(App);
  await screen.findByRole("main");
  await userEvent.keyboard("{Meta>}{Shift>} {/Shift}{/Meta}");
  const dialog = await float();
  if (kindPressed(dialog) !== kind) await userEvent.keyboard("{Tab}");
  expect(kindPressed(dialog)).toBe(kind);
  return dialog;
}

describe("quick capture", () => {
  it("opens as slate starts with `slate capture`", async () => {
    const backend = fakeBackend(PAGES, { mode: "today", startedByCapture: true });
    render(App);
    expect(await float()).toBeInTheDocument();
    expect(backend.of("take_capture")).toHaveLength(1);
  });

  it("⌘⇧Space opens it on Note at first; Tab toggles Todo / Note, and it says where each saves", async () => {
    fakeBackend(PAGES, { mode: "today" });
    render(App);
    await screen.findByRole("main");
    await userEvent.keyboard("{Meta>}{Shift>} {/Shift}{/Meta}");
    const dialog = await float();

    expect(kindPressed(dialog)).toBe("Note");
    expect(within(dialog).getByRole("textbox", { name: "Note" })).toHaveFocus();
    await userEvent.keyboard("Plan a CSV import");
    await waitFor(() => expect(savesTo(dialog)).toBe("Inbox/plan-a-csv-import.md"));
    expect(dialog).toHaveTextContent("None yet · file it later with f or /sw:grill");

    await userEvent.keyboard("{Tab}");
    expect(kindPressed(dialog)).toBe("Todo");
    await waitFor(() => expect(savesTo(dialog)).toBe("todo.md"));
    expect(within(dialog).getByRole("textbox", { name: "Todo" })).toHaveFocus();
    expect(within(dialog).getByRole("button", { name: /Save todo/ })).toBeEnabled();

    await userEvent.keyboard("{Tab}");
    expect(kindPressed(dialog)).toBe("Note");
  });

  it("Enter saves a note into the Inbox, says so in a toast and closes; it opens on Note next time", async () => {
    const backend = fakeBackend(PAGES, { mode: "today" });
    await openCapture();

    await userEvent.keyboard("Plan a CSV import{Enter}");

    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Quick capture" })).toBeNull());
    expect(backend.of("capture")[0].args).toEqual({ capture: { kind: "note", text: "Plan a CSV import" } });
    expect(backend.pages["Inbox/plan-a-csv-import.md"]).toContain("stage: needs-triage");
    expect(await screen.findByRole("status", { name: "Notice" })).toHaveTextContent("Saved Inbox/plan-a-csv-import.md");
    await userEvent.keyboard("{Meta>}{Shift>} {/Shift}{/Meta}");
    expect(kindPressed(await float())).toBe("Note");
  });

  it("a todo is appended to todo.md and shows in TODAY", async () => {
    const backend = fakeBackend(PAGES, { mode: "today" });
    await openCapture("Todo");

    await userEvent.keyboard("Call the bank{Enter}");

    await waitFor(() => expect(backend.pages["todo.md"]).toBe("# Todo\n\n* [ ] Book dentist\n* [ ] Call the bank\n"));
    expect(await screen.findByRole("status", { name: "Notice" })).toHaveTextContent("Added to todo.md");
    expect(await screen.findAllByText("Call the bank")).not.toHaveLength(0);
  });

  it("Escape cancels without saving; an empty line can't be saved", async () => {
    const backend = fakeBackend(PAGES, { mode: "today" });
    const dialog = await openCapture();

    expect(within(dialog).getByRole("button", { name: /Save note/ })).toBeDisabled();
    await userEvent.keyboard("{Enter}");
    expect(backend.of("capture")).toHaveLength(0);
    await userEvent.keyboard("half a thought{Escape}");

    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Quick capture" })).toBeNull());
    expect(backend.of("capture")).toHaveLength(0);
  });

  it("the system-wide shortcut (from any app) opens it in this window", async () => {
    const backend = fakeBackend(PAGES, { mode: "today" });
    render(App);
    await screen.findByRole("main");

    await backend.quickCapture();

    expect(await float()).toBeInTheDocument();
  });

  it("saves into the default Space, naming it when the window shows another", async () => {
    const backend = fakeBackend(PAGES, {
      mode: "today",
      spaces: [spaceInfo("work"), spaceInfo("home", { default: true })],
    });
    const dialog = await openCapture("Todo");

    await userEvent.keyboard("Fix the gate");
    await waitFor(() => expect(savesTo(dialog)).toBe("todo.md in home"));
    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(backend.pagesOf("home")["todo.md"]).toBe("* [ ] Fix the gate\n"));
    expect(await screen.findByRole("status", { name: "Notice" })).toHaveTextContent("Added to home/todo.md");
  });

  it("a refused save is shown in the float, which stays open with the text", async () => {
    const backend = fakeBackend(PAGES, { mode: "today" });
    backend.fail("capture", "can't write the Inbox: the disk is full");
    const dialog = await openCapture();

    await userEvent.keyboard("Plan a CSV import{Enter}");

    expect(await within(dialog).findByRole("alert")).toHaveTextContent("the disk is full");
    expect(within(dialog).getByRole("textbox", { name: "Note" })).toHaveValue("Plan a CSV import");
  });
});
