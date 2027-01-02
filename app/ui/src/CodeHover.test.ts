// Hover in a code review: what a language server says of the symbol the
// mouse rests on, when it is asked, and what is said when it can't be. The
// servers are slate-core's (tested in Rust against a fake one); here `invoke`
// is faked, and where the mouse is in a line too: jsdom has no layout.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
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
const FILES: FakeCodeFile[] = [
  { path: LOGIN, base: "fn old() {}\nfn same() {}\n", head: "fn größe(n: u8) -> Jar {}\nfn same() {}\nlet x = 42;\n" },
  { path: "notes.md", base: "a\n", head: "b\n" },
];
const SAYS = [
  { kind: "code" as const, language: "rust", code: "pub struct Jar\n    size: usize" },
  { kind: "text" as const, text: "Holds <b>cookies</b>, see [x](http://example.com)" },
];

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
      codeHovers: { [`${LOGIN}:1:19`]: SAYS, [`${LOGIN}:1:3`]: [{ kind: "text", text: "A size" }], [`${LOGIN}:2:3`]: [{ kind: "text", text: "The same" }] },
      ...options,
    },
  );
  render(App);
  await show(0);
  return backend;
}
const rows = () => [...screen.getByRole("complementary", { name: "Sidebar" }).querySelectorAll<HTMLElement>("[data-kind=code]")];
async function show(n: number) {
  await waitFor(() => expect(rows().length).toBe(2));
  await userEvent.click(rows()[n]);
  await screen.findByRole("region", { name: LOGIN });
}

/** Rests the mouse on `column` of the line reading `text`. */
async function rest(text: string, column: number, within: Element | Document = document) {
  const line = [...within.querySelectorAll<HTMLElement>(".code-text")].find((l) => l.textContent === text)!;
  const texts = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
  let left = column;
  while (texts.nextNode() && left > texts.currentNode.textContent!.length) left -= texts.currentNode.textContent!.length;
  document.caretPositionFromPoint = () => ({ offsetNode: texts.currentNode, offset: left }) as CaretPosition;
  await fireEvent.mouseMove(line);
}
const tip = () => screen.queryByRole("tooltip");
const asked = (backend: ReturnType<typeof fakeBackend>) => backend.of("code_hover").map(({ args }) => `${args.path}:${args.line}:${args.column}`);
const toasts = () => [...document.querySelectorAll("[data-toast]")].map((t) => t.textContent?.trim());
/** Longer than the mouse has to rest. */
const aWhile = () => new Promise((r) => setTimeout(r, 450));
const NEW = "fn größe(n: u8) -> Jar {}";

afterEach(() => {
  Reflect.deleteProperty(document, "caretPositionFromPoint");
});

