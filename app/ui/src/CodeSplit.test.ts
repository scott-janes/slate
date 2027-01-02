// How a code review's diffs are drawn: inline or side by side (`SPC g d`),
// with the same comments, gaps and line in hand, and the code's colours,
// which come later and change nothing else. Shiki runs for real.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { type FakeCodeFile, type FakeComment, type FakeOptions, diffSettings, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));
const shiki = vi.hoisted(() => ({ loaded: false }));
vi.mock("shiki/core", async (original) => {
  shiki.loaded = true;
  return await original();
});

const PLAN = "projects/app/plans/2026-12-24-auth/plan.md";
const TICKET = "projects/app/plans/2026-12-24-auth/tickets/TICK-001-login.md";
const BASE = "3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c";
const HEAD = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";

const LOGIN = Array.from({ length: 40 }, (_, i) => `line ${i + 1}\n`);
const FILES: FakeCodeFile[] = [
  // Line 2 became two lines, line 30 is gone.
  { path: "src/login.txt", base: LOGIN.join(""), head: [LOGIN[0], "line two\n", "and a half\n", ...LOGIN.slice(2, 29), ...LOGIN.slice(30)].join("") },
  {
    path: "src/session.ts",
    base: 'const name = "cookie jar"; // the old one\nconst text = `one\nconst two`;\n',
    head: 'const name = "session jar"; // the old one\nconst text = `one\nconst two`;\n',
  },
  { path: "src/notes.unknown", base: 'const a = "b";\n', head: 'const a = "c";\n' },
];
const on = (path: string, line: number | null = null, old = false) => ({ path, line, old });

const codeRow = () => screen.getByRole("complementary", { name: "Sidebar" }).querySelector<HTMLElement>("[data-kind=code]");

async function opened(comments: FakeComment[] = [], options: FakeOptions = {}) {
  const backend = fakeBackend(
    {
      "_config.md": "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app | app | on |\n",
      [PLAN]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Auth\n",
      [TICKET]: `---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\nreview_base: ${BASE}\nreview_head: ${HEAD}\n---\n# TICK-001: Login\n`,
    },
    { mode: "review", settings: diffSettings(), git: { branch: "main", uncommitted: 0, pages: [] }, codeReviews: { [TICKET]: FILES }, codeComments: { [TICKET]: { comments } }, ...options },
  );
  render(App);
  await waitFor(() => expect(codeRow()).not.toBeNull());
  return backend;
}
async function split(comments: FakeComment[] = []) {
  const backend = await opened(comments);
  await show();
  await userEvent.keyboard(" gd");
  await waitFor(() => expect(pairs("src/login.txt")).not.toEqual([]));
  return backend;
}
async function show() {
  await userEvent.click(codeRow()!);
  await screen.findByRole("region", { name: "src/login.txt" });
}

const section = (path: string) => screen.getByRole("region", { name: path });
const cells = (row: Element) => [...row.querySelectorAll(".code-n, .code-mark, .code-text")].map((c) => c.textContent?.trim()).join("|");
const pairs = (path: string) => [...section(path).querySelectorAll(".code-pair")].map((p) => [...p.children].map(cells));
const half = (path: string, text: string, side: "old" | "now") =>
  [...section(path).querySelectorAll<HTMLElement>(`.code-row.${side}`)].find((r) => r.querySelector(".code-text")?.textContent === text)!;
/** The halves (or the row) in hand, as they read. */
const inHand = () => [...document.querySelectorAll("[data-in-hand]")].map(cells);
const toggle = () => screen.getByRole("button", { name: "Side by side" });
const thread = (text: string) => screen.findByRole("article", { name: `Comment: ${text}` });
/** The row a thread or box is under. */
const above = (el: HTMLElement) => [...el.closest(".code-said")!.previousElementSibling!.children].map(cells);
const colourOf = (row: Element, text: string) =>
  [...row.querySelectorAll<HTMLElement>(".code-text span[style]")].find((s) => s.textContent === text)?.style.color;

afterEach(() => vi.restoreAllMocks());

// First: what is loaded stays loaded.
describe("Shiki", () => {
  it("loads only once a code review opens", async () => {
    await opened();
    await screen.findAllByText("Nothing changed outside slate this week.");
    expect(shiki.loaded).toBe(false);

    await show();
    await waitFor(() => expect(shiki.loaded).toBe(true));
  });
});

