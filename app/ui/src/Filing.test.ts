// TICK-022: Unfiled Pages (the Inbox's plans and notes) in BOARD's sidebar
// and on the Board, filing a plan to a project with `f` (the sidebar, a
// Board card, WRITE's Files list and the palette), and the keys that open
// Settings and Help. The core's filing rules are tested in Rust; `invoke`
// is faked.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const CSV = "inbox/csv-import.md";
const pages = (): Record<string, string> => ({
  [CSV]: "---\ntype: plan\nstate: draft\n---\n# CSV import\n\n* [ ] Parse\n",
  "inbox/reading-list.md": "An idea\n",
  "inbox/cards.md": "* [ ] A [status: awaiting-you]\n",
  "projects/budget-app/plans/2026-12-02-budgets/plan.md": "---\ntype: plan\nstate: done\n---\n# Budgets\n",
  "projects/slate/plans/v1/plan.md": "---\ntype: plan\nstate: active\n---\n# v1\n",
});

const sidebar = () => screen.getByRole("complementary", { name: "Sidebar" });
const cardOf = (title: string) =>
  Array.from(document.querySelectorAll<HTMLElement>("[data-card]")).find((c) => c.querySelector("[data-card-title]")?.textContent?.trim() === title);

async function plan() {
  const backend = fakeBackend(pages(), { mode: "plan" });
  render(App);
  await waitFor(() => expect(cardOf("CSV import")).toBeTruthy());
  return backend;
}

/** Focuses the Board and selects the card titled `title` by clicking its column then j/k. */
async function selectCard(title: string) {
  const view = document.querySelector<HTMLElement>("[data-pane=view]")!;
  view.focus();
  const target = cardOf(title)!;
  const column = target.closest<HTMLElement>("section[data-column]")!;
  const columns = Array.from(document.querySelectorAll("section[data-column]"));
  for (let i = 0; i < columns.length; i++) await userEvent.keyboard("h");
  for (let i = 0; i < columns.indexOf(column); i++) await userEvent.keyboard("l");
  const cards = Array.from(column.querySelectorAll("[data-card]"));
  for (let i = 0; i < cards.indexOf(target); i++) await userEvent.keyboard("j");
}

describe("No project", () => {
  it("BOARD's sidebar lists the Inbox's plans and notes, with a count, above the plans", async () => {
    await plan();

    const unfiled = await within(sidebar()).findByRole("region", { name: "No project" });
    expect(within(unfiled).getAllByRole("button").map((b) => b.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "CSV import draft",
      "reading-list note",
    ]);
    expect(unfiled).toHaveTextContent("No project 2");
  });

  it("an Inbox Page's card reads Not in a project · f to file; u shows only Unfiled cards", async () => {
    await plan();

    expect(within(cardOf("CSV import")!).getByTestId("unfiled")).toHaveTextContent("No project · f to move");
    expect(within(cardOf("v1")!).queryByTestId("unfiled")).toBeNull();

    document.querySelector<HTMLElement>("[data-pane=view]")!.focus();
    await userEvent.keyboard("u");
    expect(cardOf("v1")).toBeUndefined();
    expect(cardOf("CSV import")).toBeTruthy();
    expect(screen.getByRole("checkbox", { name: "Only Pages with no project", hidden: true })).toBeChecked();
    await userEvent.keyboard("u");
    expect(cardOf("v1")).toBeTruthy();
  });
});

