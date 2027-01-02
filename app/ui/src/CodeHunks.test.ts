// The styles of a code review, and Hunks: one change at a time, source first,
// with what the user says of each on a strip and a summary at the end. Its
// comments, range and hunk in hand are Diff's too. What changed is slate-core's
// (tested in Rust on real repositories); here `invoke` is faked.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { type FakeCodeFile, type FakeComment, type FakeOptions, diffSettings, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PLAN = "projects/app/plans/2026-12-24-auth/plan.md";
const TICKET = "projects/app/plans/2026-12-24-auth/tickets/TICK-001-login.md";
const BASE = "3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c";
const LAST = "99aa88bb77cc66dd55ee44ff33a1b2c3d4e5f607";
const HEAD = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";

const ticket = (head = HEAD) =>
  `---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\nreview_base: ${BASE}\nreview_head: ${head}\n---\n# TICK-001: Login\n`;
const lines = Array.from({ length: 60 }, (_, i) => `line ${i + 1}\n`);
/** `lines` with some of them (by number) another text. */
const login = (more: Record<number, string>) => lines.map((l, i) => more[i + 1] ?? l).join("");
const NOW = { 2: "two\n", 40: "forty\n" };
const LOGIN = "src/login.ts";
const FILES: FakeCodeFile[] = [
  { path: "README.md", base: "a\n", head: "b\n" },
  { path: "src/login.test.ts", head: "test\n" },
  { path: LOGIN, base: login({}), head: login(NOW) },
  { path: "src/logo.png", no_text: "binary" },
];
const ORDER = ["src/login.ts, line 2", "src/login.ts, line 40", "src/logo.png", "src/login.test.ts, line 1", "README.md, line 1"];
const on = (path: string, line: number | null = null, old = false) => ({ path, line, old });

function setup(options: FakeOptions = {}, comments: FakeComment[] = []) {
  const backend = fakeBackend(
    {
      "_config.md": "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app | app | on |\n",
      [PLAN]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Auth\n",
      [TICKET]: ticket(),
    },
    { mode: "review", codeReviews: { [TICKET]: FILES }, codeComments: { [TICKET]: { comments } }, ...options },
  );
  render(App);
  return backend;
}
const codeRow = () => screen.getByRole("complementary", { name: "Sidebar" }).querySelector<HTMLElement>("[data-kind=code]");
async function open() {
  await userEvent.click(await waitFor(() => codeRow() ?? Promise.reject(new Error("no Code row"))));
  await screen.findByTestId("code-range");
}
async function opened(options: FakeOptions = {}, comments: FakeComment[] = []) {
  const backend = setup(options, comments);
  await open();
  return backend;
}

const style = (name: string) => within(screen.getByRole("group", { name: "Style" })).getByRole("button", { name });
const pressed = () => within(screen.getByRole("group", { name: "Style" })).getAllByRole("button").filter((b) => b.getAttribute("aria-pressed") === "true").map((b) => b.textContent);
const strip = () => screen.getByRole("navigation", { name: "Hunks" });
const squares = () => within(strip()).getAllByRole("button");
/** What the strip says of each, without where it is. */
const said = () => squares().map((b) => b.getAttribute("aria-label")!.split(": ")[1]);
/** The change that shows, as its region is called. */
const now = () => document.querySelector("[data-hunk]")?.getAttribute("aria-label");
const shown = () => [...document.querySelectorAll("[data-hunk] .code-row")].map((r) => [...r.querySelectorAll(".code-mark, .code-text")].map((c) => c.textContent?.trim()).join("|"));
const inHand = () => document.querySelector("[data-in-hand] .code-text")?.textContent?.trim();
const thread = (text: string) => screen.findByRole("article", { name: `Comment: ${text}` });
const box = (name: string | RegExp) => screen.findByRole("textbox", { name });
const save = (field: HTMLElement) => fireEvent.keyDown(field, { key: "Enter", metaKey: true });
const edits = (backend: ReturnType<typeof setup>) => backend.of("edit_code_review").map((c) => c.args.edit);
const summary = () => screen.getByRole("region", { name: "Summary" });
const counts = () => within(summary()).getAllByRole("listitem").slice(0, 4).map((l) => l.textContent?.replace(/\s+/g, " ").trim());
const key = (name: RegExp) => within(screen.getByRole("toolbar", { name: "This hunk" })).getByRole("button", { name });
const savedStyles = (backend: ReturnType<typeof setup>) =>
  backend.of("save_settings").map((c) => (c.args.settings as { code_review: { last_style: string } }).code_review.last_style);