describe("side by side", () => {
  it("SPC g d and the button go from inline to side by side and back", async () => {
    await opened();
    await show();
    expect(pairs("src/login.txt")).toEqual([]);
    expect(toggle()).toHaveAttribute("aria-pressed", "false");

    await userEvent.keyboard(" gd");
    expect(toggle()).toHaveAttribute("aria-pressed", "true");
    expect(pairs("src/login.txt")).toEqual([
      ["1||line 1", "1||line 1"],
      ["2|-|line 2", "2|+|line two"],
      ["", "3|+|and a half"],
      ["3||line 3", "4||line 3"],
      ["4||line 4", "5||line 4"],
      ["5||line 5", "6||line 5"],
      ["27||line 27", "28||line 27"],
      ["28||line 28", "29||line 28"],
      ["29||line 29", "30||line 29"],
      ["30|-|line 30", ""],
      ["31||line 31", "31||line 31"],
      ["32||line 32", "32||line 32"],
      ["33||line 33", "33||line 33"],
    ]);
    expect([...section("src/login.txt").querySelectorAll(".word")].map((w) => w.textContent)).toEqual(["2", "two"]);

    await userEvent.click(toggle());
    expect(pairs("src/login.txt")).toEqual([]);
    expect(section("src/login.txt").querySelectorAll(".code-row")).toHaveLength(14);
  });

  it("REVIEW's Pages keep their own layout", async () => {
    await split();
    await userEvent.keyboard("{Escape}");
    expect(await screen.findByTestId("diff")).toHaveAttribute("data-layout", "side-by-side");
    await userEvent.keyboard(" gd");
    expect(screen.getByTestId("diff")).toHaveAttribute("data-layout", "inline");

    await show();
    expect(toggle()).toHaveAttribute("aria-pressed", "true");
  });

  it("the gaps open in both, and what is open stays open", async () => {
    await split();
    await userEvent.click(within(section("src/login.txt")).getByRole("button", { name: "Show 21 unchanged lines" }));
    expect(pairs("src/login.txt")).toHaveLength(34);

    await userEvent.keyboard(" gd");
    expect(section("src/login.txt").querySelectorAll(".code-row")).toHaveLength(35);
  });

  it("j k take a change's removed lines, then its added ones; ]c the next change", async () => {
    await split();
    expect(inHand()).toEqual(["2|-|line 2"]);
    await userEvent.keyboard("j");
    expect(inHand()).toEqual(["2|+|line two"]);
    await userEvent.keyboard("jj");
    expect(inHand()).toEqual(["3||line 3", "4||line 3"]);
    await userEvent.keyboard("]c");
    expect(inHand()).toEqual(["30|-|line 30"]);

    await userEvent.click(half("src/login.txt", "line two", "now"));
    expect(inHand()).toEqual(["2|+|line two"]);
    // The same line, inline.
    await userEvent.keyboard(" gd");
    expect(inHand()).toEqual(["|2|+|line two"]);
  });

  it("each half has its + : the left one is the removed line, or the unchanged line as it is now", async () => {
    const backend = await split();
    const comment = async (row: HTMLElement, label: string, text: string) => {
      await userEvent.hover(row);
      await userEvent.click(within(row).getByRole("button", { name: "Comment on this line" }));
      await userEvent.type(await screen.findByRole("textbox", { name: label }), text);
      await userEvent.click(screen.getByRole("button", { name: /^Comment ⌘/ }));
      return above(await thread(text));
    };
    const pair = ["2|-|line 2", "2|+|line two"];
    expect(await comment(half("src/login.txt", "line 2", "old"), "Comment on removed line 2 of src/login.txt", "Why not?")).toEqual(pair);
    expect(await comment(half("src/login.txt", "line two", "now"), "Comment on line 2 of src/login.txt", "Words?")).toEqual(pair);
    expect(await comment(half("src/login.txt", "line 3", "old"), "Comment on line 4 of src/login.txt", "Fine")).toEqual(["3||line 3", "4||line 3"]);
    expect(backend.of("edit_code_review").map((c) => (c.args.edit as { location: unknown }).location)).toEqual([
      on("src/login.txt", 2, true),
      on("src/login.txt", 2),
      on("src/login.txt", 4),
    ]);
  });

  it("what is said on either line of a row is under it, the removed one's saying so", async () => {
    await split([
      { text: "Spell it out?", location: on("src/login.txt", 2), at: HEAD },
      { text: "This was fine", location: on("src/login.txt", 2, true), at: BASE, quote: "line 2" },
    ]);
    const was = await thread("This was fine");
    const now = await thread("Spell it out?");
    expect(above(was)).toEqual(["2|-|line 2", "2|+|line two"]);
    expect(was.closest(".code-said")).toBe(now.closest(".code-said"));
    expect(was).toHaveTextContent("removed line 2");
    expect(now).not.toHaveTextContent("line 2");

    await userEvent.keyboard(" gd");
    expect((await thread("This was fine")).closest(".code-said")).not.toBe((await thread("Spell it out?")).closest(".code-said"));
    expect(await thread("This was fine")).not.toHaveTextContent("removed line 2");
  });

  it("the line in hand stays where it was on screen, or the first one there", async () => {
    await opened();
    await show();
    const files = screen.getByTestId("code-files");
    // jsdom has no layout: every row 20px, one under the other; a screen of 400px.
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      if (this === files) return new DOMRect(0, 0, 800, 400);
      const rows = [...files.querySelectorAll(".code-pair, .code-row:not(.code-pair *)")];
      const at = rows.findIndex((r) => r.contains(this));
      return new DOMRect(0, at * 20 - files.scrollTop, 800, 20);
    });
    const top = () => document.querySelector("[data-in-hand]")!.getBoundingClientRect().top;
    await userEvent.keyboard("]c");
    files.scrollTop = 60;
    expect(top()).toBe(140);
    await userEvent.keyboard(" gd");
    // One row fewer above it side by side.
    expect([top(), files.scrollTop]).toEqual([140, 40]);

    // Scrolled past it: the first line clear of the file's header.
    files.scrollTop = 200;
    const first = half("src/login.txt", "line 33", "now");
    expect(first.getBoundingClientRect().top).toBe(40);
    await userEvent.keyboard(" gd");
    const same = [...section("src/login.txt").querySelectorAll(".code-row")].find((r) => r.textContent?.includes("line 33"))!;
    expect(same.getBoundingClientRect().top).toBe(40);
  });

  it("a long line scrolls sideways in both halves at once", async () => {
    await split();
    const box = screen.getByRole("group", { name: "Changes in src/session.ts" });
    expect(box.style.getPropertyValue("--code-widest")).toBe("42ch");
    box.scrollLeft = 120;
    await fireEvent.scroll(box);
    expect(box.style.getPropertyValue("--code-aside")).toBe("120px");
  });
});

