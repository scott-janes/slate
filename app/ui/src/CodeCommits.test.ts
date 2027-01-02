// A code review read by commit: the commits of the range shown, each with
// its own files, and the comments in the commit that changed their line.
// Which commits there are, and which one a line belongs to, is slate-core's
// (tested in Rust on real repositories); here `invoke` is faked.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { type FakeCodeCommit, type FakeCodeFile, type FakeComment, type FakeOptions, diffSettings, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PLAN = "projects/app/plans/2026-12-24-auth/plan.md";
const TICKET = "projects/app/plans/2026-12-24-auth/tickets/TICK-001-login.md";
const BASE = "3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c";
const ONE = "1111111aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const TWO = "2222222bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const MERGE = "3333333ccccccccccccccccccccccccccccccccc";
const HEAD = "4444444ddddddddddddddddddddddddddddddddd";

const lines = Array.from({ length: 30 }, (_, i) => `line ${i + 1}\n`);
/** `lines` with some of them (by number) another text. */
const login = (more: Record<number, string>) => lines.map((l, i) => more[i + 1] ?? l).join("");
const V1 = login({ 2: "two\n" });
const V2 = login({ 1: "top\nline 1\n", 2: "two\n", 20: "twenty\n" });
const V3 = login({ 1: "top\nline 1\n", 2: "two\n", 20: "twenty\n", 28: "last\n" });
const LOGIN = "src/login.ts";
const COMMITS: FakeCodeCommit[] = [
  { sha: ONE, subject: "TICK-001: two", files: [{ path: "src/api.ts", base: "a\n", head: "b\n" }, { path: LOGIN, base: login({}), head: V1 }] },
  { sha: TWO, subject: "TICK-001: <b>twenty</b>", files: [{ path: LOGIN, base: V1, head: V2 }] },
  { sha: MERGE, subject: "Merge main", merge: true },
  { sha: HEAD, subject: "TICK-001: last", files: [{ path: LOGIN, base: V2, head: V3 }] },
];
const WHOLE: FakeCodeFile[] = [
  { path: "src/api.ts", base: "a\n", head: "b\n" },
  { path: LOGIN, base: login({}), head: V3 },
];

const on = (path: string, line: number | null = null, old = false) => ({ path, line, old });
const ON_TWENTY: FakeComment = { text: "Why twenty?", location: on(LOGIN, 21), quote: "twenty", at: HEAD };

async function opened(comments: FakeComment[] = [], options: FakeOptions = {}) {
  const backend = fakeBackend(
    {
      "_config.md": "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app | app | on |\n",
      [PLAN]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Auth\n",
      [TICKET]: `---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\nreview_base: ${BASE}\nreview_head: ${HEAD}\n---\n# TICK-001: Login\n`,
    },
    { mode: "review", settings: diffSettings(), codeReviews: { [TICKET]: WHOLE }, codeCommits: { [TICKET]: COMMITS }, codeComments: { [TICKET]: { comments } }, ...options },
  );
  render(App);
  await userEvent.click(await waitFor(() => screen.getByRole("complementary", { name: "Sidebar" }).querySelector<HTMLElement>("[data-kind=code]") ?? Promise.reject(new Error("no Code row"))));
  await screen.findByTestId("code-range");
  return backend;
}
async function byCommit(comments: FakeComment[] = [], options: FakeOptions = {}) {
  const backend = await opened(comments, options);
  await userEvent.keyboard("gc");
  await waitFor(() => expect(commitInHand()).toBeTruthy());
  return backend;
}

const split = (name: string) => within(screen.getByRole("group", { name: "Split by" })).getByRole("button", { name });
const commits = () => [...document.querySelectorAll<HTMLElement>("[data-commit]")];
/** `2222222: src/login.ts` for each commit: its files, when they show. */
const shown = () => commits().map((c) => [c.dataset.commit!.slice(0, 7), [...c.querySelectorAll("[data-code-file]")].map((f) => f.getAttribute("aria-label")).join(" ")].filter(Boolean).join(": "));
const inHand = () => document.querySelector("[data-in-hand] .code-text")?.textContent?.trim();
const commitInHand = () => document.querySelector("[data-in-hand]")?.closest<HTMLElement>("[data-commit]")?.dataset.commit?.slice(0, 7);
const thread = (text: string) => screen.findByRole("article", { name: `Comment: ${text}` });
const above = (el: HTMLElement) => {
  let drawn = el.closest(".code-said")?.previousElementSibling;
  while (drawn && !drawn.querySelector(".code-text")) drawn = drawn.previousElementSibling;
  return [...(drawn?.querySelectorAll(".code-text") ?? [])].at(-1)?.textContent?.trim();
};
const commitOf = (el: HTMLElement) => el.closest<HTMLElement>("[data-commit]")?.dataset.commit?.slice(0, 7);

