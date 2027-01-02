// Later rounds of a code review: what is new since the last one or the whole
// change, where the comments of earlier rounds show, the viewed ticks, and
// answering and sending it again. What changed, and where a line is now, is
// slate-core's (tested in Rust on real repositories); here `invoke` is faked.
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
const lines = (n: number) => Array.from({ length: n }, (_, i) => `line ${i + 1}\n`);
/** `lines` with some of them (by number) another text. */
const withLines = (of: string[], more: Record<number, string>) => of.map((l, i) => more[i + 1] ?? l).join("");
const LOGIN = lines(40);
const NOW = { 2: "two\n", 30: "thirty\n" };
const WHOLE: FakeCodeFile[] = [
  { path: "src/api.ts", base: "a\n", head: "b\n" },
  { path: "src/login.ts", base: LOGIN.join(""), head: withLines(LOGIN, NOW) },
  { path: "src/session.ts", base: "x\n", head: "x\ny\n" },
];
/** Since the last round only line 30 of login.ts is new. */
const FRESH: FakeCodeFile[] = [{ path: "src/login.ts", base: withLines(LOGIN, { 2: "two\n" }), head: withLines(LOGIN, NOW) }];

const on = (path: string, line: number | null = null, old = false) => ({ path, line, old });

async function opened(said: { comments?: FakeComment[]; viewed?: string[] } = {}, options: FakeOptions = {}, head = HEAD) {
  const backend = fakeBackend(
    {
      "_config.md": "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app | app | on |\n",
      [PLAN]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Auth\n",
      [TICKET]: ticket(head),
    },
    {
      mode: "review",
      settings: diffSettings(),
      codeReviews: { [TICKET]: WHOLE },
      codeRounds: { [TICKET]: { since: LAST, files: FRESH } },
      codeComments: { [TICKET]: said },
      ...options,
    },
  );
  render(App);
  await reopen();
  return backend;
}

const codeRow = () => screen.getByRole("complementary", { name: "Sidebar" }).querySelector<HTMLElement>("[data-kind=code]");
async function reopen() {
  await userEvent.click(await waitFor(() => codeRow() ?? Promise.reject(new Error("no Code row"))));
  await screen.findByTestId("code-range");
}
const range = () => screen.getByTestId("code-range").textContent;
const SINCE = "99aa88b..a1b2c3d";
const ALL = "3f9c2d1..a1b2c3d";
const choice = (name: string) => within(screen.getByRole("group", { name: "What is shown" })).getByRole("button", { name });
const files = () => [...document.querySelectorAll("[data-code-file]")].map((s) => s.getAttribute("aria-label"));
const section = (path: string) => screen.getByRole("region", { name: path });
const thread = (text: string) => screen.findByRole("article", { name: `Comment: ${text}` });
const inHand = () => document.querySelector("[data-in-hand] .code-text")?.textContent?.trim();
const above = (el: HTMLElement) => el.closest(".code-said")?.previousElementSibling?.querySelector(".code-text")?.textContent?.trim();

