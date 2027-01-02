// Approving a code review: straight through, or after the open comments
// that hold it up were listed; what is refused, and what shows after. What
// blocks is slate-core's to say (tested in Rust); here `invoke` is faked.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { type FakeComment, type FakeOptions, diffSettings, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PLAN = "projects/app/plans/2026-12-24-auth/plan.md";
const TICKET = "projects/app/plans/2026-12-24-auth/tickets/TICK-001-login.md";
const BASE = "3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c";
const HEAD = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";
const RANGE = { base: BASE, head: HEAD };

const ticket = (head = HEAD) =>
  `---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\nreview_base: ${BASE}\nreview_head: ${head}\n---\n# TICK-001: Login\n`;
const line = (n: number) => ({ path: "src/login.ts", line: n, old: false });
const WHY: FakeComment = { text: "Why two?\nOne will do.", location: line(2), quote: "two", at: HEAD };
const NAMES: FakeComment = { text: "Are the names final?" };
const NIT: FakeComment = { text: "NBD: shorter?", location: line(1), quote: "one", at: HEAD };

async function opened(comments: FakeComment[] = [], options: FakeOptions = {}) {
  const backend = fakeBackend(
    {
      "_config.md": "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app | app | on |\n",
      [PLAN]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Auth\n",
      [TICKET]: ticket(),
    },
    {
      mode: "review",
      settings: diffSettings(),
      codeReviews: { [TICKET]: [{ path: "src/login.ts", base: "one\n", head: "one\ntwo\n" }] },
      codeComments: { [TICKET]: { comments } },
      ...options,
    },
  );
  render(App);
  await userEvent.click(await waitFor(() => row() ?? Promise.reject(new Error("no Code row"))));
  await screen.findByRole("region", { name: "src/login.ts" });
  return backend;
}

const row = () => screen.getByRole("complementary", { name: "Sidebar" }).querySelector<HTMLElement>("[data-kind=code]");
const view = () => screen.queryByRole("region", { name: "Code review" });
const button = () => screen.getByRole("button", { name: /^Approve gA/ });
const question = () => screen.findByRole("alertdialog", { name: /^Approve with/ });
const sent = (backend: Awaited<ReturnType<typeof opened>>) => backend.of("approve_code_review").map((c) => c.args);

