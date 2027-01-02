// BOARD: the Board's Agent, Personal and All views: todos as line Cards,
// adding one, making a plan from one, Grill with Claude.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { SPEC, pages, titles, selectedTitle, card, appMode, openFilters, board, editorView } from "./Plan.fixture";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

describe("the Board's Agent, Personal and All views", () => {
  const TODOS = "# Todo\n\n* [ ] Book dentist\n* [ ] Paint the shed [status: in-progress]\n* [x] Buy milk [done: 2026-12-23]\n";

  async function todoBoard(extra: Record<string, string> = {}) {
    const backend = fakeBackend(
      { ...pages(), "todo.md": TODOS, "Inbox/ask.md": "* [ ] Ask Sam [status: todo]\n", ...extra },
      { mode: "plan" },
    );
    render(App);
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(2));
    return backend;
  }

  async function personal(extra: Record<string, string> = {}) {
    const backend = await todoBoard(extra);
    await userEvent.keyboard("v");
    await waitFor(() => expect(titles("To do")).toEqual(["Book dentist", "Ask Sam"]));
    return backend;
  }

  it("Agent (the default) is Page cards only; v switches to Personal (todos, one card per line) then All (both)", async () => {
    const backend = await todoBoard();
    expect(titles("To do")).toEqual(["Ideas"]);
    expect(titles("Doing")).toEqual(["Plan — v1", "TICK-001: Board"]);

    await userEvent.keyboard("v");
    await waitFor(() => expect(titles("To do")).toEqual(["Book dentist", "Ask Sam"]));
    expect(titles("Doing")).toEqual(["Paint the shed"]);
    expect(titles("Done")).toEqual(["Buy milk"]);
    expect(screen.queryByRole("list", { name: "Awaiting you" })).toBeNull();
    expect(screen.queryByRole("list", { name: "Blocked" })).toBeNull();
    await openFilters();
    expect(within(screen.getByRole("group", { name: "Board view" })).getByRole("button", { name: "Personal" })).toHaveAttribute("aria-pressed", "true");

    await userEvent.keyboard("v");
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(2));
    expect(titles("To do")).toEqual(["Ideas", "Book dentist", "Ask Sam"]);
    expect(titles("Doing")).toEqual(["Plan — v1", "TICK-001: Board", "Paint the shed"]);
    expect(titles("Blocked")).toEqual(["Keymap"]);
    expect(titles("Done")).toEqual(["Release notes", "Monday notes", "Buy milk"]);

    await openFilters();
    await userEvent.click(within(screen.getByRole("group", { name: "Board view" })).getByRole("button", { name: "Agent" }));
    await waitFor(() => expect(titles("To do")).toEqual(["Ideas"]));
    expect(backend.of("board").map((c) => (c.args.filter as { view: string }).view)).toEqual([
      "agent",
      "personal",
      "all",
      "agent",
    ]);
  });

  it("drag, > and x work on todos as line Cards: Doing sets in-progress, x ticks with the Done date", async () => {
    const backend = await personal();

    await userEvent.keyboard(">");
    await waitFor(() => expect(titles("Doing")).toEqual(["Book dentist", "Paint the shed"]));
    await fireEvent.dragStart(card("Paint the shed"));
    await fireEvent.drop(screen.getByRole("region", { name: "To do" }));
    await waitFor(() => expect(titles("To do")).toEqual(["Paint the shed", "Ask Sam"]));
    await fireEvent.dragStart(card("Ask Sam"));
    await fireEvent.drop(screen.getByRole("region", { name: "Done this week" }));
    await waitFor(() => expect(titles("Done")).toContain("Ask Sam"));

    expect(backend.of("set_task").map((c) => c.args.edit)).toEqual([
      { status: "in-progress" },
      { status: "todo" },
      { done: true },
    ]);
    expect(backend.pages["todo.md"]).toContain("* [ ] Book dentist [status: in-progress]\n");
    expect(backend.pages["Inbox/ask.md"]).toBe("* [x] Ask Sam [status: todo] [done: 2026-12-24]\n");
    expect(backend.of("set_page")).toEqual([]);
  });

  it("<cr> on a todo opens todo.md in WRITE at its line, scrolled into view and highlighted", async () => {
    const filler = Array.from({ length: 60 }, (_, i) => `filler line ${i + 1}`).join("\n");
    const backend = await personal({ "todo.md": `# Todo\n\n${filler}\n\n* [ ] Book dentist\n` });
    void backend;

    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.lines).toBeGreaterThan(60));
    const line = 64;
    expect(editorView().state.doc.lineAt(editorView().state.selection.main.head).number).toBe(line);
    await waitFor(() => expect(editorView().scrollDOM.scrollTop).toBeGreaterThan(0));
    const highlighted = () => Array.from(document.querySelectorAll(".cm-jump-line")).map((l) => l.textContent);
    await waitFor(() => expect(highlighted()).toEqual(["* [ ] Book dentist"]));
  });

  it("a Board read that answers late doesn't replace a newer one", async () => {
    const backend = await todoBoard();
    const before = backend.of("board").length;
    const releaseOld = backend.hold("board");
    await backend.outside({ "inbox/new.md": "---\nstatus: blocked\n---\n# New\n" });
    await waitFor(() => expect(backend.of("board").length).toBeGreaterThan(before));
    await new Promise((r) => setTimeout(r, 20));
    const asked = backend.of("board").length;
    const releaseNew = backend.hold("board");
    await userEvent.keyboard("v");
    await waitFor(() => expect(backend.of("board")).toHaveLength(asked + 1));

    releaseNew();
    await waitFor(() => expect(titles("To do")).toEqual(["Book dentist", "Ask Sam"]));
    releaseOld();
    await new Promise((r) => setTimeout(r, 50));

    expect(titles("To do")).toEqual(["Book dentist", "Ask Sam"]);
  });

  it("a in the Personal view adds a plain task to todo.md", async () => {
    const backend = await personal();

    await userEvent.keyboard("a");
    await userEvent.type(screen.getByRole("textbox", { name: "New todo" }), "Call the bank{Enter}");

    await waitFor(() => expect(titles("To do")).toContain("Call the bank"));
    expect(backend.of("add_todo").map((c) => c.args)).toEqual([{ space: "notes", title: "Call the bank" }]);
    expect(backend.pages["todo.md"]).toBe(`${TODOS}* [ ] Call the bank\n`);
    expect(selectedTitle()).toBe("Call the bank");
  });

  it("P makes a plan from the todo: an Inbox plan, the todo ticked with a link to it", async () => {
    const backend = await personal();

    await userEvent.keyboard("P");

    await waitFor(() => expect(titles("Done")).toContain("[[inbox/Book dentist]]"));
    expect(backend.of("make_plan").map((c) => c.args)).toEqual([{ space: "notes", id: "todo.md:3:* [ ] Book dentist" }]);
    expect(backend.pages["inbox/Book dentist.md"]).toContain("type: plan");
    const toast = screen.getByRole("status", { name: "Notice" });
    expect(toast).toHaveTextContent("Made the plan inbox/Book dentist.md");
    expect(within(toast).getByRole("button", { name: "Open plan" })).toBeInTheDocument();
  });

  it("G makes the todo's plan if it has none and copies /sw:grill with the plan's slate:// link, quoted; P and G are for todos only", async () => {
    const backend = await personal();

    await userEvent.keyboard("G");
    await waitFor(() => expect(backend.system.clipboard).toMatch(/^\/sw:grill "slate:\/\/notes\/page\/[0-9a-z]{8}"$/));
    expect(backend.of("make_plan")).toHaveLength(1);
    expect(backend.pages["inbox/Book dentist.md"]).toContain("type: plan");
    await waitFor(() => expect(titles("Done")).toContain("[[inbox/Book dentist]]"));
    // A todo already made into a plan links that plan.
    expect(selectedTitle()).toBe("[[inbox/Book dentist]]");
    backend.system.clipboard = "";
    await userEvent.keyboard("G");
    await waitFor(() => expect(backend.system.clipboard).toMatch(/^\/sw:grill "slate:\/\/notes\/page\/[0-9a-z]{8}"$/));
    expect(backend.of("make_plan")).toHaveLength(1);

    await userEvent.keyboard("v");
    // The new plan (a draft) is a Page card awaiting you.
    await waitFor(() => expect(titles("Awaiting you")).toContain("Book dentist"));
    await userEvent.keyboard("hhhhhhkk");
    expect(selectedTitle()).toBe("SPEC-001 — Board");
    await userEvent.keyboard("P");
    expect(await screen.findByRole("alert")).toHaveTextContent("Make plan and Grill with Claude work on todos");
    expect(backend.of("make_plan")).toHaveLength(1);
  });
});
