// The Telescope-style picker over each of its sources, with `invoke` faked.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { fakeBackend } from "../../test-fakes";
import { pickerHistory } from "./history";
import Picker from "./Picker.svelte";
import type { PickerSource } from "./source";
import { commandSource, pageSource, searchSource, templateSource } from "./sources";

vi.mock("mermaid", () => ({
  default: { initialize: () => {}, render: async () => ({ svg: '<svg data-testid="diagram"></svg>' }) },
}));

const PAGES = {
  "plans/2026-12-24-v1/plan.md": "---\nstate: active\n---\n# slate v1 plan\n",
  "Inbox/planning-notes.md": "# Notes\n",
  "todo.md": "# Todo\n",
};

beforeEach(() => pickerHistory.clear());

function pages(open = vi.fn(), openList = vi.fn()) {
  fakeBackend(PAGES);
  const source = pageSource({
    title: "Find Pages",
    pages: () => Object.keys(PAGES),
    read: (path) => api.readPage("notes", path),
    open,
    openList,
  });
  return { source, open, openList };
}

const marked = () =>
  within(screen.getByRole("listbox", { name: "Results" }))
    .getAllByRole("option")
    .filter((o) => o.dataset.marked === "true")
    .map((o) => o.querySelector("[data-testid=result-text]")?.textContent);

const results = () =>
  within(screen.getByRole("listbox", { name: "Results" }))
    .queryAllByRole("option")
    .map((o) => o.querySelector("[data-testid=result-text]")?.textContent);
const selected = () =>
  within(screen.getByRole("listbox", { name: "Results" }))
    .getAllByRole("option")
    .find((o) => o.getAttribute("aria-selected") === "true")
    ?.querySelector("[data-testid=result-text]")?.textContent;