describe("Approve", () => {
  it("with nothing open but nits, goes straight through: Done, off REVIEW's list, back to the Pages", async () => {
    const backend = await opened([NIT, { ...WHY, resolved: true }]);
    await userEvent.click(button());

    await waitFor(() => expect(view()).toBeNull());
    expect(sent(backend)).toEqual([{ space: "notes", path: TICKET, seen: { range: RANGE, comments: [] } }]);
    expect(backend.pages[TICKET]).toContain("status: done\n");
    expect(screen.getByText("TICK-001: Login: approved, and moved to Done")).toBeInTheDocument();
    await waitFor(() => expect(row()).toBeNull());
    expect(screen.queryByText(/isn't waiting for a code review any more/)).toBeNull();
  });

  it("lists the open comments first; gA then y approves over them", async () => {
    const backend = await opened([WHY, NIT, NAMES]);
    await userEvent.keyboard("gA");

    const asked = await question();
    expect(asked).toHaveAccessibleName("Approve with 2 open comments?");
    expect(asked).toHaveFocus();
    const items = within(within(asked).getByRole("list", { name: "Open comments" })).getAllByRole("button");
    expect(items.map((b) => b.textContent?.replace(/\s+/g, " ").trim())).toEqual(["src/login.ts, line 2 Why two?", "The whole change Are the names final?"]);
    // The code review's keys wait.
    await userEvent.keyboard("vc");
    expect(backend.of("edit_code_review")).toEqual([]);
    expect(sent(backend)).toEqual([]);

    await userEvent.keyboard("y");
    await waitFor(() => expect(view()).toBeNull());
    expect(sent(backend)).toEqual([{ space: "notes", path: TICKET, seen: { range: RANGE, comments: ["1:c1", "3:c3"] } }]);
  });

  it("Cancel, <esc> or a click on a comment approve nothing, and give the keys back", async () => {
    const backend = await opened([WHY], { codeComments: { [TICKET]: { comments: [WHY], viewed: ["src/login.ts"] } } });
    await userEvent.click(button());
    await userEvent.click(within(await question()).getByRole("button", { name: /^Cancel/ }));
    expect(screen.queryByRole("alertdialog")).toBeNull();
    await userEvent.keyboard("gA");
    await question();
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(view()).not.toBeNull();

    await userEvent.keyboard("gA");
    await userEvent.click(within(await question()).getByRole("button", { name: /Why two/ }));
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(document.querySelector("[data-in-hand] .code-text")?.textContent?.trim()).toBe("two");
    await userEvent.keyboard("k");
    expect(document.querySelector("[data-in-hand] .code-text")?.textContent?.trim()).toBe("one");
    expect(sent(backend)).toEqual([]);
    expect(backend.pages[TICKET]).toBe(ticket());
  });

  it("refused over a comment that came in meanwhile, it shows that one", async () => {
    const backend = await opened([WHY]);
    backend.codePages[TICKET].comments.push({ id: "9:c9", text: "And this", location: null, quote: null, at: null, resolved: false, replies: [] });
    await userEvent.keyboard("gAy");

    expect(await screen.findByText(/an open comment came in that you hadn't seen/)).toBeInTheDocument();
    expect(await screen.findByRole("article", { name: "Comment: And this" })).toBeInTheDocument();
    expect(backend.pages[TICKET]).toBe(ticket());
    await userEvent.keyboard("gAy");
    await waitFor(() => expect(view()).toBeNull());
  });

  it("refused when the build made new commits, it shows those", async () => {
    const backend = await opened();
    backend.pages[TICKET] = ticket("b".repeat(40));
    await userEvent.keyboard("gA");

    expect(await screen.findByText(/the build has made new commits/)).toBeInTheDocument();
    await waitFor(() => expect(screen.getByTestId("code-range")).toHaveTextContent("..bbbbbbb"));
    expect(backend.pages[TICKET]).toContain("status: awaiting-you");
  });

  it("waits for a comment being written, and for one being saved", async () => {
    const backend = await opened();
    await userEvent.keyboard("cMine");
    await userEvent.click(button());
    expect(await screen.findByText("Save the comment you're writing first, or cancel it")).toBeInTheDocument();
    expect(sent(backend)).toEqual([]);

    await userEvent.click(screen.getByRole("button", { name: /^Comment ⌘/ }));
    await userEvent.click(button());
    expect(await question()).toHaveAccessibleName("Approve with an open comment?");
  });

  it("its own write, seen before the answer came, isn't one that stopped waiting", async () => {
    const backend = await opened();
    backend.hold("approve_code_review");
    await userEvent.keyboard("gA");
    await waitFor(() => expect(button()).toBeDisabled());
    await backend.outside({ [TICKET]: ticket().replace("awaiting-you", "done") });

    await waitFor(() => expect(row()).toBeNull());
    expect(view()).not.toBeNull();
    expect(screen.queryByText(/isn't waiting for a code review any more/)).toBeNull();
  });

  it("its question goes with the review, and isn't there when that opens again", async () => {
    const backend = await opened([WHY]);
    await userEvent.keyboard("gA");
    await question();
    await backend.outside({ [TICKET]: ticket().replace("awaiting-you", "doing") });
    await waitFor(() => expect(view()).toBeNull());
    await backend.outside({ [TICKET]: ticket("b".repeat(40)) });
    await userEvent.click(await waitFor(() => row() ?? Promise.reject(new Error("no Code row"))));
    await screen.findByRole("region", { name: "src/login.ts" });
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("approves the review it was pressed in, not one opened while a comment was being saved", async () => {
    const other = TICKET.replace("001-login", "002-logout");
    const files = [{ path: "src/login.ts", base: "one\n", head: "one\ntwo\n" }];
    const backend = await opened([], { codeReviews: { [TICKET]: files, [other]: files } });
    await backend.outside({ [other]: ticket().replaceAll("TICK-001", "TICK-002") });
    const rows = () => [...screen.getByRole("complementary", { name: "Sidebar" }).querySelectorAll<HTMLElement>("[data-kind=code]")];
    await waitFor(() => expect(rows()).toHaveLength(2));
    const release = backend.hold("edit_code_review");
    await userEvent.keyboard("vgA");
    await userEvent.click(rows()[1]);
    await waitFor(() => expect(backend.of("code_review").at(-1)!.args.path).toBe(other));
    await screen.findByRole("region", { name: "src/login.ts" });
    release();
    await new Promise((done) => setTimeout(done, 50));
    expect(sent(backend)).toEqual([]);
    expect(view()).not.toBeNull();
  });
});