describe("By commit", () => {
  it("lists the commits by button or gc, each opened to its own files, and goes back to the files", async () => {
    const backend = await opened();
    expect(split("By file")).toHaveAttribute("aria-pressed", "true");
    expect(backend.of("code_review_commits")).toHaveLength(0);

    await userEvent.click(split("By commit"));
    await waitFor(() => expect(shown()).toEqual(["1111111: src/api.ts src/login.ts", "2222222", "3333333", "4444444"]));
    expect(split("By commit")).toHaveAttribute("aria-pressed", "true");
    // Only what is looked at is read.
    expect(backend.of("code_review_commit").map((c) => c.args.sha)).toEqual([ONE]);
    // A subject is text, and a merge has nothing to open.
    expect(commits()[1].querySelector(".commit-subject")).toHaveTextContent("TICK-001: <b>twenty</b>");
    expect(within(commits()[2]).queryByRole("button")).toBeNull();
    const list = screen.getByRole("navigation", { name: "Commits" });
    expect(list).toHaveTextContent("4 commits");

    await userEvent.click(within(commits()[1]).getByRole("button"));
    await waitFor(() => expect(shown()[1]).toBe("2222222: src/login.ts"));
    const added = [...commits()[1].querySelectorAll(".code-row.add .code-text")].map((t) => t.textContent);
    expect(added).toEqual(["top", "twenty"]);
    await userEvent.click(within(commits()[0]).getAllByRole("button")[0]);
    expect(shown()).toEqual(["1111111", "2222222: src/login.ts", "3333333", "4444444"]);

    await userEvent.keyboard("gc");
    expect(commits()).toHaveLength(0);
    expect(screen.getByRole("navigation", { name: "Changed files" })).toBeInTheDocument();
  });

  it("is kept in the settings, for the next code review", async () => {
    const backend = await byCommit();
    const saved = () => backend.of("save_settings").map((c) => (c.args.settings as { code_review: unknown }).code_review);
    expect(saved()).toEqual([{ view: "by-commit", open_in: "diff" }]);
    await userEvent.keyboard("gc");
    await waitFor(() => expect(saved()).toEqual([{ view: "by-commit", open_in: "diff" }, { view: "by-file", open_in: "diff" }]));
  });

  it("opens so when that is the setting", async () => {
    const settings = diffSettings({ view: "by-commit" });
    const backend = await opened([], { settings });
    await waitFor(() => expect(shown()[0]).toBe("1111111: src/api.ts src/login.ts"));
    expect(backend.of("save_settings")).toHaveLength(0);
  });

  it("the keys go on from commit to commit, opening the next one and passing a merge", async () => {
    await byCommit();
    expect([commitInHand(), inHand()]).toEqual(["1111111", "a"]);
    await userEvent.keyboard("]c");
    expect([commitInHand(), inHand()]).toEqual(["1111111", "line 2"]);
    await userEvent.keyboard("]c");
    await waitFor(() => expect([commitInHand(), inHand()]).toEqual(["2222222", "top"]));
    await userEvent.keyboard("]f");
    await waitFor(() => expect([commitInHand(), inHand()]).toEqual(["4444444", "line 28"]));
    expect(screen.getByTestId("status-review")).toHaveTextContent("1/1");
    // Nothing after it.
    await userEvent.keyboard("]f");
    expect(commitInHand()).toBe("4444444");

    await userEvent.keyboard("[[f");
    expect([commitInHand(), inHand()]).toEqual(["2222222", "top"]);
    await userEvent.keyboard("k");
    expect(commitInHand()).toBe("1111111");
  });

  it("going back opens the commit before, and what was in hand stays so", async () => {
    await opened();
    await userEvent.keyboard("]c]c]c]c");
    expect(inHand()).toBe("line 28");
    await userEvent.keyboard("gc");
    // The line's own commit, not the first.
    await waitFor(() => expect([commitInHand(), inHand()]).toEqual(["4444444", "line 28"]));
    expect(shown()).toEqual(["1111111", "2222222", "3333333", "4444444: src/login.ts"]);
    await userEvent.click(within(commits()[0]).getByRole("button"));
    await waitFor(() => expect(shown()[0]).toContain("src/api.ts"));
    expect([commitInHand(), inHand()]).toEqual(["4444444", "line 28"]);
    await userEvent.keyboard("[[c");
    await waitFor(() => expect([commitInHand(), inHand()]).toEqual(["2222222", "line 20"]));

    await userEvent.keyboard("j");
    expect(inHand()).toBe("twenty");
    await userEvent.keyboard("gc");
    await waitFor(() => expect(commits()).toHaveLength(0));
    expect(inHand()).toBe("twenty");
  });

  it("follows the range shown", async () => {
    const backend = await byCommit([], { codeRounds: { [TICKET]: { since: TWO, files: [{ path: LOGIN, base: V2, head: V3 }] } } });
    expect(shown()).toEqual(["3333333", "4444444: src/login.ts"]);
    await userEvent.keyboard("gw");
    await waitFor(() => expect(commits()).toHaveLength(4));
    expect([commitInHand(), inHand()]).toEqual(["4444444", "line 28"]);
    expect(backend.of("code_review_commits").map((c) => c.args.whole)).toEqual([false, true]);
  });

  it("says when the commits can't be read, and tries again", async () => {
    const backend = await opened();
    backend.fail("code_review_commits", "git broke");
    await userEvent.keyboard("gc");
    expect(await screen.findByText("The commits couldn't be read.")).toBeInTheDocument();
    backend.fail("code_review_commits", null);
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(shown()[0]).toContain("src/api.ts"));

    backend.fail("code_review_commit", "git broke again");
    await userEvent.click(within(commits()[1]).getByRole("button"));
    expect(await screen.findByText("git broke again")).toBeInTheDocument();
    expect(within(commits()[1]).getByRole("button")).toHaveAttribute("aria-expanded", "false");
  });

  it("has no viewed ticks: v says where they are", async () => {
    const backend = await byCommit();
    expect(screen.queryByRole("checkbox", { name: /Viewed/ })).toBeNull();
    await userEvent.keyboard("v");
    expect(await screen.findByText(/ticked as viewed in By file/)).toBeInTheDocument();
    expect(backend.of("edit_code_review")).toHaveLength(0);
  });
});

