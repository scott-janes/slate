// The editor as the user's Neovim setup has it: centred scrolling, smartcase
// search, <Esc> clearing the highlight, visual line moves, the system
// clipboard as the unnamed register, markdown pairs and surround. Driven by
// the keyboard as a user would; `invoke` faked for the clipboard.
import { EditorView } from "@codemirror/view";
import { fireEvent, render, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { defaultSettings, fakeBackend } from "../test-fakes";
import Editor from "./Editor.svelte";
import type { EditorStatus } from "./editor";
import { resetClipboard } from "./vimrc";

afterEach(() => {
  vi.restoreAllMocks();
  resetClipboard();
});

function setup(text: string, options: { vim?: boolean; clipboard?: string } = {}) {
  const backend = fakeBackend({}, { clipboard: options.clipboard });
  const onstatus = vi.fn<(s: EditorStatus) => void>();
  const editor = { ...defaultSettings().editor, vim: options.vim ?? true };
  render(Editor, {
    props: { page: { path: "a.md", text }, editor, showFrontmatter: true, onchange: () => {}, onstatus },
  });
  const content = document.querySelector(".cm-content") as HTMLElement;
  content.focus();
  return { backend, onstatus, content };
}

function view(): EditorView {
  return EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
}

const doc = () => view().state.doc.toString();

function cursor(): { line: number; column: number } {
  const head = view().state.selection.main.head;
  const line = view().state.doc.lineAt(head);
  return { line: line.number, column: head - line.from };
}

function cursorTo(line: number, column: number) {
  view().dispatch({ selection: { anchor: view().state.doc.line(line).from + column } });
}

/** Types one character at the cursor, as the browser's input would. */
function typeChar(ch: string) {
  const head = view().state.selection.main.head;
  view().dispatch({ changes: { from: head, insert: ch }, selection: { anchor: head + 1 }, userEvent: "input.type" });
}

/** Searches with Vim's `/`. (The prompt reads Enter by keyCode, which user-event leaves out.) */
async function search(query: string) {
  await userEvent.keyboard(`/${query}`);
  const input = document.querySelector(".cm-vim-panel input") as HTMLInputElement;
  fireEvent.keyDown(input, { key: "Enter", code: "Enter", keyCode: 13 });
}

function typeText(text: string) {
  for (const ch of text) typeChar(ch);
}

describe("Vim conveniences", () => {
  it("dims <!-- claude: --> instructions, over several lines too, but not other comments or code", () => {
    setup("# T\n\n<!-- claude: list the options;\ndon't pick one -->\nText <!-- claude: short --> here\n<!-- note -->\n```\n<!-- claude: code -->\n```\n");

    const dimmed = Array.from(document.querySelectorAll(".cm-claude-comment")).map((e) => e.textContent);
    expect(dimmed).toEqual(["<!-- claude: list the options;", "don't pick one -->", "<!-- claude: short -->"]);
  });

  it("search ignores case unless the query has a capital (smartcase)", async () => {
    setup("start\nFOO\nfoo\nFoo\n");

    await search("foo");
    await waitFor(() => expect(cursor().line).toBe(2));

    await userEvent.keyboard("gg");
    await search("Foo");
    await waitFor(() => expect(cursor().line).toBe(4));
  });

  // n, N, <C-d> and <C-u> also centre the cursor's line (`vimrc.ts`), but
  // jsdom has no layout: nothing scrolls, and <C-d>/<C-u> move by a page
  // height of 0, so neither the centring nor them can be seen here. Only
  // where n and N put the cursor is checked.
  it("n and N go to the next and previous match", async () => {
    setup(Array.from({ length: 60 }, (_, i) => (i % 10 === 0 ? `match ${i}` : `line ${i}`)).join("\n"));
    await search("match");
    await waitFor(() => expect(cursor().line).toBe(11));

    await userEvent.keyboard("n");
    expect(cursor().line).toBe(21);
    await userEvent.keyboard("N");
    expect(cursor().line).toBe(11);
  });

  it("<Esc> in normal mode clears the search highlight", async () => {
    setup("foo bar foo\n");

    await search("foo");
    await waitFor(() => expect(document.querySelectorAll(".cm-searchMatch").length).toBeGreaterThan(0));

    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(document.querySelectorAll(".cm-searchMatch")).toHaveLength(0));
  });

  // (Lines are selected with `ip`: jsdom has no layout, and visual j needs it.)
  it("visual J and K move the selected lines and keep them selected", async () => {
    setup("a\nb\n\nc");

    await userEvent.keyboard("VipJ");
    expect(doc()).toBe("\na\nb\nc");
    await userEvent.keyboard("J");
    expect(doc()).toBe("\nc\na\nb");
    await userEvent.keyboard("KK");
    expect(doc()).toBe("a\nb\n\nc");
  });

  it("visual > and < keep the selection", async () => {
    setup("a\nb\n\nc");

    await userEvent.keyboard("Vip>>");
    expect(doc()).toBe("    a\n    b\n\nc");
    await userEvent.keyboard("<");
    expect(doc()).toBe("  a\n  b\n\nc");
  });

  it("the status reports the Vim mode and the cursor's line:col", async () => {
    const { onstatus } = setup("hello\nworld");

    await waitFor(() => expect(onstatus).toHaveBeenLastCalledWith({ mode: "NORMAL", line: 1, column: 1 }));
    await userEvent.keyboard("jll");
    expect(onstatus).toHaveBeenLastCalledWith({ mode: "NORMAL", line: 2, column: 3 });
    await userEvent.keyboard("V");
    expect(onstatus).toHaveBeenLastCalledWith({ mode: "V-LINE", line: 2, column: 3 });
    await userEvent.keyboard("{Escape}i");
    expect(onstatus).toHaveBeenLastCalledWith({ mode: "INSERT", line: 2, column: 3 });
  });
});