describe("what is shown", () => {
  it("is what is new since the last review, and the whole change by button or gw, and back", async () => {
    const backend = await opened();
    expect(range()).toBe(SINCE);
    expect(files()).toEqual(["src/login.ts"]);
    expect(choice("Since my last review")).toHaveAttribute("aria-pressed", "true");

    await userEvent.click(choice("Whole"));
    await waitFor(() => expect(range()).toBe(ALL));
    expect(files()).toEqual(["src/api.ts", "src/login.ts", "src/session.ts"]);
    expect(choice("Whole")).toHaveAttribute("aria-pressed", "true");
    // Pressed already: nothing.
    await userEvent.click(choice("Whole"));
    expect(range()).toBe(ALL);

    await userEvent.keyboard("gw");
    await waitFor(() => expect(range()).toBe(SINCE));
    await userEvent.keyboard("gw");
    await waitFor(() => expect(range()).toBe(ALL));
    expect(backend.of("code_review").map((c) => c.args.whole)).toEqual([false, true, false, true]);
  });

  it("is the whole change, with nothing to choose, until a round has passed", async () => {
    const backend = await opened({}, { codeRounds: {} });
    expect(range()).toBe(ALL);
    expect(screen.queryByRole("group", { name: "What is shown" })).toBeNull();
    await userEvent.keyboard("gw");
    expect(backend.of("code_review")).toHaveLength(1);
  });

  it("says why it is the whole change when the last commit reviewed is gone", async () => {
    await opened({}, { codeRounds: { [TICKET]: { lost: LAST } } });
    expect(range()).toBe(ALL);
    expect(screen.getByText(/The commit you last reviewed/)).toHaveTextContent("(99aa88b) isn't in the repo on this computer, so this is the whole change.");
    expect(screen.queryByRole("group", { name: "What is shown" })).toBeNull();
  });

  it("with no file changed since says so, keeps the comments and offers the whole", async () => {
    await opened({ comments: [{ text: "Why?", location: on("src/api.ts", 1), quote: "b", at: LAST, now: { location: on("src/api.ts", 1), state: "here" } }] }, { codeRounds: { [TICKET]: { since: LAST } } });
    expect(screen.getByText("Nothing in the files has changed since your last review.")).toBeInTheDocument();
    expect(await thread("Why?")).toHaveTextContent("src/api.ts, line 1");
    await userEvent.click(screen.getByRole("button", { name: "Show the whole change" }));
    await waitFor(() => expect(above(screen.getByRole("article"))).toBe("b"));
  });

  it("keeps the line in hand, or takes the change nearest to it, and the folds", async () => {
    await opened();
    expect(inHand()).toBe("line 30");
    await userEvent.keyboard("jj");
    expect(inHand()).toBe("line 31");
    await userEvent.keyboard("gw");
    await waitFor(() => expect(range()).toBe(ALL));
    expect(inHand()).toBe("line 31");

    // Line 2 isn't shown in what is new: the change after it is.
    await userEvent.keyboard("[[c[[c");
    expect(inHand()).toBe("line 2");
    await userEvent.click(screen.getByRole("button", { name: "Fold src/api.ts" }));
    await userEvent.keyboard("gw");
    await waitFor(() => expect(range()).toBe(SINCE));
    expect(inHand()).toBe("line 30");
    await userEvent.keyboard("gw");
    await waitFor(() => expect(range()).toBe(ALL));
    expect(screen.getByRole("button", { name: "Show src/api.ts" })).toBeInTheDocument();
  });

  it("keeps the comment being typed, and says which range failed without closing the other", async () => {
    const backend = await opened();
    await userEvent.keyboard("jcHalf");
    await userEvent.click(choice("Whole"));
    await waitFor(() => expect(range()).toBe(ALL));
    const field = await screen.findByRole("textbox", { name: "Comment on line 30 of src/login.ts" });
    expect(field).toHaveValue("Half");
    expect(above(field)).toBe("thirty");

    backend.fail("code_review", "git is gone");
    await userEvent.click(choice("Since my last review"));
    expect(await screen.findByText("git is gone")).toBeInTheDocument();
    expect(range()).toBe(ALL);
    expect(screen.getByRole("textbox", { name: /^Comment on/ })).toHaveValue("Half");
  });

  it("stays the whole change when the build moves the commits", async () => {
    const backend = await opened();
    await userEvent.keyboard("gw");
    await waitFor(() => expect(range()).toBe(ALL));
    await backend.outside({ [TICKET]: ticket("b".repeat(40)) });
    await waitFor(() => expect(range()).toBe("3f9c2d1..bbbbbbb"));
  });

  it("is approved as the whole change", async () => {
    const backend = await opened();
    await userEvent.keyboard("gA");
    await waitFor(() => expect(backend.of("approve_code_review")).toHaveLength(1));
    expect(backend.of("approve_code_review")[0].args.seen).toEqual({ range: { base: BASE, head: HEAD }, comments: [] });
  });
});