describe("Move to project", () => {
  it("f on an Unfiled card asks which project; <cr> files it through the core and says where", async () => {
    const backend = await plan();
    await selectCard("CSV import");
    expect(screen.getByRole("note", { name: "Card keys" })).toHaveTextContent("f move to project");

    await userEvent.keyboard("f");
    const dialog = await screen.findByRole("dialog", { name: "Move to project" });
    await waitFor(() =>
      expect(within(dialog).getAllByRole("option").map((o) => o.textContent?.replace(/\s+/g, " ").trim())).toEqual([
        "budget-app 1 plan",
        "slate 1 plan",
        "New project… <c-n>",
      ]),
    );
    await userEvent.keyboard("sla{Enter}");

    await waitFor(() =>
      expect(backend.of("file_plan").map((c) => c.args)).toEqual([{ space: "notes", plan: CSV, project: "slate" }]),
    );
    expect(await screen.findByRole("status", { name: "Notice" })).toHaveTextContent(
      "Moved to projects/slate/plans/2026-12-24-csv-import/",
    );
    await waitFor(() => expect(within(cardOf("CSV import")!).queryByTestId("unfiled")).toBeNull());
    await waitFor(() => expect(within(sidebar()).queryByRole("button", { name: /CSV import draft/ })).toBeNull());
  });

  it("New project… asks for a name and files the plan there", async () => {
    const backend = await plan();
    await selectCard("CSV import");

    await userEvent.keyboard("f");
    await screen.findByRole("dialog", { name: "Move to project" });
    await userEvent.keyboard("{Control>}n{/Control}");
    await userEvent.type(screen.getByRole("textbox", { name: "New project name" }), "budget-v2{Enter}");

    await waitFor(() => expect(backend.of("file_plan").map((c) => c.args.project)).toEqual(["budget-v2"]));
  });

  it("<esc> cancels; nothing moves", async () => {
    const backend = await plan();
    const row = await within(sidebar()).findByRole("button", { name: /reading-list/ });
    row.focus();

    await userEvent.keyboard("f");
    await screen.findByRole("dialog", { name: "Move to project" });
    await userEvent.keyboard("{Escape}");

    expect(screen.queryByRole("dialog", { name: "Move to project" })).toBeNull();
    expect(backend.of("file_plan")).toEqual([]);
  });

  it("f in BOARD's sidebar files the Unfiled Page or the plan of the row", async () => {
    const backend = await plan();
    (await within(sidebar()).findByRole("button", { name: /reading-list/ })).focus();

    await userEvent.keyboard("f");
    await screen.findByRole("dialog", { name: "Move to project" });
    await userEvent.keyboard("{Enter}");

    await waitFor(() =>
      expect(backend.of("file_plan").map((c) => c.args)).toEqual([
        { space: "notes", plan: "inbox/reading-list.md", project: "budget-app" },
      ]),
    );
  });

  it("f on a card that isn't Unfiled says what f is for", async () => {
    await plan();
    await selectCard("v1");

    await userEvent.keyboard("f");

    expect(await screen.findByRole("alert")).toHaveTextContent("f moves a plan with no project");
    expect(screen.queryByRole("dialog", { name: "Move to project" })).toBeNull();
  });

  it("the palette's File to project… files the Page open in WRITE, which follows it", async () => {
    const backend = fakeBackend(pages(), { mode: "write", page: CSV });
    render(App);
    await waitFor(() => expect(document.querySelector(".cm-content")).toBeTruthy());
    document.querySelector<HTMLElement>(".cm-content")!.focus();

    await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");
    const palette = await screen.findByRole("dialog", { name: "Commands" });
    await userEvent.keyboard("Move to project");
    await waitFor(() => expect(within(palette).getAllByRole("option")[0]).toHaveTextContent("Move to project…"));
    await userEvent.keyboard("{Enter}");
    await screen.findByRole("dialog", { name: "Move to project" });
    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(backend.of("file_plan").map((c) => c.args.project)).toEqual(["budget-app"]));
    await waitFor(() =>
      expect(screen.getByRole("main").querySelector("header [title]")).toHaveAttribute(
        "title",
        "projects/budget-app/plans/2026-12-24-csv-import/plan.md",
      ),
    );
  });
});

describe("Settings and Help keys", () => {
  async function app() {
    fakeBackend({ "a.md": "hello\n" }, { mode: "write", page: "a.md" });
    render(App);
    const content = await waitFor(() => {
      const found = document.querySelector<HTMLElement>(".cm-content");
      if (!found) throw new Error("no editor yet");
      return found;
    });
    content.focus();
  }

  it("SPC , opens Settings, focused; <esc> closes it", async () => {
    await app();

    await userEvent.keyboard(" ,");
    const nav = await screen.findByRole("navigation", { name: "Settings sections" });
    // Settings loads the first time it opens, then takes focus.
    await waitFor(() => expect(within(nav).getByRole("button", { name: "Appearance" })).toHaveFocus());

    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("navigation", { name: "Settings sections" })).toBeNull());
  });

  it("SPC ? and F1 open Help, at Start here", async () => {
    await app();

    await userEvent.keyboard(" ?");
    expect(await screen.findByRole("article", { name: "Start here" })).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("article", { name: "Start here" })).toBeNull());

    document.querySelector<HTMLElement>(".cm-content")!.focus();
    await userEvent.keyboard("{F1}");
    expect(await screen.findByRole("navigation", { name: "Help topics" })).toBeInTheDocument();
  });

  it("? on a view (or a footer's ? more) opens Help at Reference: keys, where every key is", async () => {
    fakeBackend({ "todo.md": "* [ ] Call the bank\n" }, { mode: "today" });
    render(App);
    const view = await waitFor(() => {
      const found = document.querySelector<HTMLElement>("[data-pane=view]");
      if (!found) throw new Error("no view yet");
      return found;
    });
    view.focus();

    await userEvent.keyboard("?");

    expect(await screen.findByRole("article", { name: "Reference: keys" })).toBeInTheDocument();
  });

  it("the palette lists Settings with ⌘, and Help with F1", async () => {
    await app();

    await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");
    const palette = await screen.findByRole("dialog", { name: "Commands" });
    await userEvent.keyboard("Help");
    await waitFor(() => expect(within(palette).getAllByRole("option")[0]).toHaveTextContent(/Help.*SPC \?.*F1/));
  });
});