describe("comments by commit", () => {
  it("show under their line in the commit that changed it, which counts them while it is closed", async () => {
    await byCommit([ON_TWENTY, { text: "Why not two?", location: on(LOGIN, 2, true), quote: "line 2", at: BASE }]);
    const removed = await thread("Why not two?");
    expect([commitOf(removed), above(removed)]).toEqual(["1111111", "line 2"]);
    expect(screen.queryByRole("article", { name: "Comment: Why twenty?" })).toBeNull();
    expect(within(commits()[1]).getByTitle("1 open comment")).toHaveTextContent("1");

    await userEvent.click(within(commits()[1]).getByRole("button"));
    const twenty = await thread("Why twenty?");
    expect([commitOf(twenty), above(twenty)]).toEqual(["2222222", "twenty"]);

    await userEvent.keyboard("gc");
    await waitFor(() => expect(commits()).toHaveLength(0));
    expect(above(await thread("Why twenty?"))).toBe("twenty");
    expect(above(await thread("Why not two?"))).toBe("line 2");
  });

  it("on no commit's line are above the commits, as those on the whole change", async () => {
    await byCommit([
      { text: "Why ten?", location: on(LOGIN, 11), quote: "line 10", at: HEAD },
      { text: "All good", location: null },
    ]);
    const ten = await thread("Why ten?");
    expect(commitOf(ten)).toBeUndefined();
    expect(ten).toHaveTextContent("src/login.ts, line 11");
    expect(commitOf(await thread("All good"))).toBeUndefined();
  });

  it("are made on a line as its commit has it, and are at that line by file", async () => {
    const backend = await byCommit();
    await userEvent.keyboard("]f");
    await userEvent.keyboard("]f");
    await waitFor(() => expect(commitInHand()).toBe("2222222"));
    await userEvent.keyboard("]cjc");
    const box = await screen.findByRole("textbox", { name: "Comment on line 21 of src/login.ts in 2222222" });
    await userEvent.type(box, "Why twenty?");
    await userEvent.click(screen.getByRole("button", { name: /^Comment (⌘|Ctrl)/ }));
    const said = await thread("Why twenty?");
    expect([commitOf(said), above(said)]).toEqual(["2222222", "twenty"]);
    expect(backend.of("edit_code_review").at(-1)?.args.edit).toMatchObject({ location: on(LOGIN, 21), quote: "twenty", at: TWO });
    // Where that line is in the whole change is asked for at once.
    expect(backend.of("code_review")).toHaveLength(2);

    await userEvent.keyboard("gc");
    await waitFor(() => expect(commits()).toHaveLength(0));
    expect(above(await thread("Why twenty?"))).toBe("twenty");
  });

  it("a removed line's is counted in the commit before", async () => {
    const backend = await byCommit();
    await userEvent.keyboard("]f]f");
    await waitFor(() => expect(commitInHand()).toBe("2222222"));
    await userEvent.keyboard("]cc");
    await userEvent.type(await screen.findByRole("textbox", { name: "Comment on removed line 20 of src/login.ts in 2222222" }), "Gone?");
    await userEvent.click(screen.getByRole("button", { name: /^Comment (⌘|Ctrl)/ }));
    expect([commitOf(await thread("Gone?")), above(await thread("Gone?"))]).toEqual(["2222222", "line 20"]);
    expect(backend.of("edit_code_review").at(-1)?.args.edit).toMatchObject({ location: on(LOGIN, 20, true), at: ONE });
  });

  it("Approve's list goes to one in a commit that is closed", async () => {
    await byCommit([ON_TWENTY]);
    await userEvent.keyboard("gA");
    const asked = await screen.findByRole("alertdialog");
    await userEvent.click(within(asked).getByRole("button", { name: /Why twenty/ }));
    await waitFor(() => expect([commitInHand(), inHand()]).toEqual(["2222222", "twenty"]));
  });
});