describe("the picker over Pages (the quick switcher)", () => {
  it("lists every Page with the count, fuzzy-matches as you type and highlights the matched letters", async () => {
    const { source } = pages();
    render(Picker, { source, onclose: vi.fn() });

    const dialog = screen.getByRole("dialog", { name: "Find Pages" });
    await waitFor(() => expect(results()).toHaveLength(3));
    expect(within(dialog).getByLabelText("Matches")).toHaveTextContent("3 / 3");

    await userEvent.keyboard("plan");
    await waitFor(() => expect(results()).toEqual(["plans/2026-12-24-v1/plan.md", "Inbox/planning-notes.md"]));
    expect(within(dialog).getByLabelText("Matches")).toHaveTextContent("2 / 3");
    const first = within(dialog).getAllByRole("option")[0];
    expect([...first.querySelectorAll("mark")].map((m) => m.textContent)).toEqual(["plan"]);
  });

  it("previews the selected Page on the right, titled with its path", async () => {
    const { source } = pages();
    render(Picker, { source, onclose: vi.fn() });

    await userEvent.keyboard("v1");
    const preview = await screen.findByTestId("picker-preview");
    await waitFor(() => expect(preview.querySelector("h1")).toHaveTextContent("slate v1 plan"));
    expect(screen.getByRole("region", { name: "Preview of the selected result" })).toHaveTextContent(
      "plans/2026-12-24-v1/plan.md",
    );
  });

  it("<c-j>/<c-k> move, <cr> opens and closes, wrapping at the ends", async () => {
    const onclose = vi.fn();
    const { source, open } = pages();
    render(Picker, { source, onclose });
    await waitFor(() => expect(results()).toHaveLength(3));

    expect(selected()).toBe("plans/2026-12-24-v1/plan.md");
    await userEvent.keyboard("{Control>}j{/Control}");
    expect(selected()).toBe("Inbox/planning-notes.md");
    await userEvent.keyboard("{Control>}k{/Control}{Control>}k{/Control}");
    expect(selected()).toBe("todo.md");

    await userEvent.keyboard("{Enter}");
    expect(onclose).toHaveBeenCalled();
    expect(open).toHaveBeenCalledWith("todo.md", "open");
  });

  it("<c-v> and <c-x> open too, saying which split was asked for", async () => {
    const { source, open } = pages();
    render(Picker, { source, onclose: vi.fn() });
    await waitFor(() => expect(results()).toHaveLength(3));

    await userEvent.keyboard("{Control>}v{/Control}");
    await userEvent.keyboard("{Control>}x{/Control}");

    expect(open.mock.calls).toEqual([
      ["plans/2026-12-24-v1/plan.md", "vsplit"],
      ["plans/2026-12-24-v1/plan.md", "split"],
    ]);
    expect(screen.getByLabelText("Picker keys")).toHaveTextContent("<c-v>/<c-x> open (no splits yet)");
  });

  it("<tab> marks the selected result and moves down, <s-tab> marks and moves up; <c-q> opens the marked Pages as a list", async () => {
    const onclose = vi.fn();
    const { source, open, openList } = pages();
    render(Picker, { source, onclose });
    await waitFor(() => expect(results()).toHaveLength(3));

    await userEvent.keyboard("{Tab}");
    expect(selected()).toBe("Inbox/planning-notes.md");
    await userEvent.keyboard("{Tab}");
    expect(marked()).toEqual(["plans/2026-12-24-v1/plan.md", "Inbox/planning-notes.md"]);
    expect(selected()).toBe("todo.md");
    await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
    expect(marked()).toEqual(["plans/2026-12-24-v1/plan.md", "Inbox/planning-notes.md", "todo.md"]);
    expect(selected()).toBe("Inbox/planning-notes.md");
    // <tab> on a marked result unmarks it.
    await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
    expect(marked()).toEqual(["plans/2026-12-24-v1/plan.md", "todo.md"]);

    await userEvent.keyboard("{Control>}q{/Control}");

    expect(onclose).toHaveBeenCalled();
    expect(openList).toHaveBeenCalledWith(["plans/2026-12-24-v1/plan.md", "todo.md"]);
    expect(open).not.toHaveBeenCalled();
    expect(screen.getByLabelText("Picker keys")).toHaveTextContent("<c-q> open marked as Buffers");
  });

  it("<c-q> with nothing marked opens every result, as Telescope sends them all", async () => {
    const { source, openList } = pages();
    render(Picker, { source, onclose: vi.fn() });
    await userEvent.keyboard("plan");
    await waitFor(() => expect(results()).toHaveLength(2));

    await userEvent.keyboard("{Control>}q{/Control}");

    expect(openList).toHaveBeenCalledWith(["plans/2026-12-24-v1/plan.md", "Inbox/planning-notes.md"]);
  });

  it("<esc> goes to normal mode (j/k, gg/G move, i types again); <esc> there closes, as does <c-c>", async () => {
    const onclose = vi.fn();
    const { source } = pages();
    render(Picker, { source, onclose });
    await waitFor(() => expect(results()).toHaveLength(3));

    await userEvent.keyboard("{Escape}");
    expect(onclose).not.toHaveBeenCalled();
    expect(screen.getByLabelText("Picker mode")).toHaveTextContent("NORMAL");
    await userEvent.keyboard("j");
    expect(selected()).toBe("Inbox/planning-notes.md");
    await userEvent.keyboard("G");
    expect(selected()).toBe("todo.md");
    await userEvent.keyboard("gg");
    expect(selected()).toBe("plans/2026-12-24-v1/plan.md");
    await userEvent.keyboard("k");
    expect(selected()).toBe("todo.md");
    expect(screen.getByRole("textbox", { name: "Prompt" })).toHaveValue("");

    await userEvent.keyboard("i");
    expect(screen.getByLabelText("Picker mode")).toHaveTextContent("INSERT");
    await userEvent.keyboard("tod");
    expect(screen.getByRole("textbox", { name: "Prompt" })).toHaveValue("tod");

    await userEvent.keyboard("{Escape}{Escape}");
    expect(onclose).toHaveBeenCalledTimes(1);
  });

  it("<c-c> closes from the prompt", async () => {
    const onclose = vi.fn();
    const { source } = pages();
    render(Picker, { source, onclose });

    await userEvent.keyboard("{Control>}c{/Control}");

    expect(onclose).toHaveBeenCalled();
  });

  it("<c-d>/<c-u> scroll the preview, from the prompt and in normal mode", async () => {
    const { source } = pages();
    render(Picker, { source, onclose: vi.fn() });
    await screen.findByTestId("picker-preview");
    const pane = screen.getByTestId("picker-preview-scroll");

    await userEvent.keyboard("{Control>}d{/Control}");
    const down = pane.scrollTop;
    expect(down).toBeGreaterThan(0);
    await userEvent.keyboard("{Escape}{Control>}d{/Control}");
    expect(pane.scrollTop).toBeGreaterThan(down);
    await userEvent.keyboard("{Control>}u{/Control}{Control>}u{/Control}");
    expect(pane.scrollTop).toBe(0);
  });

  it("<c-p>/<c-n> cycle the prompts opened from before, back to what was typed", async () => {
    const { source } = pages();
    const first = render(Picker, { source, onclose: vi.fn() });
    await userEvent.keyboard("tod");
    await waitFor(() => expect(results()).toEqual(["todo.md"]));
    await userEvent.keyboard("{Enter}");
    first.unmount();
    const second = render(Picker, { source, onclose: vi.fn() });
    await userEvent.keyboard("v1{Enter}");
    second.unmount();

    render(Picker, { source, onclose: vi.fn() });
    const prompt = screen.getByRole("textbox", { name: "Prompt" });
    await userEvent.keyboard("pl");
    await userEvent.keyboard("{Control>}p{/Control}");
    expect(prompt).toHaveValue("v1");
    await userEvent.keyboard("{Control>}p{/Control}");
    expect(prompt).toHaveValue("tod");
    await userEvent.keyboard("{Control>}p{/Control}");
    expect(prompt).toHaveValue("tod");
    await userEvent.keyboard("{Control>}n{/Control}{Control>}n{/Control}");
    expect(prompt).toHaveValue("pl");
    // The selection still moves with <c-j>/<c-k> and the arrows.
    await waitFor(() => expect(results().length).toBeGreaterThan(1));
    await userEvent.keyboard("{ArrowDown}");
    expect(selected()).toBe(results()[1]);
  });

  it("says so when nothing matches", async () => {
    const { source } = pages();
    render(Picker, { source, onclose: vi.fn() });

    await userEvent.keyboard("zzz");

    await screen.findByText("No Pages match.");
    expect(screen.getByLabelText("Matches")).toHaveTextContent("0 / 3");
  });
});