describe("the code's colours", () => {
  it("come by the file's extension, keep the text, and the added, removed and changed words", async () => {
    await opened();
    await show();
    const row = (kind: string) => section("src/session.ts").querySelector(`.code-row.${kind}`)!;
    await waitFor(() => expect(colourOf(row("add"), "const")).toBe("var(--code-keyword)"));

    for (const [kind, word] of [
      ["del", "cookie"],
      ["add", "session"],
    ]) {
      expect(row(kind).querySelector(".code-text")!.textContent).toBe(`const name = "${word} jar"; // the old one`);
      // The word is marked, in the text's own colour; the string goes on after it.
      expect([...row(kind).querySelectorAll(".word")].map((w) => w.textContent)).toEqual([word]);
      expect(colourOf(row(kind), word)).toBeUndefined();
      expect(colourOf(row(kind), " jar")).toBe("var(--code-string)");
      expect(colourOf(row(kind), "// the old one")).toBe("var(--code-comment)");
    }
    // Inside a string that began a line before.
    const inString = section("src/session.ts").querySelectorAll(".code-row")[3];
    expect(colourOf(inString, "const two")).toBe("var(--code-string)");
  });

  it("are there side by side too, as it was on the left", async () => {
    await split();
    const row = () => half("src/session.ts", 'const name = "cookie jar"; // the old one', "old");
    await waitFor(() => expect(colourOf(row(), " jar")).toBe("var(--code-string)"));
    expect(row()).toHaveClass("del");
    expect(row().querySelector(".word")).toHaveTextContent("cookie");
  });

  it("a file Shiki doesn't know is plain", async () => {
    await opened();
    await show();
    await waitFor(() => expect(section("src/session.ts").querySelector(".code-text [style]")).not.toBeNull());
    const text = [...section("src/notes.unknown").querySelectorAll(".code-text")];
    expect(text.map((t) => t.textContent)).toEqual(['const a = "b";', 'const a = "c";']);
    expect(section("src/notes.unknown").querySelector(".code-text [style]")).toBeNull();
    expect([...section("src/notes.unknown").querySelectorAll(".word")].map((w) => w.textContent)).toEqual(["b", "c"]);
  });
});