describe("comments of earlier rounds", () => {
  it("show at their line's new number, or outdated in the file's header with the line they quoted", async () => {
    await opened({
      comments: [
        { text: "Moved", location: on("src/login.ts", 28), quote: "line 31", at: LAST, now: { location: on("src/login.ts", 31), state: "here" } },
        { text: "Changed", location: on("src/login.ts", 30), quote: "line 30", at: LAST, now: { location: on("src/login.ts", 30), state: "outdated" } },
      ],
    });
    expect(above(await thread("Moved"))).toBe("line 31");
    const changed = await thread("Changed");
    expect(section("src/login.ts")).toContainElement(changed);
    expect(changed.closest(".code-said")).toBeNull();
    expect(changed).toHaveTextContent("line 30 outdated line 30");
  });

  it("on a file that isn't new are above the files, and a removed line says which range has it", async () => {
    await opened({
      comments: [
        { text: "Elsewhere", location: on("src/session.ts", 1), quote: "y", at: LAST, now: { location: on("src/session.ts", 2), state: "here" } },
        { text: "Removed", location: on("src/login.ts", 2, true), quote: "line 2", at: BASE, now: { location: on("src/login.ts", 2, true), state: "elsewhere" } },
      ],
    });
    const change = screen.getByRole("region", { name: "On the whole change" });
    expect(change).toContainElement(await thread("Elsewhere"));
    expect(await thread("Elsewhere")).toHaveTextContent("src/session.ts, line 2 y");
    expect(await thread("Removed")).toHaveTextContent("removed line 2 see Whole line 2");
  });

  it("that are resolved are one line in a file's header, after the open ones, until shown", async () => {
    const gone = (text: string, resolved = true): FakeComment => ({
      text,
      resolved,
      location: on("src/login.ts", 30),
      quote: "line 30",
      at: LAST,
      now: { location: on("src/login.ts", 30), state: "outdated" },
      replies: [{ by: "claude", text: `fixed in ${HEAD}` }],
    });
    await opened({ comments: [gone("One"), gone("Two"), gone("Open", false), gone("Three")] });
    const names = () => within(section("src/login.ts")).getAllByRole("article").map((a) => a.getAttribute("aria-label"));
    expect(names()).toEqual(["Comment: Open"]);
    const group = screen.getByText("3 resolved comments").closest<HTMLElement>(".threads-resolved") ?? screen.getByText(/3 resolved comments/);
    await userEvent.click(within(group).getByRole("button", { name: "Show" }));
    expect(names()).toEqual(["Comment: Open", "Comment: One", "Comment: Two", "Comment: Three"]);
    await userEvent.click(within(group).getByRole("button", { name: "Hide" }));
    expect(names()).toEqual(["Comment: Open"]);
  });
});

describe("the viewed tick in a later round", () => {
  it("is off for a file that changed since, until it is ticked again", async () => {
    const backend = await opened({ viewed: ["src/login.ts", "src/session.ts"] });
    const tick = (path: string) => within(section(path)).getByRole("checkbox", { name: `Viewed: ${path}` });
    expect(tick("src/login.ts")).not.toBeChecked();
    await userEvent.keyboard("gw");
    await waitFor(() => expect(range()).toBe(ALL));
    expect(tick("src/login.ts")).not.toBeChecked();
    expect(tick("src/session.ts")).toBeChecked();

    await userEvent.click(tick("src/login.ts"));
    await waitFor(() => expect(tick("src/login.ts")).toBeChecked());
    expect(backend.of("edit_code_review")[0].args.edit).toEqual({ kind: "viewed", path: "src/login.ts", viewed: true, at: HEAD });
    await userEvent.keyboard("gw");
    await waitFor(() => expect(range()).toBe(SINCE));
    expect(tick("src/login.ts")).toBeChecked();
  });
});

describe("a second round", () => {
  it("opens on what the agent changed; a reply to what it left open is sent again", async () => {
    const backend = await opened(
      { comments: [{ text: "Why two?", location: on("src/login.ts", 2), quote: "two", at: LAST }] },
      { codeRounds: { [TICKET]: { files: FRESH } } },
      LAST,
    );
    expect(range()).toBe("3f9c2d1..99aa88b");
    await userEvent.keyboard("gR");
    await screen.findByRole("dialog", { name: "Request changes" });
    await userEvent.keyboard("{Meta>}{Enter}{/Meta}");
    await waitFor(() => expect(codeRow()).toBeNull());

    // The agent asks back, and hands over a commit.
    const [comment] = backend.codePages[TICKET].comments;
    comment.replies.push({ by: "claude", text: "Would one do?" });
    comment.now = { location: on("src/login.ts", 2), state: "here" };
    await backend.outside({ [TICKET]: ticket() });
    await reopen();
    expect(range()).toBe(SINCE);

    const asked = await thread("Why two?");
    expect(above(asked)).toBe("two");
    expect(screen.getByRole("button", { name: /^Request changes/ })).toHaveAccessibleName("Request changes gR");
    await userEvent.click(within(asked).getByRole("button", { name: "Reply" }));
    const field = await screen.findByRole("textbox", { name: "Reply" });
    await userEvent.type(field, "Yes");
    await fireEvent.keyDown(field, { key: "Enter", metaKey: true });
    await waitFor(() => expect(screen.getByRole("button", { name: /^Request changes/ })).toHaveAccessibleName("Request changes (1) gR"));
    await userEvent.keyboard("gR");
    await screen.findByRole("dialog", { name: "Request changes" });
    await userEvent.keyboard("{Meta>}{Enter}{/Meta}");

    await waitFor(() => expect(backend.of("request_code_changes")).toHaveLength(2));
    // All of the change was read, not only what was new.
    expect(backend.of("request_code_changes")[1].args.asked).toEqual({ range: { base: BASE, head: HEAD }, note: "" });
  });
});
