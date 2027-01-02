// Comments in a code review: on a line, a file or the whole change, by key
// or button; where each shows; replies and Resolve; the viewed tick. The
// review's own Page is slate-core's (tested in Rust); here `invoke` is faked.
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
const PAGE = "projects/app/plans/2026-12-24-auth/reviews/2026-12-24-tick-001-code.md";
const BASE = "3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c";
const HEAD = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";

const ticket = (head = HEAD) =>
  `---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\nreview_base: ${BASE}\nreview_head: ${head}\n---\n# TICK-001: Login\n`;
const lines = (n: number) => Array.from({ length: n }, (_, i) => `line ${i + 1}\n`);
const LOGIN = lines(40);
const FILES: FakeCodeFile[] = [
  { path: "src/login.ts", base: LOGIN.join(""), head: [LOGIN[0], "line two\n", ...LOGIN.slice(2)].join("") },
  { path: "src/logo.png", no_text: "binary" },
  { path: "src/session.ts", base: "a\nb\n", head: "a\nc\n" },
];

const on = (path: string, line: number | null = null, old = false) => ({ path, line, old });

async function opened(said: { comments?: FakeComment[]; viewed?: string[] } = {}, options: FakeOptions = {}) {
  const backend = fakeBackend(
    {
      "_config.md": "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app | app | on |\n",
      [PLAN]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Auth\n",
      [TICKET]: ticket(),
    },
    { mode: "review", settings: diffSettings(), codeReviews: { [TICKET]: FILES }, codeComments: { [TICKET]: said }, ...options },
  );
  render(App);
  await userEvent.click(await waitFor(() => screen.getByRole("complementary", { name: "Sidebar" }).querySelector<HTMLElement>("[data-kind=code]") ?? Promise.reject(new Error("no Code row"))));
  await screen.findByRole("region", { name: "src/login.ts" });
  return backend;
}

const section = (path: string) => screen.getByRole("region", { name: path });
const edits = (backend: Awaited<ReturnType<typeof opened>>) => backend.of("edit_code_review").map((c) => c.args.edit);
const thread = (text: string) => screen.findByRole("article", { name: `Comment: ${text}` });
/** The line in hand, as it reads. */
const inHand = () => document.querySelector("[data-in-hand] .code-text")?.textContent?.trim();
/** The row a thread or box is under. */
const above = (el: HTMLElement) => el.closest(".code-said")?.previousElementSibling?.querySelector(".code-text")?.textContent?.trim();
const row = (path: string, text: string) =>
  [...section(path).querySelectorAll<HTMLElement>(".code-row")].find((r) => r.querySelector(".code-text")?.textContent?.trim() === text)!;
const list = () => within(screen.getByRole("navigation", { name: "Changed files" }));
const box = (name: string | RegExp) => screen.findByRole("textbox", { name });

describe("the line in hand", () => {
  it("j k and the arrows move it over the gaps and the files; a click takes one", async () => {
    await opened();
    expect(inHand()).toBe("line 2");
    await userEvent.keyboard("j");
    expect(inHand()).toBe("line two");
    await userEvent.keyboard("kk{ArrowUp}{ArrowUp}");
    expect(inHand()).toBe("line 1");
    await userEvent.keyboard("{ArrowDown}jjjj");
    expect(inHand()).toBe("line 5");

    // The rest of the file is a gap, and the next file has no lines.
    await userEvent.keyboard("j");
    expect(inHand()).toBe("a");
    expect(screen.getByTestId("status-review")).toHaveTextContent("file 3/3");
    await userEvent.keyboard("jjjj");
    expect(inHand()).toBe("c");

    await userEvent.click(row("src/login.ts", "line 4"));
    expect(inHand()).toBe("line 4");
    await userEvent.keyboard("]c");
    expect(inHand()).toBe("b");
  });
});