describe("Hover in a code review", () => {
  it("shows what the server says of the symbol under the mouse, as text", async () => {
    const backend = await opened();
    expect(backend.of("open_code_servers").map((c) => c.args)).toEqual([{ space: "notes", path: ticket(1), whole: false }]);

    await rest(NEW, 21);
    expect(tip()).toBeNull();
    const shown = await screen.findByRole("tooltip");

    // Asked of the word's start, in the file's own columns.
    expect(asked(backend)).toEqual([`${LOGIN}:1:19`]);
    expect([...shown.querySelectorAll(".code-text")].map((l) => l.textContent)).toEqual(["pub struct Jar", "    size: usize"]);
    expect(shown).toHaveTextContent("Holds <b>cookies</b>, see [x](http://example.com)");
    expect(shown.querySelector("a, b, img")).toBeNull();
    await waitFor(() => expect(shown.querySelector("[style*='--code-']")).not.toBeNull());
  });

  it("asks once a symbol, and only when the mouse rests there", async () => {
    const backend = await opened();
    await rest(NEW, 20);
    await rest("fn same() {}", 4);
    await rest(NEW, 4);
    expect(await screen.findByRole("tooltip")).toHaveTextContent("A size");
    await rest(NEW, 7);
    await rest("fn same() {}", 4);
    await waitFor(() => expect(tip()).toHaveTextContent("The same"));
    await rest(NEW, 3);
    await waitFor(() => expect(tip()).toHaveTextContent("A size"));

    expect(asked(backend)).toEqual([`${LOGIN}:1:3`, `${LOGIN}:2:3`]);
  });

  it("asks nothing of a removed line, a number, a space or a file with no server", async () => {
    const backend = await opened();
    for (const [text, column] of [["fn old() {}", 4], ["let x = 42;", 9], [NEW, 25], ["b", 0]] as const) {
      await rest(text, column);
      await aWhile();
    }
    expect(backend.of("code_hover")).toHaveLength(0);

    // Side by side, an unchanged line is the new side's on the right only.
    await userEvent.keyboard(" gd");
    await waitFor(() => expect(document.querySelector(".code-pair")).not.toBeNull());
    await rest("fn same() {}", 4, document.querySelector(".code-row.old:not(.del)")!);
    await aWhile();
    expect(backend.of("code_hover")).toHaveLength(0);
    await rest("fn same() {}", 4, document.querySelector(".code-row.now:not(.add)")!);
    expect(await screen.findByRole("tooltip")).toHaveTextContent("The same");
  });

  it("asks again later when the server had nothing to say yet", async () => {
    const codeHovers: FakeOptions["codeHovers"] = {};
    const backend = await opened({ codeHovers });
    await rest(NEW, 4);
    await waitFor(() => expect(asked(backend)).toHaveLength(1));
    expect(tip()).toBeNull();
    codeHovers[`${LOGIN}:1:3`] = [{ kind: "text", text: "Ready now" }];
    await rest(NEW, 9);
    await rest(NEW, 4);
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Ready now");
  });

  it("goes when the mouse leaves, unless it goes into it, on <esc> and on a scroll", async () => {
    await opened();
    await rest(NEW, 4);
    await fireEvent.mouseLeave(document.querySelector(".code-lines")!);
    await aWhile();
    // It left before the symbol was asked about: nothing came.
    expect(tip()).toBeNull();

    await rest(NEW, 4);
    await screen.findByRole("tooltip");
    await fireEvent.mouseLeave(document.querySelector(".code-lines")!);
    await fireEvent.mouseEnter(tip()!);
    await aWhile();
    expect(tip()).not.toBeNull();
    await fireEvent.mouseLeave(tip()!);
    await waitFor(() => expect(tip()).toBeNull());

    // <esc> closes the tip, then the review.
    await rest(NEW, 4);
    await screen.findByRole("tooltip");
    await userEvent.keyboard("{Escape}");
    expect(tip()).toBeNull();
    expect(screen.getByTestId("code-range")).toBeInTheDocument();

    await rest(NEW, 4);
    await screen.findByRole("tooltip");
    await fireEvent.scroll(screen.getByTestId("code-files"));
    expect(tip()).toBeNull();
  });

  it("an answer that comes once the mouse is elsewhere isn't shown", async () => {
    const backend = await opened();
    const release = backend.hold("code_hover");
    await rest(NEW, 4);
    await waitFor(() => expect(asked(backend)).toHaveLength(1));
    await rest(NEW, 9);
    release();
    await aWhile();
    expect(tip()).toBeNull();
  });

  it("the servers stop when the review closes, and another's start", async () => {
    const backend = await opened();
    await show(1);
    await waitFor(() => expect(backend.of("open_code_servers").map((c) => c.args.path)).toEqual([ticket(1), ticket(2)]));
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(backend.of("close_code_servers")).toHaveLength(2));
  });

  it("a missing server is said once, however many reviews need it", async () => {
    const missing = [
      { name: "rust-analyzer", program: "rust-analyzer", extensions: ["rs"] },
      { name: "gopls", program: "my-gopls", extensions: ["go"] },
    ];
    await opened({ codeServers: { missing } });
    const said = "Install rust-analyzer to see types in .rs files here, and open the code review again. Settings → Agents → Language servers switches it off";
    await waitFor(() => expect(toasts()).toHaveLength(2));
    expect(toasts()[0]).toContain(said);
    expect(toasts()[1]).toContain("`my-gopls` isn't on this computer, so there are no types in .go files here");

    for (const button of document.querySelectorAll<HTMLElement>("[data-toast] button")) await userEvent.click(button);
    await show(1);
    await aWhile();
    expect(toasts()).toEqual([]);
  });

  it("a server that doesn't run is said once", async () => {
    const backend = await opened();
    backend.fail("code_hover", "rust-analyzer doesn't run, so there is no hover or definition in .rs files until slate restarts: it ended");
    await rest(NEW, 4);
    await waitFor(() => expect(toasts()).toHaveLength(1));
    await userEvent.click(document.querySelector<HTMLElement>("[data-toast] button")!);
    await rest(NEW, 20);
    await waitFor(() => expect(asked(backend)).toHaveLength(2));
    await aWhile();
    expect(toasts()).toEqual([]);
  });

  it("no checkout at the commit shows in the toolbar, with no toast", async () => {
    const backend = await opened({ codeServers: { no_checkout: "a1b2c3d" } });
    const toolbar = screen.getByRole("toolbar", { name: "How it is shown" });
    await waitFor(() => expect(toolbar).toHaveTextContent("No checkout at a1b2c3d: no hover"));
    expect(toasts()).toEqual([]);
    await rest(NEW, 4);
    await aWhile();
    expect(backend.of("code_hover")).toHaveLength(0);
  });

  it("why slate couldn't make a checkout is said once, and the review opens", async () => {
    await opened({ codeServers: { no_checkout: "a1b2c3d", no_checkout_why: "no space left on device" } });
    await waitFor(() =>
      expect(toasts()).toEqual([
        expect.stringContaining("slate couldn't make a checkout of a1b2c3d for the language server, so there is no hover: no space left on device"),
      ]),
    );
    expect(screen.getByRole("toolbar", { name: "How it is shown" })).toHaveTextContent("No checkout at a1b2c3d: no hover");
    await userEvent.click(document.querySelector<HTMLElement>("[data-toast] button")!);
    await show(1);
    await aWhile();
    expect(toasts()).toEqual([]);
  });

  it("by commit, asks only about a file no later commit changed", async () => {
    const backend = await opened({
      codeCommits: {
        [ticket(1)]: [
          { sha: ONE, subject: "one", files: [{ path: LOGIN, base: FILES[0].base, head: "fn first() {}\n" }] },
          { sha: HEAD, subject: "two", files: [{ path: LOGIN, base: "fn first() {}\n", head: FILES[0].head }] },
        ],
      },
    });
    await userEvent.keyboard("gc");
    await waitFor(() => expect(document.querySelectorAll("[data-commit]")).toHaveLength(2));
    const [first, last] = document.querySelectorAll<HTMLElement>("[data-commit]");
    await waitFor(() => expect(first.querySelector(".code-row.add")).not.toBeNull());
    await rest("fn first() {}", 4, first);
    await aWhile();
    expect(backend.of("code_hover")).toHaveLength(0);

    await userEvent.click(within(last).getByRole("button"));
    await waitFor(() => expect(last.querySelector(".code-row.add")).not.toBeNull());
    await rest(NEW, 4, last);
    expect(await screen.findByRole("tooltip")).toHaveTextContent("A size");
  });
});