describe("the picker over commands (the palette)", () => {
  it("lists the built commands with their keys (not those not built yet), with no preview, and runs one", async () => {
    const run = vi.fn();
    const later = vi.fn();
    const onclose = vi.fn();
    const source = commandSource(() => [
      { id: "zen", label: "Zen", keys: ["SPC z"], ready: true, run },
      { id: "search", label: "Search all Pages", keys: ["SPC f g"], ready: false, run: later },
    ]);
    render(Picker, { source, onclose });
    await waitFor(() => expect(results()).toEqual(["Zen"]));
    expect(screen.getAllByRole("option")[0]).toHaveTextContent("SPC z");
    expect(screen.queryByRole("region", { name: "Preview of the selected result" })).toBeNull();

    await userEvent.keyboard("zen{Enter}");
    expect(run).toHaveBeenCalled();
    expect(later).not.toHaveBeenCalled();
  });
});

describe("the picker over templates", () => {
  it("lists the built-ins then the Space's own, previews one and chooses it", async () => {
    fakeBackend({ "templates/Meeting.md": "---\ntype: template\n---\n# {{title}}\n" });
    const choose = vi.fn();
    render(Picker, { source: templateSource(() => api.templates("notes"), choose), onclose: vi.fn() });

    await waitFor(() => expect(results()).toHaveLength(9));
    expect(results().slice(0, 2)).toEqual(["Plan", "Grill round"]);
    expect(results().at(-1)).toBe("Meeting");

    await userEvent.keyboard("meet");
    await waitFor(() => expect(results()).toEqual(["Meeting"]));
    expect(await screen.findByRole("region", { name: "Preview of the selected result" })).toHaveTextContent(
      "templates/Meeting.md",
    );
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(choose).toHaveBeenCalledWith(expect.objectContaining({ name: "Meeting", source: "space" })));
  });
});

describe("a source that matches on its own (as full-text search will)", () => {
  it("shows its results as given, newest query only", async () => {
    const source: PickerSource = {
      title: "Search",
      noun: "lines",
      results: async (q) => ({
        results: q ? [{ item: { id: "a", text: `a.md: ${q} here` }, positions: [6] }] : [],
        total: 10,
      }),
      open: vi.fn(),
    };
    render(Picker, { source, onclose: vi.fn() });

    await userEvent.keyboard("cache");

    await waitFor(() => expect(results()).toEqual(["a.md: cache here"]));
    expect(screen.getByLabelText("Matches")).toHaveTextContent("1 / 10");
  });
});