describe("commenting", () => {
  it("c comments on the line in hand, ⌘↵ saves it, and it shows under the line", async () => {
    const backend = await opened();
    await userEvent.keyboard("jc");
    const field = await box("Comment on line 2 of src/login.ts");
    expect(field).toHaveFocus();
    expect(above(field)).toBe("line two");

    // The view's keys are typed, not run; a comment may have lines.
    await userEvent.keyboard("Why c?{Enter}vj");
    await fireEvent.keyDown(field, { key: "Enter", metaKey: true });

    expect(above(await thread("Why c?"))).toBe("line two");
    expect((await thread("Why c?")).querySelector(".thread-text")?.textContent).toBe("Why c?\nvj");
    expect(edits(backend)).toEqual([{ kind: "comment", location: on("src/login.ts", 2), quote: "line two", at: HEAD, text: "Why c?\nvj" }]);
    expect(backend.of("agent_run")).toEqual([]);
    expect(screen.queryByRole("textbox", { name: /Comment on/ })).toBeNull();
    expect(list().getByTitle("1 open comment")).toBeInTheDocument();
    // The keys are the view's again.
    await userEvent.keyboard("j");
    expect(inHand()).toBe("line 3");
  });

  it("the gutter button comments on the line under the mouse; a removed line is counted in the old file", async () => {
    const backend = await opened();
    await userEvent.hover(row("src/session.ts", "b"));
    await userEvent.click(within(row("src/session.ts", "b")).getByRole("button", { name: "Comment on this line" }));
    await userEvent.type(await box("Comment on removed line 2 of src/session.ts"), "Why not b?");
    await userEvent.click(screen.getByRole("button", { name: /^Comment ⌘/ }));

    expect(above(await thread("Why not b?"))).toBe("b");
    expect(edits(backend)).toEqual([{ kind: "comment", location: on("src/session.ts", 2, true), quote: "b", at: BASE, text: "Why not b?" }]);
  });

  it("a whole file is commented on from its header, by C, or by c when it shows no lines", async () => {
    const backend = await opened();
    await userEvent.keyboard("C");
    await userEvent.type(await box("Comment on src/login.ts"), "Two files?");
    await userEvent.click(screen.getByRole("button", { name: /^Comment ⌘/ }));
    expect(section("src/login.ts")).toContainElement(await thread("Two files?"));
    expect((await thread("Two files?")).closest(".code-said")).toBeNull();

    await userEvent.keyboard("]fc");
    await userEvent.type(await box("Comment on src/logo.png"), "Too big");
    await userEvent.click(screen.getByRole("button", { name: /^Comment ⌘/ }));
    expect(section("src/logo.png")).toContainElement(await thread("Too big"));

    await userEvent.click(within(section("src/session.ts")).getByRole("button", { name: "Comment" }));
    expect(section("src/session.ts")).toContainElement(await box("Comment on src/session.ts"));
    expect(edits(backend)).toEqual([
      { kind: "comment", location: on("src/login.ts"), quote: null, at: HEAD, text: "Two files?" },
      { kind: "comment", location: on("src/logo.png"), quote: null, at: HEAD, text: "Too big" },
    ]);
  });

  it("the whole change is commented on from the header", async () => {
    const backend = await opened();
    await userEvent.click(screen.getByTitle("Comment on the whole change"));
    await userEvent.type(await box("Comment on the whole change"), "Nice");
    await userEvent.click(screen.getByRole("button", { name: /^Comment ⌘/ }));
    expect(screen.getByRole("region", { name: "On the whole change" })).toContainElement(await thread("Nice"));
    expect(edits(backend)).toEqual([{ kind: "comment", location: null, quote: null, at: HEAD, text: "Nice" }]);
  });

  it("<esc> closes an empty box, and keeps what was typed in another", async () => {
    await opened();
    await userEvent.keyboard("c{Escape}");
    expect(screen.queryByRole("textbox", { name: /Comment on/ })).toBeNull();
    expect(screen.queryByText(/isn't saved yet/)).toBeNull();
    // Still in the code review.
    expect(section("src/login.ts")).toBeInTheDocument();

    await userEvent.keyboard("cHalf a th{Escape}");
    expect(await screen.findByText(/isn't saved yet/)).toBeInTheDocument();
    await userEvent.keyboard("jc");
    expect(await box("Comment on line 2 of src/login.ts")).toHaveValue("");
    await userEvent.keyboard("{Escape}kc");
    expect(await box("Comment on removed line 2 of src/login.ts")).toHaveValue("Half a th");
  });

  it("a comment that can't be saved stays in its box", async () => {
    const backend = await opened();
    backend.fail("edit_code_review", "the disk is full");
    await userEvent.keyboard("cMine");
    await userEvent.click(screen.getByRole("button", { name: /^Comment ⌘/ }));
    expect(await screen.findByText("the disk is full")).toBeInTheDocument();
    expect(await box(/Comment on/)).toHaveValue("Mine");
    await waitFor(() => expect(screen.getByRole("textbox", { name: /Comment on/ })).toHaveFocus());

    backend.fail("edit_code_review", null);
    await userEvent.click(screen.getByRole("button", { name: /^Comment ⌘/ }));
    expect(await thread("Mine")).toBeInTheDocument();
  });
});

describe("a nit", () => {
  const nit = () => screen.getByRole("button", { name: /^Nit/ });

  it("is the box's button or ⌘I, which write NBD: first and take it off, the cursor staying", async () => {
    const backend = await opened();
    await userEvent.keyboard("jcShorter?");
    const field = (await box(/Comment on line 2/)) as HTMLTextAreaElement;
    field.setSelectionRange(3, 3);
    await userEvent.click(nit());
    expect(field).toHaveValue("NBD: Shorter?");
    expect(nit()).toHaveAttribute("aria-pressed", "true");
    expect(field).toHaveFocus();
    expect(field.selectionStart).toBe(8);

    await fireEvent.keyDown(field, { key: "i", metaKey: true });
    expect(field).toHaveValue("Shorter?");
    expect(nit()).toHaveAttribute("aria-pressed", "false");
    await fireEvent.keyDown(field, { key: "i", metaKey: true });
    await userEvent.click(screen.getByRole("button", { name: /^Comment ⌘/ }));

    const said = await thread("Shorter?");
    expect(said).toHaveTextContent(/^you nit Shorter\?/);
    expect(said).not.toHaveTextContent("NBD");
    expect(said).toHaveClass("nit");
    expect(edits(backend)).toEqual([{ kind: "comment", location: on("src/login.ts", 2), quote: "line two", at: HEAD, text: "NBD: Shorter?" }]);
    expect(list().getByTitle("1 open comment, 1 a nit")).not.toHaveClass("blocking");
  });

  it("is also one with NBD: typed, in any case, which is never written twice", async () => {
    await opened();
    await userEvent.keyboard("cnbd: ");
    const field = await box(/Comment on/);
    expect(nit()).toHaveAttribute("aria-pressed", "true");
    // It says nothing yet.
    expect(screen.getByRole("button", { name: /^Comment ⌘/ })).toBeDisabled();
    await userEvent.type(field, "in there");
    await userEvent.click(nit());
    expect(field).toHaveValue("in there");
  });

  it("counts among a file's open comments, which stand out when one blocks", async () => {
    await opened({
      comments: [
        { text: "NBD: one", location: on("src/login.ts") },
        { text: "Two", location: on("src/login.ts") },
        { text: "Three", location: on("src/login.ts"), resolved: true },
      ],
    });
    expect(list().getByTitle("2 open comments, 1 a nit")).toHaveClass("blocking");
    await userEvent.click(within(await thread("Two")).getByRole("button", { name: "Reply" }));
    await box("Reply");
    expect(screen.queryByRole("button", { name: /^Nit/ })).toBeNull();
  });
});

describe("threads", () => {
  const ASKED: FakeComment = {
    text: "Why?",
    location: on("src/login.ts", 2),
    quote: "line two",
    at: HEAD,
    replies: [{ by: "claude", text: "Because <b>two</b>." }],
  };

  it("say who wrote what, as text, and take a reply", async () => {
    const backend = await opened({ comments: [ASKED] });
    const asked = await thread("Why?");
    expect([...asked.querySelectorAll(".thread-said")].map((s) => s.textContent?.replace(/\s+/g, " ").trim())).toEqual(["you Why?", "claude Because <b>two</b>."]);
    expect(asked.querySelector("b")).toBeNull();

    await userEvent.click(within(asked).getByRole("button", { name: "Reply" }));
    await userEvent.type(await box("Reply"), "Fair.");
    await userEvent.click(within(asked).getByRole("button", { name: /^Reply/ }));
    await waitFor(() => expect(asked.querySelectorAll(".thread-said")).toHaveLength(3));
    expect(edits(backend)).toEqual([{ kind: "reply", id: "1:c1", text: "Fair." }]);
  });

  it("are resolved, which folds them to a line and takes them off the count, and opened again", async () => {
    const backend = await opened({ comments: [ASKED] });
    await userEvent.click(within(await thread("Why?")).getByRole("button", { name: "Resolve" }));
    await waitFor(() => expect(screen.getByRole("article")).toHaveTextContent("Resolved: Why?"));
    expect(screen.getByRole("article")).not.toHaveTextContent("Because");
    expect(list().queryByTitle(/open comment/)).toBeNull();

    await userEvent.click(within(await thread("Why?")).getByRole("button", { name: "Show" }));
    await userEvent.click(within(await thread("Why?")).getByRole("button", { name: "Reopen" }));
    expect(await within(await thread("Why?")).findByRole("button", { name: "Resolve" })).toBeInTheDocument();
    expect(edits(backend)).toEqual([
      { kind: "resolve", id: "1:c1", resolved: true },
      { kind: "resolve", id: "1:c1", resolved: false },
    ]);
  });

  it("always show somewhere: in a gap, in the file's header, or above the files", async () => {
    await opened({
      comments: [
        { text: "In a gap", location: on("src/login.ts", 20), quote: "line 20", at: "f".repeat(40) },
        { text: "Says something else now", location: on("src/login.ts", 21), quote: "line twenty-one", at: "f".repeat(40) },
        { text: "Past the end", location: on("src/login.ts", 99), at: HEAD },
        { text: "By hand", location: on("src/session.ts", 2) },
        { text: "Another file", location: on("src/other.ts", 3), quote: "x = 1" },
        { text: "All of it" },
      ],
    });
    expect(above(await thread("In a gap"))).toBe("line 20");
    expect(within(section("src/login.ts")).getByRole("button", { name: "Show 11 unchanged lines" })).toBeInTheDocument();
    for (const text of ["Says something else now", "Past the end"]) {
      expect(section("src/login.ts")).toContainElement(await thread(text));
      expect((await thread(text)).closest(".code-said")).toBeNull();
    }
    expect(await thread("Says something else now")).toHaveTextContent("line 21 outdated line twenty-one");
    expect(above(await thread("By hand"))).toBe("c");
    const change = screen.getByRole("region", { name: "On the whole change" });
    expect(change).toContainElement(await thread("Another file"));
    expect(await thread("Another file")).toHaveTextContent("src/other.ts, line 3 x = 1");
    expect(change).toContainElement(await thread("All of it"));
  });

  it("an agent's reply shows at once, leaving the place, the line and the draft being typed", async () => {
    const backend = await opened({ comments: [ASKED] });
    await userEvent.keyboard("jjcHalf");
    const scroller = screen.getByTestId("code-files");
    scroller.scrollTop = 120;

    backend.codePages[TICKET].comments[0].replies.push({ by: "claude", text: "Done." });
    backend.codePages[TICKET].comments[0].id = "4:c1";
    await backend.outside({ [PAGE]: "---\ntype: code-review\n---\n" });

    expect(await screen.findByText("Done.")).toBeInTheDocument();
    expect(scroller.scrollTop).toBe(120);
    expect(inHand()).toBe("line 3");
    expect(await box(/Comment on line 3/)).toHaveValue("Half");
    expect(await box(/Comment on line 3/)).toHaveFocus();
    expect(backend.of("code_review")).toHaveLength(1);
  });

  it("a draft stays when the build moves the commits", async () => {
    const backend = await opened();
    await userEvent.keyboard("jcHalf");
    await backend.outside({ [TICKET]: ticket("b".repeat(40)) });
    await waitFor(() => expect(screen.getByTestId("code-range")).toHaveTextContent("..bbbbbbb"));
    expect(await box(/Comment on line 2/)).toHaveValue("Half");
  });
});

describe("another code review", () => {
  const OTHER = TICKET.replace("001-login", "002-logout");
  const other = ticket().replace("TICK-001", "TICK-002").replace("TICK-001: Login", "TICK-002: Logout");

  it("doesn't get the comment being written on the one before, which is kept", async () => {
    const backend = await opened({}, { codeReviews: { [TICKET]: FILES, [OTHER]: FILES } });
    await backend.outside({ [OTHER]: other });
    await userEvent.click(screen.getByTitle("Comment on the whole change"));
    await userEvent.type(await box("Comment on the whole change"), "On the login");
    const rows = () => [...screen.getByRole("complementary", { name: "Sidebar" }).querySelectorAll<HTMLElement>("[data-kind=code]")];
    await waitFor(() => expect(rows()).toHaveLength(2));
    await userEvent.click(rows()[1]);
    await waitFor(() => expect(backend.of("code_review").at(-1)!.args.path).toBe(OTHER));
    await screen.findByRole("region", { name: "src/login.ts" });
    expect(screen.queryByRole("textbox", { name: "Comment on the whole change" })).toBeNull();
    expect(await screen.findByText(/isn't saved yet/)).toBeInTheDocument();

    await userEvent.click(rows()[0]);
    await waitFor(() => expect(backend.of("code_review").at(-1)!.args.path).toBe(TICKET));
    await screen.findByRole("region", { name: "src/login.ts" });
    await userEvent.click(screen.getByTitle("Comment on the whole change"));
    expect(await box("Comment on the whole change")).toHaveValue("On the login");
  });
});

describe("the viewed tick", () => {
  it("v ticks the file in hand, which folds it; the list and the header tick too", async () => {
    const backend = await opened();
    await userEvent.keyboard("v");
    await waitFor(() => expect(section("src/login.ts")).toHaveTextContent("Viewed: 2 changed lines."));
    expect(list().getByRole("checkbox", { name: "Viewed: src/login.ts" })).toBeChecked();
    expect(list().getByText(/1 viewed/)).toBeInTheDocument();
    await userEvent.keyboard("v");
    await waitFor(() => expect(row("src/login.ts", "line two")).toBeDefined());

    await userEvent.click(list().getByRole("checkbox", { name: "Viewed: src/session.ts" }));
    await waitFor(() => expect(within(section("src/session.ts")).getByRole("checkbox")).toBeChecked());
    await userEvent.click(within(section("src/session.ts")).getByRole("checkbox"));
    await waitFor(() => expect(row("src/session.ts", "c")).toBeDefined());
    expect(edits(backend)).toEqual([
      { kind: "viewed", path: "src/login.ts", viewed: true, at: HEAD },
      { kind: "viewed", path: "src/login.ts", viewed: false, at: HEAD },
      { kind: "viewed", path: "src/session.ts", viewed: true, at: HEAD },
      { kind: "viewed", path: "src/session.ts", viewed: false, at: HEAD },
    ]);
  });

  it("is there when the review opens again, and can still be read", async () => {
    await opened({ viewed: ["src/login.ts"] });
    expect(section("src/login.ts").querySelector(".code-row")).toBeNull();
    await userEvent.click(within(section("src/login.ts")).getByRole("button", { name: "Show" }));
    expect(row("src/login.ts", "line two")).toBeDefined();
    expect(list().getByRole("checkbox", { name: "Viewed: src/login.ts" })).toBeChecked();
  });
});
