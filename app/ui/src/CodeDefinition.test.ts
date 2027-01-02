// Go to definition in a code review: the file a symbol is defined in, opened
// over the review at its line, and the way back. slate-core asks the language
// servers and reads the file (tested in Rust against a fake one); here `invoke`
// is faked, and where the mouse is in a line too: jsdom has no layout.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import type { Definition } from "./lib/api";
import { setOs } from "./lib/platform";
import { type FakeCodeFile, type FakeOptions, diffSettings, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PLAN = "projects/app/plans/2026-12-24-auth/plan.md";
const ticket = (n: number) => `projects/app/plans/2026-12-24-auth/tickets/TICK-00${n}-login.md`;
const BASE = "3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c";
const ONE = "1111111aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const HEAD = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";
const LOGIN = "src/login.rs";
const NEW = "fn größe(n: u8) -> Jar {}";
const SAME = Array.from({ length: 30 }, (_, i) => `let a${i} = ${i};\n`).join("");
const FILES: FakeCodeFile[] = [
  { path: LOGIN, base: `fn old() {}\n${SAME}`, head: `${NEW}\n${SAME}` },
  { path: "notes.md", base: "a\n", head: "b\n" },
];
/** 500 lines, the struct on line 321. */
const JAR = Array.from({ length: 500 }, (_, i) => (i === 320 ? "pub struct Jar(Lid); // <b>" : `// line ${i + 1}`)).join("\n") + "\n";
const here = (path: string, line: number, column: number, text: string, answers = true): Definition => ({ kind: "here", path, line, column, text, answers });
const DEFINED: FakeOptions["codeDefinitions"] = {
  [`${LOGIN}:1:19`]: here("src/jar.rs", 321, 11, JAR),
  "src/jar.rs:321:15": here("src/lid.rs", 1, 11, "pub struct Lid;\n", false),
  [`${LOGIN}:1:9`]: { kind: "outside" },
  [`${LOGIN}:1:3`]: here(LOGIN, 1, 3, `${NEW}\n${SAME}`),
};

async function opened(options: FakeOptions = {}) {
  const built = (n: number) => `---\ntype: ticket\nid: TICK-00${n}\nstatus: awaiting-you\nreview_base: ${BASE}\nreview_head: ${HEAD}\n---\n# TICK-00${n}: Login\n`;
  const backend = fakeBackend(
    {
      "_config.md": "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app | app | on |\n",
      [PLAN]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Auth\n",
      [ticket(1)]: built(1),
      [ticket(2)]: built(2),
    },
    {
      mode: "review",
      settings: diffSettings(),
      codeReviews: { [ticket(1)]: FILES, [ticket(2)]: FILES },
      codeServers: { paths: [LOGIN] },
      codeHovers: { [`${LOGIN}:1:19`]: [{ kind: "text", text: "A jar" }], "src/jar.rs:321:15": [{ kind: "text", text: "A lid" }] },
      codeDefinitions: DEFINED,
      ...options,
    },
  );
  render(App);
  await show(0);
  return backend;
}
const entries = () => [...screen.getByRole("complementary", { name: "Sidebar" }).querySelectorAll<HTMLElement>("[data-kind=code]")];
async function show(n: number) {
  await waitFor(() => expect(entries().length).toBe(2));
  await userEvent.click(entries()[n]);
  await screen.findByRole("region", { name: LOGIN });
}

const lineOf = (text: string, within: Element | Document = document) => [...within.querySelectorAll<HTMLElement>(".code-text")].find((l) => l.textContent === text)!;
/** Puts the mouse on `column` of the line reading `text`; that line. */
async function point(text: string, column: number, within: Element | Document = document) {
  const line = lineOf(text, within);
  const texts = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
  let left = column;
  while (texts.nextNode() && left > texts.currentNode.textContent!.length) left -= texts.currentNode.textContent!.length;
  document.caretPositionFromPoint = () => ({ offsetNode: texts.currentNode, offset: left }) as CaretPosition;
  await fireEvent.mouseMove(line);
  return line;
}
async function cmdClick(text: string, column: number, within?: Element | Document) {
  await fireEvent.click(await point(text, column, within), { metaKey: true });
}
const view = (path: string) => screen.queryByRole("region", { name: `${path}, to read` });
const jar = () => screen.findByRole("region", { name: "src/jar.rs, to read" });
const asked = (backend: ReturnType<typeof fakeBackend>) => backend.of("code_definition").map(({ args }) => `${args.path}:${args.line}:${args.column}`);
const toasts = () => [...document.querySelectorAll("[data-toast]")].map((t) => t.textContent?.trim());
const inHand = () => document.querySelector("[data-in-hand]")?.textContent?.trim();
const aWhile = () => new Promise((r) => setTimeout(r, 50));

afterEach(() => {
  Reflect.deleteProperty(document, "caretPositionFromPoint");
  Reflect.deleteProperty(Element.prototype, "scrollIntoView");
  setOs("mac");
});

describe("Go to definition in a code review", () => {
  it("a cmd-click opens the file it is in, to read, at the line", async () => {
    const scrolled: [string | undefined, unknown][] = [];
    Element.prototype.scrollIntoView = function (this: HTMLElement, how) {
      scrolled.push([this.dataset.row, how]);
    };
    const backend = await opened();
    await cmdClick(NEW, 21);
    const file = await jar();

    // Asked of the word's start, in the file's own columns.
    expect(asked(backend)).toEqual([`${LOGIN}:1:19`]);
    expect(file).toHaveTextContent("read-only, at a1b2c3d");
    expect(file.querySelectorAll("[data-row]")).toHaveLength(500);
    const marked = file.querySelectorAll("[data-marked]");
    expect([...marked].map((m) => m.textContent?.trim())).toEqual(["321pub struct Jar(Lid); // <b>"]);
    expect(scrolled.at(-1)).toEqual(["321", { block: "center" }]);
    // The review is under it, unseen, and its keys rest.
    expect(screen.queryByRole("region", { name: LOGIN })).toBeNull();
    await userEvent.keyboard("gAgRcv]cgw");
    expect(backend.of("approve_code_review")).toHaveLength(0);
    expect(backend.of("edit_code_review")).toHaveLength(0);
    expect(document.querySelector("textarea")).toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("with Ctrl where that is the key, and a plain click only takes the line", async () => {
    setOs("linux");
    const backend = await opened();
    const line = await point(NEW, 21);
    await fireEvent.click(line);
    await fireEvent.click(line, { metaKey: true });
    await aWhile();
    expect(asked(backend)).toEqual([]);
    await fireEvent.click(line, { ctrlKey: true });
    await jar();
  });

  it("Back returns to the review as it was: scroll, line, folds, layout and what was typed", async () => {
    const backend = await opened();
    await userEvent.click(screen.getByRole("button", { name: "Fold notes.md" }));
    await userEvent.click(screen.getByRole("button", { name: /^Show \d+ unchanged lines/ }));
    await userEvent.keyboard(" gd");
    await waitFor(() => expect(document.querySelector(".code-pair")).not.toBeNull());
    await userEvent.click(lineOf("let a20 = 20;"));
    await userEvent.keyboard("c");
    await userEvent.type(await screen.findByRole("textbox", { name: /^Comment on line 22/ }), "half a th");
    const row = document.querySelector(".code-pair");
    const scroller = screen.getByTestId("code-files");

    await point(NEW, 21);
    scroller.scrollTop = 140;
    await cmdClick(NEW, 21);
    await jar();
    // A click takes its line in hand too.
    expect(inHand()).toContain(NEW);
    await userEvent.click(screen.getByRole("button", { name: /^Back/ }));

    expect(view("src/jar.rs")).toBeNull();
    expect(screen.getByTestId("code-files")).toBe(scroller);
    expect(scroller.scrollTop).toBe(140);
    expect(document.querySelector(".code-pair")).toBe(row);
    expect(inHand()).toContain(NEW);
    expect(screen.getByRole("button", { name: "Show notes.md" })).toBeInTheDocument();
    expect(lineOf("let a20 = 20;")).toBeDefined();
    expect(screen.getByRole("textbox", { name: /^Comment on line 22/ })).toHaveValue("half a th");
    // Nothing was read again, and the keys work on the review.
    expect(backend.of("code_review")).toHaveLength(1);
    expect(backend.of("open_code_servers")).toHaveLength(1);
    await userEvent.keyboard("j");
    expect(inHand()).toContain("let a0 = 0;");
  });

  it("gd and the hover's button go there too, and from there on, one step back at a time", async () => {
    const backend = await opened();
    await point(NEW, 21);
    const tip = await screen.findByRole("tooltip");
    await userEvent.click(within(tip).getByRole("button", { name: /^Go to definition/ }));
    const file = await jar();
    expect(screen.queryByRole("tooltip")).toBeNull();

    // Hover works in it, and so does gd.
    await point("pub struct Jar(Lid); // <b>", 16, file);
    expect(await screen.findByRole("tooltip")).toHaveTextContent("A lid");
    file.querySelector<HTMLElement>("[data-testid=file-view]")!.scrollTop = 77;
    await userEvent.keyboard("gd");
    await waitFor(() => expect(view("src/lid.rs")).not.toBeNull());
    expect(view("src/jar.rs")).toBeNull();
    expect(asked(backend)).toEqual([`${LOGIN}:1:19`, "src/jar.rs:321:15"]);

    // No server answers for that one.
    await cmdClick("pub struct Lid;", 12, view("src/lid.rs")!);
    await userEvent.keyboard("gd");
    await waitFor(() => expect(toasts().join()).toContain("No language server answers for this file here"));
    expect(asked(backend)).toHaveLength(2);

    await userEvent.keyboard("{Escape}");
    expect(view("src/lid.rs")).toBeNull();
    expect(view("src/jar.rs")).toBe(file);
    expect(screen.getByTestId("file-view").scrollTop).toBe(77);
    // What was gone from is in hand again.
    await userEvent.keyboard("gd");
    await waitFor(() => expect(view("src/lid.rs")).not.toBeNull());

    await userEvent.keyboard("{Escape}{Escape}");
    expect(screen.getByRole("region", { name: LOGIN })).toBeInTheDocument();
    await point("let a0 = 0;", 5);
    await point(NEW, 21);
    expect(await screen.findByRole("tooltip")).toHaveTextContent("A jar");
    await userEvent.keyboard("{Escape}{Escape}");
    await waitFor(() => expect(screen.queryByTestId("code-range")).toBeNull());
  });

  it("j, k and the arrows scroll the file, not the review under it", async () => {
    await opened();
    await cmdClick(NEW, 21);
    await jar();
    await userEvent.keyboard("jj{ArrowDown}k");
    expect(screen.getByTestId("file-view").scrollTop).toBe(40);
    expect(inHand()).toContain(NEW);
  });

  it("gd is about the last name pointed at, when it is on the line in hand", async () => {
    const backend = await opened();
    const hint = "Point at a name on the line in hand first, then press gd";
    await userEvent.keyboard("gd");
    await waitFor(() => expect(toasts().join()).toContain(hint));

    await fireEvent.click(await point(NEW, 21));
    await fireEvent.mouseLeave(document.querySelector(".code-lines")!);
    await userEvent.keyboard("jgd");
    await aWhile();
    expect(asked(backend)).toEqual([]);
    await userEvent.keyboard("kgd");
    await jar();
  });

  it("says when there is none, or it is outside the repo, or here", async () => {
    const backend = await opened();
    await cmdClick("let a0 = 0;", 5);
    await waitFor(() => expect(toasts().join()).toContain("No definition found"));
    await cmdClick(NEW, 10);
    await waitFor(() => expect(toasts().join()).toContain("defined outside this repo's code"));
    await cmdClick(NEW, 4);
    await waitFor(() => expect(toasts().join()).toContain("This is its definition"));
    backend.fail("code_definition", "slate doesn't show `logo.rs`: it is a symlink");
    await cmdClick(NEW, 21);
    await waitFor(() => expect(toasts().join()).toContain("slate doesn't show `logo.rs`: it is a symlink"));
    expect(document.querySelector(".file-view")).toBeNull();
  });

  it("asks nothing of a removed line or a file with no server", async () => {
    const backend = await opened();
    await cmdClick("fn old() {}", 4);
    await cmdClick("b", 0);
    await userEvent.keyboard("gd");
    await waitFor(() => expect(toasts().join()).toContain("No language server answers for this file here"));
    expect(asked(backend)).toEqual([]);
  });

  it("an answer that comes once the review was left opens nothing", async () => {
    const backend = await opened();
    const release = backend.hold("code_definition");
    await cmdClick(NEW, 21);
    await waitFor(() => expect(asked(backend)).toHaveLength(1));
    await show(1);
    release();
    await aWhile();
    expect(view("src/jar.rs")).toBeNull();

    // Nor does one opened stay over the next review.
    await cmdClick(NEW, 21);
    await jar();
    await show(0);
    expect(document.querySelector(".file-view")).toBeNull();
  });

  it("by commit, Back returns to the commits as they were open", async () => {
    await opened({
      codeCommits: {
        [ticket(1)]: [
          { sha: ONE, subject: "one", files: [{ path: "notes.md", base: "a\n", head: "b\n" }] },
          { sha: HEAD, subject: "two", files: [FILES[0]] },
        ],
      },
    });
    await userEvent.keyboard("gc");
    await waitFor(() => expect(document.querySelectorAll("[data-commit]")).toHaveLength(2));
    const last = document.querySelectorAll<HTMLElement>("[data-commit]")[1];
    if (!last.querySelector(".code-row")) await userEvent.click(within(last).getByRole("button"));
    await waitFor(() => expect(last.querySelector(".code-row.add")).not.toBeNull());
    await cmdClick(NEW, 21, last);
    await jar();
    await userEvent.keyboard("{Escape}");
    expect(document.querySelectorAll("[data-commit]")[1]).toBe(last);
    expect(last.querySelector(".code-row.add")).not.toBeNull();
    expect(inHand()).toContain(NEW);
  });
});
