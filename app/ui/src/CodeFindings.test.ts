// Check's findings in a code review: dimmed until they are kept or
// dismissed, by button or key; what they aren't counted in; and check's
// report under the file list. Which comments are findings, and the edits, are
// slate-core's (tested in Rust); here `invoke` is faked.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { type FakeComment, type FakeOptions, diffSettings, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const FOLDER = "projects/app/plans/2026-12-24-auth";
const TICKET = `${FOLDER}/tickets/TICK-001-login.md`;
const REPORT = `${FOLDER}/reviews/2026-12-24-login.md`;
const HEAD = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";
const line = (path: string, n: number | null) => ({ path, line: n, old: false });
const UNSAID: FakeComment = { text: "check: hard: Nothing says it failed.", location: line("src/login.ts", 2), quote: "two", at: HEAD };
const JOBS: FakeComment = { text: "check: soft: Two jobs in one file.", location: line("src/login.ts", null), at: HEAD };
const NAME: FakeComment = { text: "check: soft: An odd name.", location: line("src/session.ts", 1), quote: "new", at: HEAD };
const MINE: FakeComment = { text: "Why two?", location: line("src/login.ts", 2), quote: "two", at: HEAD };

async function opened(comments: FakeComment[], report: string | null = null, options: FakeOptions = {}) {
  const backend = fakeBackend(
    {
      "_config.md": "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app | app | on |\n",
      [`${FOLDER}/plan.md`]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Auth\n",
      [TICKET]: `---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\nreview_base: ${"3".repeat(40)}\nreview_head: ${HEAD}\n---\n# TICK-001: Login\n`,
      ...(report === null ? {} : { [REPORT]: `---\ntype: review\nticket: TICK-001\n${report}---\n# What check said\n` }),
    },
    {
      mode: "review",
      settings: diffSettings(),
      codeReviews: {
        [TICKET]: [
          { path: "src/login.ts", base: "one\n", head: "one\ntwo\n" },
          { path: "src/session.ts", base: "old\n", head: "new\n" },
        ],
      },
      codeComments: { [TICKET]: { comments } },
      ...options,
    },
  );
  render(App);
  await userEvent.click(await waitFor(() => screen.getByRole("complementary", { name: "Sidebar" }).querySelector<HTMLElement>("[data-kind=code]") ?? Promise.reject(new Error("no Code row"))));
  await screen.findByRole("region", { name: "src/login.ts" });
  return backend;
}

const thread = (text: string) => screen.findByRole("article", { name: `Comment: ${text}` });
const button = (el: HTMLElement, name: string) => within(el).getByRole("button", { name });
const edits = (backend: Awaited<ReturnType<typeof opened>>) => backend.of("edit_code_review").map((c) => c.args.edit);
const list = () => within(screen.getByRole("navigation", { name: "Changed files" }));
const inHand = () => document.querySelector("[data-in-hand] .code-text")?.textContent?.trim();