describe("the picker over full-text search (SPC f g)", () => {
  const TEXTS = {
    "plans/v1/plan.md": "---\ntype: plan\n---\n# Search plan\n\nUse tantivy for full-text search.\n\nThe cat naps.\n",
    "Inbox/pets.md": "# Pets\n\nA garden for the cat.\n",
    "todo.md": "# Todo\n",
    "notes/flow.md": "# Login flow\n\nThe egret path:\n\n```mermaid\ngraph TD; A-->B\n```\n",
    "notes/code.md": "# Code\n\nSee below:\n\n```js\nconst kestrel = 1;\n```\n",
  };

  function search(open = vi.fn(), openList = vi.fn()) {
    const backend = fakeBackend(TEXTS);
    const source = searchSource({
      search: (q) => api.search("notes", q),
      read: (path) => api.readPage("notes", path),
      open,
      openList,
    });
    return { source, open, openList, backend };
  }

  const snippets = () =>
    within(screen.getByRole("listbox", { name: "Results" }))
      .queryAllByRole("option")
      .map((o) => o.querySelector("[data-testid=result-snippet]")?.textContent);

  it("asks the core as you type and lists each Page with its line, the words marked", async () => {
    const { source, backend } = search();
    render(Picker, { source, onclose: vi.fn() });
    const dialog = screen.getByRole("dialog", { name: "Search all Pages" });
    expect(within(dialog).getByRole("listbox", { name: "Results" })).toHaveTextContent("Type to search");
    expect(backend.of("search")).toEqual([]);

    await userEvent.keyboard("cat");

    await waitFor(() => expect(results()).toEqual(["Inbox/pets.md", "plans/v1/plan.md"]));
    expect(snippets()).toEqual(["A garden for the cat.", "The cat naps."]);
    expect(within(dialog).getByLabelText("Matches")).toHaveTextContent("2 / 2");
    const first = within(dialog).getAllByRole("option")[0];
    expect(first).toHaveTextContent("line 3");
    const snippet = first.querySelector("[data-testid=result-snippet]")!;
    expect([...snippet.querySelectorAll("mark")].map((m) => m.textContent)).toEqual(["cat"]);
    expect(backend.of("search").at(-1)?.args).toEqual({ space: "notes", query: "cat", limit: undefined });
  });

  it("each hit shows the Page's title, then its path, then its line", async () => {
    const { source } = search();
    render(Picker, { source, onclose: vi.fn() });

    await userEvent.keyboard("garden");

    const option = await waitFor(() => within(screen.getByRole("listbox", { name: "Results" })).getByRole("option"));
    const title = option.querySelector("[data-testid=result-title]")!;
    const path = option.querySelector("[data-testid=result-text]")!;
    const line = option.querySelector("[data-testid=result-snippet]")!;
    expect([title?.textContent, path.textContent, line.textContent]).toEqual(["Pets", "Inbox/pets.md", "A garden for the cat."]);
    expect(title.compareDocumentPosition(path) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(path.compareDocumentPosition(line) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("the preview renders as WRITE's does: a mermaid block is drawn", async () => {
    const { source } = search();
    render(Picker, { source, onclose: vi.fn() });

    await userEvent.keyboard("egret");

    const preview = await screen.findByTestId("picker-preview");
    expect(await within(preview).findByTestId("diagram")).toBeInTheDocument();
  });

  it("a matched word in a code block stays marked once the code is highlighted", async () => {
    const { source } = search();
    render(Picker, { source, onclose: vi.fn() });

    await userEvent.keyboard("kestrel");

    const preview = await screen.findByTestId("picker-preview");
    // Highlighting redraws the block; the marks come back over it.
    await waitFor(() => expect(preview.querySelector("pre.code-block code span")).not.toBeNull(), { timeout: 5000 });
    await waitFor(() => expect([...preview.querySelectorAll("mark.match")].map((m) => m.textContent)).toEqual(["kestrel"]));
  });

  it("says when nothing matches", async () => {
    const { source } = search();
    render(Picker, { source, onclose: vi.fn() });

    await userEvent.keyboard("heron");

    await waitFor(() => expect(screen.getByRole("listbox", { name: "Results" })).toHaveTextContent("No Pages match."));
  });

  it("previews the Page at the hit's line with the words marked", async () => {
    const { source } = search();
    render(Picker, { source, onclose: vi.fn() });

    await userEvent.keyboard("naps");

    const preview = await screen.findByTestId("picker-preview");
    await waitFor(() => expect(preview.querySelector(".picker-preview-line")).toHaveTextContent("The cat naps."));
    expect([...preview.querySelectorAll("mark.match")].map((m) => m.textContent)).toEqual(["naps"]);
    expect(screen.getByRole("region", { name: "Preview of the selected result" })).toHaveTextContent("plans/v1/plan.md:8");
  });

  it("<cr> opens the Page at the hit's line; <c-q> opens the hits as Buffers", async () => {
    const { source, open, openList } = search();
    const onclose = vi.fn();
    const { unmount } = render(Picker, { source, onclose });
    await userEvent.keyboard("cat");
    await waitFor(() => expect(results()).toHaveLength(2));

    await userEvent.keyboard("{Control>}j{/Control}{Enter}");
    expect(open).toHaveBeenCalledWith("plans/v1/plan.md", 8, "open");
    unmount();

    render(Picker, { source, onclose });
    await waitFor(() => expect(results()).toHaveLength(2));
    await userEvent.keyboard("{Control>}q{/Control}");
    expect(openList).toHaveBeenCalledWith(["Inbox/pets.md", "plans/v1/plan.md"]);
  });

  it("opened again it resumes with the last query and selection (SPC f r)", async () => {
    const { source } = search();
    const { unmount } = render(Picker, { source, onclose: vi.fn() });
    await userEvent.keyboard("cat");
    await waitFor(() => expect(results()).toHaveLength(2));
    await userEvent.keyboard("{Control>}j{/Control}");
    unmount();

    render(Picker, { source, onclose: vi.fn() });

    expect(screen.getByRole("textbox", { name: "Prompt" })).toHaveValue("cat");
    await waitFor(() => expect(selected()).toBe("plans/v1/plan.md"));
    await userEvent.keyboard(" garden");
    await waitFor(() => expect(results()).toEqual(["Inbox/pets.md"]));
    expect(selected()).toBe("Inbox/pets.md");
  });
});

describe("the search picker's semantic mode (<c-s> or the Text / Semantic toggle)", () => {
  const TEXTS = {
    "plans/v1/plan.md": "# Search plan\n\nUse tantivy for full-text search.\n\nThe heron fishes by the pond.\n",
    "Inbox/pets.md": "# Pets\n\nA garden for the cat.\n",
  };

  function search(semantic: boolean, open = vi.fn()) {
    const backend = fakeBackend(TEXTS, { semantic });
    const source = searchSource({
      search: (q) => api.search("notes", q),
      semantic: (q) => api.semanticSearch("notes", q),
      read: (path) => api.readPage("notes", path),
      open,
    });
    return { source, open, backend };
  }

  const mode = (name: string) => within(screen.getByRole("group", { name: "Search mode" })).getByRole("button", { name });

  it("<c-s> switches to semantic search: the same words, found by meaning, opened at the closest paragraph", async () => {
    const { source, open, backend } = search(true);
    render(Picker, { source, onclose: vi.fn() });
    expect(mode("Text")).toHaveAttribute("aria-pressed", "true");
    await userEvent.keyboard("a heron at the pond");
    await waitFor(() => expect(screen.getByRole("listbox", { name: "Results" })).toHaveTextContent("No Pages match."));

    await userEvent.keyboard("{Control>}s{/Control}");

    expect(mode("Semantic")).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => expect(results()).toEqual(["plans/v1/plan.md"]));
    expect(backend.of("semantic_search").at(-1)?.args).toEqual({ space: "notes", query: "a heron at the pond", limit: undefined });
    expect(screen.getByRole("textbox", { name: "Prompt" })).toHaveAttribute("placeholder", "Describe what you're looking for…");
    expect(screen.getByLabelText("Picker keys")).toHaveTextContent("<c-s> text search");
    await userEvent.keyboard("{Enter}");
    expect(open).toHaveBeenCalledWith("plans/v1/plan.md", 5, "open");
  });

  it("clicking the toggle does what <c-s> does, and back", async () => {
    const { source, backend } = search(true);
    render(Picker, { source, onclose: vi.fn() });
    await userEvent.keyboard("garden cat");

    await userEvent.click(mode("Semantic"));
    await waitFor(() => expect(backend.of("semantic_search")).toHaveLength(1));
    expect(mode("Semantic")).toHaveAttribute("aria-pressed", "true");

    await userEvent.click(mode("Text"));
    expect(mode("Text")).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => expect(results()).toEqual(["Inbox/pets.md"]));
    expect(backend.of("semantic_search")).toHaveLength(1);
  });

  it("while semantic search is off it says how to turn it on", async () => {
    const { source } = search(false);
    render(Picker, { source, onclose: vi.fn() });
    await userEvent.keyboard("{Control>}s{/Control}heron");

    await waitFor(() => expect(screen.getByRole("listbox", { name: "Results" })).toHaveTextContent("Semantic search is off: turn it on in Settings → Search"));
  });

  it("resumed (SPC f r), it is still in the mode it was left in", async () => {
    const { source } = search(true);
    const { unmount } = render(Picker, { source, onclose: vi.fn() });
    await userEvent.keyboard("{Control>}s{/Control}heron");
    await waitFor(() => expect(results()).toEqual(["plans/v1/plan.md"]));
    unmount();

    render(Picker, { source, onclose: vi.fn() });

    expect(mode("Semantic")).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => expect(results()).toEqual(["plans/v1/plan.md"]));
  });
});
