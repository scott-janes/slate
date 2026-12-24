// TODAY, the start screen: the ASCII header, Today (Awaiting you, In
// progress and Blocked across every Space, grouped by Space), recent
// Pages, todos and Harpoon as empty states naming their tickets, a
// single-key action per item, and live updates from any Space.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend, spaceInfo } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const notes = (): Record<string, string> => ({
  "plans/v1/plan.md": "# Plan\n\n* [ ] Review the spec [status: awaiting-you]\n* [ ] Build it [status: in-progress] [priority: 1]\n",
  "inbox/later.md": "* [ ] Renew the cert [status: blocked]\n* [x] Shipped [status: awaiting-you] [done: 2026-12-24]\n",
  "scratch.md": "# Scratch\n",
});

const work = { "todo.md": "* [ ] Answer Dana [status: awaiting-you] [priority: 2]\n" };

const appMode = () => screen.getByTestId("status-app-mode");

async function start() {
  const backend = fakeBackend(notes(), {
    mode: "today",
    spaces: [spaceInfo("notes", { default: true }), spaceInfo("work"), spaceInfo("gone", { exists: false })],
    spacePages: { work },
  });
  render(App);
  await screen.findByText("Review the spec");
  return backend;
}

/** The item showing `text`, and the key it has. */
function item(text: string) {
  const button = screen.getByText(text).closest("button")!;
  return { button, key: button.querySelector("kbd")!.textContent };
}

function editorView(): EditorView {
  return EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
}

describe("TODAY", () => {
  it("is the start screen: the slate header, then Today across every Space, grouped by Space", async () => {
    await start();

    expect(appMode()).toHaveTextContent("TODAY");
    expect(screen.getByRole("img", { name: "slate" })).toHaveTextContent("|___/_|");
    const today = screen.getByRole("region", { name: "Today" });
    const groups = within(today)
      .getAllByRole("region")
      .map((g) => g.getAttribute("aria-label"));
    expect(groups).toEqual(["notes", "work"]);

    const here = within(today).getByRole("region", { name: "notes" });
    expect(within(within(here).getByRole("list", { name: "Awaiting you" })).getByText("Review the spec")).toBeInTheDocument();
    expect(within(within(here).getByRole("list", { name: "In progress" })).getByText("Build it")).toBeInTheDocument();
    expect(within(within(here).getByRole("list", { name: "Blocked" })).getByText("Renew the cert")).toBeInTheDocument();
    expect(within(today).queryByText("Shipped")).toBeNull();
    const there = within(today).getByRole("region", { name: "work" });
    expect(within(there).getByText("Answer Dana")).toBeInTheDocument();
    expect(within(there).getByText("P2")).toHaveClass("chip-outlined");
  });

  it("names TICK-018 for today's todos and TICK-011 for Harpoon, and lists recent Pages", async () => {
    await start();

    expect(screen.getByRole("region", { name: "Todos" })).toHaveTextContent("TICK-018");
    expect(screen.getByRole("region", { name: "Harpoon" })).toHaveTextContent("TICK-011");
    const recent = within(screen.getByRole("region", { name: "Recent Pages" }))
      .getAllByRole("button")
      .map((b) => b.getAttribute("data-path"));
    expect(recent).toEqual(["scratch.md", "inbox/later.md", "plans/v1/plan.md"]);
  });

  it("gives every item its own key, in order", async () => {
    await start();

    expect(
      ["Review the spec", "Build it", "Renew the cert", "Answer Dana", "scratch.md"].map((t) => item(t).key),
    ).toEqual(["a", "s", "d", "f", "g"]);
  });

  it("an item's key opens its Card's Page at its line in WRITE; <C-o> comes back to TODAY", async () => {
    await start();

    await userEvent.keyboard(item("Build it").key!);

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe(notes()["plans/v1/plan.md"]));
    expect(editorView().state.doc.lineAt(editorView().state.selection.main.head).number).toBe(4);

    await userEvent.keyboard("{Control>}o{/Control}");
    expect(appMode()).toHaveTextContent("TODAY");
  });

  it("a Card in another Space brings that Space's window forward", async () => {
    const backend = await start();

    await userEvent.keyboard(item("Answer Dana").key!);

    await waitFor(() => expect(backend.of("open_space").map((c) => c.args)).toEqual([{ name: "work" }]));
    expect(appMode()).toHaveTextContent("TODAY");
    expect(screen.getByText(/Answer Dana is in work/)).toBeInTheDocument();
  });

  it("a recent Page's key opens it in WRITE", async () => {
    await start();

    await userEvent.keyboard(item("scratch.md").key!);

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(editorView().state.doc.toString()).toBe("# Scratch\n"));
  });

  it("j/k move through the items and <cr> opens the one under the cursor", async () => {
    await start();
    expect(item("Review the spec").button).toHaveAttribute("aria-current", "true");

    await userEvent.keyboard("jjk");
    expect(item("Build it").button).toHaveAttribute("aria-current", "true");
    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    expect(editorView().state.doc.lineAt(editorView().state.selection.main.head).number).toBe(4);
  });

  it("n makes a new Page and opens it", async () => {
    const backend = await start();

    await userEvent.keyboard("n");
    await userEvent.type(screen.getByRole("textbox", { name: "New Page" }), "inbox/idea{Enter}");

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    expect(backend.of("create_page").map((c) => c.args)).toEqual([{ space: "notes", path: "inbox/idea.md" }]);
  });

  it("updates live when any Space changes, this one or another", async () => {
    const backend = await start();

    await backend.outside({ "todo.md": "* [ ] Answer Dana [status: in-progress]\n* [ ] Book a room [status: blocked]\n" }, "work");
    const there = within(screen.getByRole("region", { name: "Today" })).getByRole("region", { name: "work" });
    await waitFor(() => expect(within(there).getByRole("list", { name: "Blocked" })).toHaveTextContent("Book a room"));
    expect(within(there).getByRole("list", { name: "In progress" })).toHaveTextContent("Answer Dana");

    await backend.outside({ "new.md": "* [ ] From Claude [status: awaiting-you]\n" });
    expect(await screen.findByText("From Claude")).toBeInTheDocument();
    await waitFor(() =>
      expect(within(screen.getByRole("region", { name: "Recent Pages" })).getAllByRole("button")[0]).toHaveAttribute(
        "data-path",
        "new.md",
      ),
    );
  });
});