describe("a finding of check's", () => {
  it("is dimmed under its line, says who and how bad, and counts as no open comment", async () => {
    const backend = await opened([UNSAID, JOBS, MINE]);
    const finding = await thread("Nothing says it failed.");
    expect(finding).toHaveClass("finding");
    expect(finding).toHaveTextContent(/^check hard Nothing says it failed\./);
    expect(finding.closest(".code-said")?.previousElementSibling).toHaveTextContent("two");
    expect(await thread("Two jobs in one file.")).toHaveTextContent(/^check soft/);
    expect(within(finding).queryByRole("button", { name: "Resolve" })).toBeNull();
    expect(await thread("Why two?")).not.toHaveClass("finding");
    expect(within(await thread("Why two?")).queryByRole("button", { name: "Keep" })).toBeNull();

    expect(list().getByTitle("1 open comment")).toBeInTheDocument();
    await userEvent.keyboard("gA");
    expect(await screen.findByRole("alertdialog")).toHaveAccessibleName("Approve with an open comment?");
    expect(backend.of("edit_code_review")).toEqual([]);
  });

  it("holds up no Approve, and alone is nothing to send", async () => {
    const backend = await opened([UNSAID, JOBS]);
    await userEvent.keyboard("gR");
    const box = await screen.findByRole("dialog", { name: "Request changes" });
    expect(box).toHaveTextContent("2 findings of check's aren't sent: keep one to send it.");
    expect(button(box, "Send")).toBeDisabled();
    await userEvent.keyboard("{Escape}gA");
    await waitFor(() => expect(backend.of("approve_code_review").map((c) => c.args.seen)).toMatchObject([{ comments: [] }]));
  });

  it("is the user's once kept, and sent by Request changes", async () => {
    const backend = await opened([UNSAID]);
    await userEvent.click(button(await thread("Nothing says it failed."), "Keep"));

    await waitFor(async () => expect(await thread("Nothing says it failed.")).not.toHaveClass("finding"));
    expect(await thread("Nothing says it failed.")).toHaveTextContent(/^you Nothing says it failed\./);
    expect(list().getByTitle("1 open comment")).toHaveClass("blocking");
    expect(screen.getByRole("button", { name: /^Request changes \(1\)/ })).toBeInTheDocument();
    expect(edits(backend)).toEqual([{ kind: "keep", id: "1:c1" }]);
  });

  it("folds once dismissed, and can be decided again", async () => {
    const backend = await opened([UNSAID]);
    await userEvent.click(button(await thread("Nothing says it failed."), "Dismiss"));

    await waitFor(async () => expect(await thread("Nothing says it failed.")).toHaveTextContent("Resolved:"));
    expect(edits(backend)).toEqual([{ kind: "dismiss", id: "1:c1" }]);
    await userEvent.click(button(await thread("Nothing says it failed."), "Show"));
    expect(await thread("Nothing says it failed.")).toHaveTextContent("you dismissed");
    await userEvent.click(button(await thread("Nothing says it failed."), "Reopen"));
    await waitFor(async () => expect(button(await thread("Nothing says it failed."), "Keep")).toBeInTheDocument());
  });

  it("is kept by a reply", async () => {
    await opened([UNSAID]);
    await userEvent.click(button(await thread("Nothing says it failed."), "Reply"));
    const field = await screen.findByRole("textbox", { name: "Reply" });
    await userEvent.type(field, "Yes.");
    await fireEvent.keyDown(field, { key: "Enter", metaKey: true });
    await waitFor(async () => expect(await thread("Nothing says it failed.")).not.toHaveClass("finding"));
  });

  it("gk and gx take the one on the line in hand, else the first in the file", async () => {
    const backend = await opened([JOBS, UNSAID, NAME]);
    expect(inHand()).toBe("two");
    await userEvent.keyboard("gk");
    await waitFor(() => expect(edits(backend)).toEqual([{ kind: "keep", id: "2:c2" }]));
    await waitFor(async () => expect(await thread("Nothing says it failed.")).not.toHaveClass("finding"));
    await userEvent.keyboard("gx");
    await waitFor(() => expect(edits(backend)[1]).toEqual({ kind: "dismiss", id: "1:c1" }));
    await waitFor(async () => expect(await thread("Two jobs in one file.")).toHaveTextContent("Resolved:"));

    // The other file's isn't touched from here.
    await userEvent.keyboard("gx");
    expect(await screen.findByText("Check left no finding in this file to keep or dismiss")).toBeInTheDocument();
    expect(edits(backend)).toHaveLength(2);

    // From a line with none the line goes to it. The file's first line in hand is the removed one.
    await userEvent.keyboard("]f");
    expect(inHand()).toBe("old");
    await userEvent.keyboard("gk");
    await waitFor(() => expect(edits(backend)[2]).toEqual({ kind: "keep", id: "3:c3" }));
    expect(inHand()).toBe("new");
  });
});

describe("check's report", () => {
  it("is summed up under the files, with what is left to decide, and opens", async () => {
    await opened([NAME, MINE], "hard: 0\nsoft: 2\n");
    await userEvent.click(screen.getByRole("button", { name: "1 to decide" }));
    expect(inHand()).toBe("new");
    await userEvent.keyboard("gx");
    await waitFor(() => expect(screen.queryByRole("button", { name: /to decide/ })).toBeNull());

    await userEvent.click(screen.getByRole("button", { name: "check: 0 hard, 2 soft" }));
    await waitFor(() => expect(document.querySelector(".cm-content")).toHaveTextContent("What check said"));
  });

  it("is only a link when it counts nothing", async () => {
    await opened([], "status: done\n");
    expect(screen.getByRole("button", { name: "check's report" })).toBeInTheDocument();
  });

  it("shows nothing when there is none", async () => {
    await opened([UNSAID]);
    expect(screen.queryByRole("button", { name: /^check|to decide/ })).toBeNull();
  });
});