describe("the style switch", () => {
  it("changes the view by button, 1 and 2, and SPC g v; Tour isn't there yet, and says so", async () => {
    await opened();
    expect(pressed()).toEqual(["Hunks"]);
    expect(now()).toBe(ORDER[0]);

    await userEvent.click(style("Diff"));
    expect(pressed()).toEqual(["Diff"]);
    expect(now()).toBeUndefined();
    expect(document.querySelectorAll("[data-code-file]")).toHaveLength(4);
    await userEvent.click(style("Hunks"));
    expect(now()).toBe(ORDER[0]);

    await userEvent.keyboard("1");
    expect(pressed()).toEqual(["Diff"]);
    await userEvent.keyboard("2");
    expect(pressed()).toEqual(["Hunks"]);
    await userEvent.keyboard(" gv");
    expect(pressed()).toEqual(["Diff"]);
    await userEvent.keyboard(" gv");
    expect(pressed()).toEqual(["Hunks"]);

    expect(style("Tour")).toBeDisabled();
    expect(style("Tour").parentElement).toHaveAttribute("title", expect.stringContaining("comes in a later version"));
    await userEvent.keyboard("3");
    expect(pressed()).toEqual(["Hunks"]);
    expect(await screen.findByText(/^Tour, where the agent walks you through/)).toBeInTheDocument();
  });

  it("SPC g v with no code review open says what it is for", async () => {
    setup({ git: { branch: "main", uncommitted: 0, pages: [] } });
    await screen.findAllByText("Nothing changed outside slate this week.");
    await userEvent.keyboard(" gv");
    expect(await screen.findByText(/open one first/)).toBeInTheDocument();
  });

  it("stays at the same hunk both ways, also one Diff had folded", async () => {
    await opened({ codeComments: { [TICKET]: { viewed: [LOGIN] } } });
    await userEvent.keyboard("]c");
    expect(now()).toBe(ORDER[1]);
    await userEvent.keyboard("j1");
    expect(inHand()).toBe("forty");
    expect(document.querySelector("[data-in-hand]")!.closest("[data-code-file]")).toHaveAttribute("aria-label", LOGIN);
    expect(screen.getByTestId("status-review")).toHaveTextContent("hunk 2/2");

    await userEvent.keyboard("[[c[[c[[c[[c2");
    expect(now()).toBe("README.md, line 1");
    // A file with no lines is one too.
    await userEvent.keyboard("[[c[[c1");
    expect(document.querySelector("[data-code-file].current")).toHaveAttribute("aria-label", "src/logo.png");
    await userEvent.keyboard("2");
    expect(now()).toBe("src/logo.png");
  });

  it("f shows the hunk in Diff, which isn't the style used from then on", async () => {
    const backend = await opened();
    await userEvent.keyboard("]c");
    await userEvent.click(key(/^Whole file/));
    expect(pressed()).toEqual(["Diff"]);
    expect(inHand()).toBe("line 40");
    expect(savedStyles(backend)).toEqual([]);
  });
});

describe("Open reviews in", () => {
  it("is read when a review opens", async () => {
    await opened({ settings: diffSettings() });
    expect(pressed()).toEqual(["Diff"]);
    await userEvent.keyboard("2{Escape}");
    await open();
    expect(pressed()).toEqual(["Diff"]);
  });

  it("the last used: what the switch was left at, saved only when that changes", async () => {
    const backend = await opened({ settings: diffSettings({ open_in: "last" }) });
    expect(pressed()).toEqual(["Hunks"]);
    await userEvent.keyboard("2");
    expect(savedStyles(backend)).toEqual([]);
    await userEvent.keyboard("1");
    await waitFor(() => expect(savedStyles(backend)).toEqual(["diff"]));
    await userEvent.keyboard("1{Escape}");
    await open();
    expect(pressed()).toEqual(["Diff"]);
    expect(savedStyles(backend)).toEqual(["diff"]);
  });
});