describe("the system clipboard is the unnamed register", () => {
  it("yanking puts the text on the system clipboard", async () => {
    const { backend } = setup("first line\nsecond\n");

    await userEvent.keyboard("yy");

    await waitFor(() => expect(backend.system.clipboard).toBe("first line\n"));
  });

  it("put takes what was copied outside slate once the window is focused", async () => {
    const { backend } = setup("one\n", { clipboard: "" });
    await waitFor(() => expect(backend.of("clipboard_text")).toHaveLength(1));

    backend.system.clipboard = "from outside\n";
    window.dispatchEvent(new Event("focus"));
    await waitFor(() => expect(backend.of("clipboard_text")).toHaveLength(2));
    await userEvent.keyboard("p");

    await waitFor(() => expect(doc()).toBe("one\nfrom outside\n"));
  });

  it("visual p replaces the selection without overwriting the register", async () => {
    const { backend } = setup("one two\n");

    await userEvent.keyboard("yiwwviwp");
    expect(doc()).toBe("one one\n");
    await waitFor(() => expect(backend.system.clipboard).toBe("one"));

    await userEvent.keyboard("p");
    expect(doc()).toBe("one oneone\n");
  });
});

describe("markdown pairs", () => {
  it("brackets, backticks and _ close themselves, and a typed closer steps over", () => {
    setup("", { vim: false });

    typeChar("(");
    expect(doc()).toBe("()");
    expect(cursor().column).toBe(1);
    typeText("x)");
    expect(doc()).toBe("(x)");
    expect(cursor().column).toBe(3);

    typeText(" `");
    expect(doc()).toBe("(x) ``");
    typeText("c`");
    expect(doc()).toBe("(x) `c`");

    typeText(" _");
    expect(doc()).toBe("(x) `c` __");
  });

  it("** gives a closing ** but a single * (a list item) stays single", () => {
    setup("", { vim: false });

    typeChar("*");
    expect(doc()).toBe("*");
    typeChar("*");
    expect(doc()).toBe("****");
    typeText("bold**");
    expect(doc()).toBe("**bold**");
    expect(cursor().column).toBe(8);
  });

  it("_ and backticks after a word character stay single (snake_case, code fences)", () => {
    setup("", { vim: false });

    typeText("snake_case");
    expect(doc()).toBe("snake_case");
  });

  it("Backspace between an empty pair deletes both", async () => {
    setup("", { vim: false });
    typeChar("[");

    await userEvent.keyboard("{Backspace}");

    expect(doc()).toBe("");
  });
});

describe("surround", () => {
  it("sa then b, i, c or l surrounds the word under the cursor in Vim", async () => {
    setup("hello world\n");
    cursorTo(1, 7);

    await userEvent.keyboard("sab");
    expect(doc()).toBe("hello **world**\n");

    await userEvent.keyboard("0sai");
    expect(doc()).toBe("_hello_ **world**\n");

    await userEvent.keyboard("sai");
    expect(doc()).toBe("hello **world**\n");
  });

  it("sa in visual mode surrounds the selection", async () => {
    setup("run make check now\n");
    cursorTo(1, 4);

    await userEvent.keyboard("vesac");

    expect(doc()).toBe("run `make` check now\n");
  });

  it("a link puts the cursor between the parentheses in insert mode", async () => {
    const { onstatus } = setup("see docs\n");
    cursorTo(1, 5);

    await userEvent.keyboard("sal");

    expect(doc()).toBe("see [docs]()\n");
    expect(cursor().column).toBe(11);
    expect(onstatus).toHaveBeenLastCalledWith(expect.objectContaining({ mode: "INSERT" }));
  });

  it("without Vim, ⌘B, ⌘I, ⌘E and ⌘K surround the word or selection", async () => {
    setup("hello world", { vim: false });
    cursorTo(1, 1);

    await userEvent.keyboard("{Meta>}b{/Meta}");
    expect(doc()).toBe("**hello** world");

    await userEvent.keyboard("{Meta>}b{/Meta}");
    expect(doc()).toBe("hello world");

    view().dispatch({ selection: { anchor: 6, head: 11 } });
    await userEvent.keyboard("{Meta>}e{/Meta}");
    expect(doc()).toBe("hello `world`");
  });
});

