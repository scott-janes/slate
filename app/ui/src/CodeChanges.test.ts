// Requesting changes to a code review: what the box says it sends, its note,
// and the prompt to paste when no agent was started. What is sent and which
// session goes on is Rust's (tested there); here `invoke` is faked.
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
const ANSWERED: FakeComment = { text: "Why?", replies: [{ by: "claude", text: "Do you mind?" }] };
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
const button = () => screen.getByRole("button", { name: /^Request changes/ });
const box = () => screen.findByRole("dialog", { name: "Request changes" });
const note = () => screen.getByRole("textbox", { name: "Note on the whole change" });
const sent = (backend: Awaited<ReturnType<typeof opened>>) => backend.of("request_code_changes").map((c) => c.args);
const HELD = "The Claude session that built this is still open";

describe("Request changes", () => {
  it("says what it sends, and sends it with the note: to Doing, and back to the Pages", async () => {
    const backend = await opened([WHY, NAMES, NIT, ANSWERED, { ...WHY, resolved: true }]);
    expect(button()).toHaveAccessibleName("Request changes (3) gR");
    await userEvent.click(button());
    expect(await box()).toHaveAccessibleDescription(
      "Sends 2 comments and 1 nit to the agent that built this. It may leave a nit. 1 comment the agent has answered stays open: reply to send it too.",
    );
    expect(note()).toHaveFocus();
    await userEvent.type(note(), "Close to done");
    await userEvent.click(screen.getByRole("button", { name: /^Send/ }));

    await waitFor(() => expect(view()).toBeNull());
    expect(sent(backend)).toEqual([{ space: "notes", path: TICKET, asked: { range: RANGE, note: "Close to done" } }]);
    expect(backend.pages[TICKET]).toContain("status: doing\n");
    expect(screen.getByText("TICK-001: Login: sent to Claude")).toBeInTheDocument();
    await waitFor(() => expect(row()).toBeNull());
    expect(screen.queryByText(/isn't waiting for a code review any more/)).toBeNull();
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("gR opens the box and cmd-enter sends, but not nothing; <esc> keeps the note", async () => {
    const backend = await opened([ANSWERED]);
    await userEvent.keyboard("gR");
    expect(await box()).toHaveAccessibleDescription(/^No open comments to send/);
    expect(screen.getByRole("button", { name: /^Send/ })).toBeDisabled();
    await userEvent.keyboard("{Meta>}{Enter}{/Meta}");
    expect(sent(backend)).toEqual([]);

    await userEvent.keyboard("Shorter gA{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(view()).not.toBeNull();
    await userEvent.keyboard("gR");
    await box();
    expect(note()).toHaveValue("Shorter gA");
    await userEvent.keyboard("{Meta>}{Enter}{/Meta}");
    await waitFor(() => expect(sent(backend)).toHaveLength(1));
  });

  it("with the session still open, the prompt to paste stays until it is closed", async () => {
    const backend = await opened([WHY], { changesHeld: HELD });
    await userEvent.keyboard("gR");
    await box();
    await userEvent.keyboard("{Meta>}{Enter}{/Meta}");

    const dialog = await screen.findByRole("alertdialog", { name: "No agent was started" });
    expect(dialog).toHaveAccessibleDescription(expect.stringContaining(`${HELD}.`));
    await waitFor(() => expect(view()).toBeNull());
    await userEvent.click(dialog.parentElement!);
    await userEvent.click(within(dialog).getByRole("button", { name: "Copy prompt" }));
    await waitFor(() => expect(backend.system.clipboard).toMatch(/^\/sw:build ".*TICK-001-login.md" review ".*tick-001-code.md"$/));
    expect(await screen.findByText("Prompt copied")).toBeInTheDocument();
    expect(dialog).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole("button", { name: /^Close/ }));
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("refused, it keeps the note and shows the new commits", async () => {
    const backend = await opened([WHY]);
    await userEvent.keyboard("gR");
    await box();
    backend.pages[TICKET] = ticket("b".repeat(40));
    await userEvent.keyboard("Shorter{Meta>}{Enter}{/Meta}");

    expect(await screen.findByText(/^not sent: the build has made new commits/)).toBeInTheDocument();
    await waitFor(() => expect(screen.getByTestId("code-range")).toHaveTextContent("..bbbbbbb"));
    expect(backend.pages[TICKET]).toContain("status: awaiting-you");
    await userEvent.keyboard("gR");
    await box();
    expect(note()).toHaveValue("Shorter");
  });

  it("waits for a comment being written", async () => {
    await opened([WHY]);
    await userEvent.keyboard("cMine");
    await userEvent.click(button());
    expect(await screen.findByText("Save the comment you're writing first, or cancel it")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("its box goes with the review, and isn't there when that opens again", async () => {
    const backend = await opened([WHY]);
    await userEvent.keyboard("gR");
    await box();
    await backend.outside({ [TICKET]: ticket().replace("awaiting-you", "done") });
    await waitFor(() => expect(view()).toBeNull());
    await backend.outside({ [TICKET]: ticket("b".repeat(40)) });
    await userEvent.click(await waitFor(() => row() ?? Promise.reject(new Error("no Code row"))));
    await screen.findByRole("region", { name: "src/login.ts" });
    expect(screen.queryByRole("dialog", { name: "Request changes" })).toBeNull();
  });
});