describe("Hunks", () => {
  it("shows source, tests, docs, one at a time; a file with no text is one too", async () => {
    await opened();
    expect(squares().map((b) => b.getAttribute("aria-label")!.split(": ")[0])).toEqual(ORDER);
    expect(screen.getByTestId("hunk-at")).toHaveTextContent("1 of 5");
    expect(shown()).toEqual(["|line 1", "-|line 2", "+|two", "|line 3", "|line 4", "|line 5"]);
    expect(inHand()).toBe("line 2");

    await userEvent.keyboard("]c]c");
    expect(now()).toBe("src/logo.png");
    expect(screen.getByRole("region", { name: "src/logo.png" })).toHaveTextContent("A binary file");
    await userEvent.keyboard("]f");
    expect(now()).toBe(ORDER[3]);
    await userEvent.keyboard("[[f[[f");
    expect(now()).toBe(ORDER[0]);
    await userEvent.click(squares()[4]);
    expect(now()).toBe(ORDER[4]);
    expect(screen.getByTestId("status-review")).toHaveTextContent("hunk 5/5");
  });

  it("a and s mark it and go on, u takes the last one back and returns to it; each is a button too", async () => {
    const backend = await opened();
    await userEvent.keyboard("as");
    expect(now()).toBe(ORDER[2]);
    expect(said()).toEqual(["fine", "skipped", "not looked at", "not looked at", "not looked at"]);

    await userEvent.keyboard("u");
    expect(now()).toBe(ORDER[1]);
    expect(said().slice(0, 2)).toEqual(["fine", "not looked at"]);
    await userEvent.click(key(/^Fine/));
    await userEvent.click(key(/^Skip/));
    expect(said()).toEqual(["fine", "fine", "skipped", "not looked at", "not looked at"]);

    // One said again: undo gives it back what it was.
    await userEvent.click(squares()[0]);
    await userEvent.keyboard("s");
    expect(said()[0]).toBe("skipped");
    await userEvent.click(key(/^Undo/));
    expect([now(), said()[0]]).toEqual([ORDER[0], "fine"]);
    await userEvent.keyboard("uuu");
    expect(said()).toEqual(Array(5).fill("not looked at"));
    await userEvent.keyboard("u");
    expect(await screen.findByText(/^Nothing to undo/)).toBeInTheDocument();
    // Nothing of this is on the Page.
    expect(edits(backend)).toEqual([]);
  });

  it("keeps what was said for that commit, over styles and closing it, and starts afresh at another", async () => {
    const backend = await opened();
    await userEvent.keyboard("a12{Escape}");
    await open();
    expect(now()).toBe(ORDER[0]);
    expect(said()[0]).toBe("fine");

    await backend.outside({ [TICKET]: ticket("b".repeat(40)) });
    await waitFor(() => expect(said()[0]).toBe("not looked at"));
  });

  it("c and n comment on the line in hand, and go on; they show in Diff, and undo leaves them", async () => {
    const backend = await opened();
    await userEvent.keyboard("jc");
    const field = await box("Comment on line 2 of src/login.ts");
    await userEvent.keyboard("Why two?");
    await save(field);
    await waitFor(() => expect(now()).toBe(ORDER[1]));
    expect(said()[0]).toBe("commented, 1 open comment");

    await userEvent.click(key(/^Nit/));
    const nit = await box("Comment on removed line 40 of src/login.ts");
    expect(nit).toHaveValue("NBD: ");
    await userEvent.keyboard("shorter?");
    await save(nit);
    await waitFor(() => expect(now()).toBe(ORDER[2]));
    expect(edits(backend)).toEqual([
      { kind: "comment", location: on(LOGIN, 2), quote: "two", at: HEAD, text: "Why two?" },
      { kind: "comment", location: on(LOGIN, 40, true), quote: "line 40", at: BASE, text: "NBD: shorter?" },
    ]);

    // A file with no lines is commented on as a whole.
    await userEvent.keyboard("c");
    await box("Comment on src/logo.png");
    await userEvent.keyboard("{Escape}");
    await userEvent.keyboard("u");
    expect(await screen.findByText(/^Nothing to undo/)).toBeInTheDocument();
    expect(said().slice(0, 2)).toEqual(["commented, 1 open comment", "commented, 1 open comment"]);

    await userEvent.keyboard("1");
    expect(within(screen.getByRole("region", { name: LOGIN })).getAllByRole("article")).toHaveLength(2);
    expect(await thread("shorter?")).toHaveClass("nit");
  });

  it("a nit begun and left isn't one when a comment is begun there; what was typed is kept", async () => {
    await opened();
    await userEvent.keyboard("n{Escape}c");
    expect(await box(/Comment on/)).toHaveValue("");
    await userEvent.keyboard("Mine{Escape}n");
    expect(await box(/Comment on/)).toHaveValue("NBD: Mine");
  });

  it("going elsewhere closes the box, keeping its text", async () => {
    await opened();
    await userEvent.keyboard("cHalf");
    await userEvent.click(squares()[1]);
    expect(screen.queryByRole("textbox", { name: /Comment on/ })).toBeNull();
    expect(await screen.findByText(/isn't saved yet/)).toBeInTheDocument();
    await userEvent.click(squares()[0]);
    await userEvent.keyboard("c");
    expect(await box(/Comment on/)).toHaveValue("Half");
  });

  it("a comment that can't be saved stays, and so does the hunk; C and a reply stay at it too", async () => {
    const backend = await opened();
    backend.fail("edit_code_review", "the disk is full");
    await userEvent.keyboard("cMine");
    await save(await box(/Comment on/));
    expect(await screen.findByText("the disk is full")).toBeInTheDocument();
    expect(now()).toBe(ORDER[0]);
    backend.fail("edit_code_review", null);
    await userEvent.click(screen.getByRole("button", { name: /^Cancel/ }));

    await userEvent.keyboard("CTwo files?");
    await save(await box("Comment on src/login.ts"));
    await userEvent.click(within(await thread("Two files?")).getByRole("button", { name: "Reply" }));
    await userEvent.type(await box("Reply"), "Maybe");
    await userEvent.click(screen.getByRole("button", { name: /^Reply ⌘/ }));
    await waitFor(async () => expect(await thread("Two files?")).toHaveTextContent("Maybe"));
    expect(now()).toBe(ORDER[0]);
  });

  it("j k move the line in hand over the lines shown, a click takes one, and e shows more", async () => {
    await opened();
    await userEvent.keyboard("]c");
    expect(shown()).toHaveLength(8);
    await userEvent.keyboard("kkkkk");
    expect(inHand()).toBe("line 37");
    await userEvent.keyboard("jjjjjjjjjj");
    expect([inHand(), now()]).toEqual(["line 43", ORDER[1]]);
    await userEvent.click([...document.querySelectorAll<HTMLElement>("[data-hunk] .code-row")][0]);
    expect([inHand(), now()]).toEqual(["line 37", ORDER[1]]);

    await userEvent.keyboard("e");
    expect(shown()).toHaveLength(28);
    await userEvent.click(key(/^More lines/));
    await userEvent.keyboard("ee");
    // As far as the file goes, its other hunk too.
    expect(shown().slice(0, 3)).toEqual(["|line 1", "-|line 2", "+|two"]);
    expect(shown()).toHaveLength(62);
    expect(key(/^More lines/)).toBeDisabled();
    // Only that hunk has more.
    await userEvent.keyboard("[[c");
    expect(shown()).toHaveLength(6);
  });

  it("is drawn side by side with SPC g d", async () => {
    await opened();
    await userEvent.keyboard(" gd");
    expect(document.querySelectorAll("[data-hunk] .code-pair")).toHaveLength(5);
  });

  it("v ticks the file as viewed, which marks no hunk", async () => {
    const backend = await opened();
    await userEvent.keyboard("v");
    await waitFor(() => expect(screen.getByRole("checkbox", { name: `Viewed: ${LOGIN}` })).toBeChecked());
    expect(edits(backend)).toMatchObject([{ kind: "viewed", path: LOGIN }]);
    expect(said()[0]).toBe("not looked at");
  });

  it("shows a comment on a line away from every hunk under the nearest one, saying where it is", async () => {
    await opened({}, [{ text: "And this?", location: on(LOGIN, 25), quote: "line 25", at: HEAD }]);
    expect(said()[1]).toBe("commented, 1 open comment");
    await userEvent.keyboard("]c");
    expect(await thread("And this?")).toHaveTextContent("line 25 line 25 you And this?");
  });

  it("a comment on the whole change is written from any hunk, and leaves it there", async () => {
    await opened();
    await userEvent.keyboard("a");
    await userEvent.click(screen.getByTitle("Comment on the whole change"));
    const field = await box("Comment on the whole change");
    await userEvent.type(field, "Nice");
    await save(field);
    await waitFor(() => expect(screen.queryByRole("textbox")).toBeNull());
    expect(now()).toBe(ORDER[1]);
    await userEvent.click(screen.getByRole("button", { name: "Summary" }));
    expect(await thread("Nice")).toBeInTheDocument();
  });

  it("gk keeps check's finding on the hunk, and the strip tells of it before that", async () => {
    await opened({}, [{ text: "check: soft: Rename it", location: on(LOGIN, 2), quote: "two", at: HEAD }]);
    expect(said()[0]).toBe("not looked at, 1 open comment");
    await userEvent.keyboard("gk");
    await waitFor(() => expect(said()[0]).toBe("commented, 1 open comment"));
  });

  it("with nothing changed says so", async () => {
    await opened({ codeReviews: { [TICKET]: [] } });
    expect(await screen.findByText("Nothing changed between these commits.")).toBeInTheDocument();
    await userEvent.keyboard("asjk]c[[cue]f");
    expect(screen.getByText("Nothing changed between these commits.")).toBeInTheDocument();
    await userEvent.keyboard("1");
    expect(screen.getByText("Nothing changed between these commits.")).toBeInTheDocument();
  });

  it("stays usable with hundreds of hunks", async () => {
    const many = Array.from({ length: 300 }, (_, i): FakeCodeFile => ({ path: `src/f${i}.ts`, base: "a\n", head: "b\n" }));
    await opened({ codeReviews: { [TICKET]: many } });
    expect(squares()).toHaveLength(300);
    // One stop for <tab>, not 300.
    expect(squares().filter((b) => b.tabIndex === 0)).toHaveLength(1);
    await userEvent.keyboard("aa");
    expect(screen.getByTestId("hunk-at")).toHaveTextContent("3 of 300");
  });
});

describe("the summary", () => {
  it("comes after the last hunk, with what became of each and the way back to those skipped", async () => {
    await opened();
    await userEvent.keyboard("asas");
    await userEvent.keyboard("]c");
    expect(counts()).toEqual(["2 fine", "0 with a comment of yours", "2 skipped Go back to them", "1 not looked at Look at it"]);
    await userEvent.keyboard("as");
    expect(counts()[0]).toBe("2 fine");

    // Only those skipped, one after the other.
    await userEvent.click(within(summary()).getByRole("button", { name: "Go back to them" }));
    expect(now()).toBe(ORDER[1]);
    await userEvent.keyboard("a");
    expect(now()).toBe(ORDER[3]);
    await userEvent.keyboard("a");
    expect(counts().slice(0, 3)).toEqual(["4 fine", "0 with a comment of yours", "0 skipped"]);

    await userEvent.keyboard("u");
    expect([now(), said()[3]]).toEqual([ORDER[3], "skipped"]);
    await userEvent.click(screen.getByRole("button", { name: "Summary" }));
    await userEvent.keyboard("[[c");
    expect(now()).toBe(ORDER[3]);
  });

  it("lists your comments of this round, each a way to it", async () => {
    await opened({}, [
      { text: "Why two?", location: on(LOGIN, 2), quote: "two", at: HEAD },
      { text: "Names?" },
      { text: "Done", location: on(LOGIN, 40), quote: "forty", at: HEAD, resolved: true },
      { text: "Answered", location: on(LOGIN, 40), quote: "forty", at: HEAD, replies: [{ by: "claude", text: "It is so" }] },
    ]);
    // The change comes first: what is on all of it waits for the summary.
    expect(screen.queryByRole("article", { name: "Comment: Names?" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Summary" }));
    expect(screen.getByRole("region", { name: "On the whole change" })).toContainElement(await thread("Names?"));
    const mine = within(within(summary()).getByRole("list", { name: "Your comments" })).getAllByRole("button");
    expect(mine.map((b) => b.textContent?.replace(/\s+/g, " ").trim())).toEqual(["src/login.ts, line 2 Why two?", "The whole change Names?"]);
    await userEvent.click(mine[0]);
    expect([now(), inHand()]).toEqual([ORDER[0], "two"]);
  });

  it("Approve there is the one of the header: it asks over open comments, whose links stay in Hunks", async () => {
    const backend = await opened({}, [{ text: "Why b?", location: on("README.md", 1), quote: "b", at: HEAD }]);
    await userEvent.click(screen.getByRole("button", { name: "Summary" }));
    await userEvent.click(within(summary()).getByRole("button", { name: /^Approve/ }));
    await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: /Why b\?/ }));
    expect([now(), inHand()]).toEqual([ORDER[4], "b"]);

    await userEvent.keyboard("]c");
    await userEvent.click(within(summary()).getByRole("button", { name: /^Approve/ }));
    await userEvent.keyboard("y");
    await waitFor(() => expect(screen.queryByRole("region", { name: "Code review" })).toBeNull());
    expect(backend.of("approve_code_review").map((c) => c.args.seen)).toEqual([{ range: { base: BASE, head: HEAD }, comments: ["1:c1"] }]);
  });

  it("Request changes there sends the comments back to the agent", async () => {
    const backend = await opened({}, [{ text: "Why b?", location: on("README.md", 1), quote: "b", at: HEAD }]);
    await userEvent.click(screen.getByRole("button", { name: "Summary" }));
    await userEvent.click(within(summary()).getByRole("button", { name: /^Request changes \(1\)/ }));
    await userEvent.click(await screen.findByRole("button", { name: /^Send/ }));
    await waitFor(() => expect(backend.of("request_code_changes")).toHaveLength(1));
    await waitFor(() => expect(screen.queryByRole("region", { name: "Code review" })).toBeNull());
  });
});

describe("what is shown, in Hunks", () => {
  it("is since the last review or the whole change, which know the same hunks", async () => {
    const fresh: FakeCodeFile[] = [{ path: LOGIN, base: login({ 2: "two\n" }), head: login(NOW) }];
    await opened({ codeRounds: { [TICKET]: { since: LAST, files: fresh } } });
    expect(squares()).toHaveLength(1);
    expect(now()).toBe(ORDER[1]);
    await userEvent.keyboard("a");
    await userEvent.keyboard("[[cgw");
    await waitFor(() => expect(squares()).toHaveLength(5));
    expect(now()).toBe(ORDER[1]);
    expect(said()).toEqual(["not looked at", "fine", "not looked at", "not looked at", "not looked at"]);
  });

  it("by commit goes commit by commit, opening the next one past the last hunk", async () => {
    const ONE = "1111111aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    await opened({
      settings: diffSettings({ view: "by-commit", open_in: "hunks" }),
      codeCommits: {
        [TICKET]: [
          { sha: ONE, subject: "TICK-001: two", files: [{ path: "README.md", base: "a\n", head: "b\n" }, { path: LOGIN, base: login({}), head: login({ 2: "two\n" }) }] },
          { sha: HEAD, subject: "TICK-001: forty", files: [{ path: LOGIN, base: login({ 2: "two\n" }), head: login(NOW) }] },
        ],
      },
    });
    await waitFor(() => expect(now()).toBe(ORDER[0]));
    expect(screen.getByRole("region", { name: ORDER[0] })).toHaveTextContent("1111111 TICK-001: two");
    expect(screen.getByRole("button", { name: "1 more commit" })).toBeInTheDocument();
    await userEvent.keyboard("a");
    expect(now()).toBe(ORDER[4]);
    await userEvent.keyboard("a");
    await waitFor(() => expect(now()).toBe(ORDER[1]));
    expect(screen.getByRole("region", { name: ORDER[1] })).toHaveTextContent("TICK-001: forty");
    await userEvent.keyboard("a");
    expect(counts()[0]).toBe("3 fine");

    await userEvent.keyboard("gc");
    await waitFor(() => expect(squares()).toHaveLength(5));
    expect(now()).toBe(ORDER[1]);
    expect(said()).toEqual(["fine", "fine", "not looked at", "not looked at", "fine"]);
  });
});