describe("links", () => {
  function linked(text: string) {
    fakeBackend({});
    const onopenlink = vi.fn();
    render(Editor, {
      props: {
        page: { path: "plans/v1/x.md", text },
        editor: defaultSettings().editor,
        showFrontmatter: true,
        onchange: () => {},
        pages: ["plans/v1/plan.md", "Inbox/ideas.md", "todo.md"],
        onopenlink,
      },
    });
    (document.querySelector(".cm-content") as HTMLElement).focus();
    return onopenlink;
  }

  it("gd on a wiki link or a relative .md link opens that Page, as in Neovim", async () => {
    const onopenlink = linked("See [[Inbox/ideas|ideas]] and [the plan](plan.md).\n");

    cursorTo(1, 8);
    await userEvent.keyboard("gd");
    cursorTo(1, 33);
    await userEvent.keyboard("gd");
    cursorTo(1, 0);
    await userEvent.keyboard("gd");

    expect(onopenlink.mock.calls).toEqual([["Inbox/ideas.md"], ["plans/v1/plan.md"]]);
  });

  it("[[ offers the Space's Pages and taking one writes the link, closed", async () => {
    const { startCompletion, currentCompletions, acceptCompletion } = await import("@codemirror/autocomplete");
    linked("");
    await userEvent.keyboard("i");
    for (const ch of "[[ide") typeChar(ch);

    startCompletion(view());
    await waitFor(() => expect(currentCompletions(view().state).map((c) => c.label)).toContain("Inbox/ideas"));
    expect(currentCompletions(view().state)[0].label).toBe("Inbox/ideas");
    // CodeMirror ignores an accept within its interaction delay (75ms) of opening.
    await new Promise((r) => setTimeout(r, 100));
    expect(acceptCompletion(view())).toBe(true);

    expect(doc()).toBe("[[Inbox/ideas]]");
    expect(cursor()).toEqual({ line: 1, column: 15 });
  });
});

describe("gitsigns", () => {
  const BASE = "# Plan\none\ntwo\nthree\n";
  const NOW = 1_800_000_000;

  function withGit(text: string, blame: import("./api").LineBlame[] = []) {
    fakeBackend({});
    const editor = { ...defaultSettings().editor, vim: true };
    render(Editor, {
      props: {
        page: { path: "a.md", text },
        editor,
        showFrontmatter: true,
        onchange: () => {},
        git: { base: BASE, blame, now: NOW },
      },
    });
  }

  const marks = () =>
    Array.from(document.querySelectorAll<HTMLElement>(".cm-gitsigns [data-sign]")).map((m) => m.dataset.sign);

  it("bar the lines added or changed since the last commit and mark removed ones, as you type", async () => {
    withGit("# Plan\nONE\ntwo\nnew\nthree\n");
    await waitFor(() => expect(marks()).toEqual(["changed", "added"]));

    view().dispatch({ changes: { from: 0, to: view().state.doc.length, insert: "# Plan\none\nthree\n" } });
    await waitFor(() => expect(marks()).toEqual(["removed"]));
  });

  it("show nothing for a Page with no commit", async () => {
    fakeBackend({});
    render(Editor, {
      props: { page: { path: "a.md", text: "new\n" }, editor: defaultSettings().editor, showFrontmatter: true, onchange: () => {}, git: { base: null, blame: [] } },
    });
    await waitFor(() => expect(view()).toBeTruthy());
    expect(marks()).toEqual([]);
  });

  it("name who last changed the cursor line outside slate, dimly: Claude, 14m ago", async () => {
    withGit(BASE, [{ line: 3, by: "claude", who: "Claude", time: NOW - 14 * 60, short: "a5bed79" }]);
    await waitFor(() => expect(view()).toBeTruthy());
    expect(document.querySelector("[data-testid=blame]")).toBeNull();

    cursorTo(3, 0);
    await waitFor(() => expect(document.querySelector("[data-testid=blame]")).toHaveTextContent("Claude, 14m ago"));
    cursorTo(2, 0);
    await waitFor(() => expect(document.querySelector("[data-testid=blame]")).toBeNull());
  });
});
