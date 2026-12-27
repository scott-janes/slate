// WRITE's grill form folds what's answered (TICK-008): an answered question
// is one line ("✓ Qn <title> · accepted" / "· your answer: …"); `l`, <cr>
// or a click opens it up, with Reopen (o) on the opened card; open
// questions stay open and focus moves to the next one; with every question
// answered, everything folds under one bar: "N/N answered · ▶ Send
// answers", or "Sent: the agent is carrying on" while the run for the
// round's plan (or its `page:`) is live.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import type { AgentRun } from "./lib/api";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PLAN = "plans/v1/plan.md";
const ROUND = "plans/v1/grill/round-02.md";
const PAGE_ROUND = "inbox/grill/idea-round-01.md";

const q = (n: number, title: string, done: string | null, suggestion = "yes") =>
  `* [${done === null ? " " : "x"}] **Q${n} — ${title}**\n  * suggestion: ${suggestion}\n  * answer:${done ? ` ${done}` : ""}\n`;
const round = (body: string, front = "") => `---\ntype: grill-round\nstatus: awaiting-you\n${front}---\n# Round\n\n${body}`;

const pages = (roundBody: string): Record<string, string> => ({
  [PLAN]: "---\ntype: plan\nstatus: doing\n---\n# Plan\n",
  [ROUND]: round(roundBody),
  "inbox/idea.md": "---\ntype: plan\nstage: inbox\n---\n# Idea\n",
  [PAGE_ROUND]: round(q(1, "Worth it?", "", "yes") + q(2, "When?", "", "soon"), "page: inbox/idea.md\nskill: triage\n"),
});

const form = () => screen.getByRole("region", { name: "Grill round" });
const question = (id: string) => within(form()).getByRole("article", { name: `Question ${id}` });
const line = (id: string) => question(id).textContent?.replace(/\s+/g, " ").trim();

async function openRound(body: string, path = ROUND) {
  const backend = fakeBackend(pages(body), { page: path });
  render(App);
  await screen.findByRole("region", { name: "Grill round" });
  return backend;
}

const MIXED = q(1, "Card ids?", "") + q(2, "Done dates?", "ISO dates in every place that shows them") + q(3, "Columns?", null);

describe("a grill round folds what's answered", () => {
  it("an answered question is one line: accepted, or the start of your answer", async () => {
    await openRound(MIXED);

    expect(question("Q1")).toHaveAttribute("data-collapsed", "true");
    expect(line("Q1")).toBe("Q1 Card ids? · accepted");
    expect(line("Q2")).toBe("Q2 Done dates? · your answer: ISO dates in every place that shows them");
    expect(question("Q3")).not.toHaveAttribute("data-collapsed");
  });

  it("stays folded when the cursor reaches it; l or <cr> opens it up with Reopen, and moving on folds it again", async () => {
    await openRound(MIXED);
    form().focus();

    await userEvent.keyboard("]q");
    expect(question("Q1")).toHaveAttribute("aria-current", "true");
    expect(question("Q1")).toHaveAttribute("data-collapsed", "true");

    await userEvent.keyboard("l");
    expect(question("Q1")).not.toHaveAttribute("data-collapsed");
    expect(within(question("Q1")).getByRole("button", { name: /Reopen/ })).toBeInTheDocument();

    await userEvent.keyboard("]q");
    expect(question("Q1")).toHaveAttribute("data-collapsed", "true");
    expect(question("Q2")).toHaveAttribute("data-collapsed", "true");
    await userEvent.keyboard("{Enter}");
    expect(question("Q2")).not.toHaveAttribute("data-collapsed");
    expect(within(question("Q2")).getByRole("note")).toHaveTextContent("Answered: ISO dates");
  });

  it("l on an open question changes nothing", async () => {
    await openRound(MIXED);
    form().focus();
    expect(question("Q3")).toHaveAttribute("aria-current", "true");

    await userEvent.keyboard("l");

    expect(question("Q3")).toHaveAttribute("aria-current", "true");
    expect(question("Q3")).not.toHaveAttribute("data-collapsed");
    expect(question("Q1")).toHaveAttribute("data-collapsed", "true");
  });

  it("a click on the line opens it up; Reopen on the opened card reopens it (as o does)", async () => {
    const backend = await openRound(MIXED);

    await userEvent.click(within(question("Q1")).getByRole("button", { name: /Card ids\?/ }));
    expect(question("Q1")).not.toHaveAttribute("data-collapsed");
    await userEvent.click(within(question("Q1")).getByRole("button", { name: /Reopen/ }));

    await waitFor(() => expect(backend.of("reopen_grill").map((c) => c.args.question)).toEqual(["Q1"]));
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Answer Q1" })).toHaveFocus());
  });

  it("after an answer, focus moves to the next open question's box", async () => {
    await openRound(q(1, "A?", null) + q(2, "B?", "") + q(3, "C?", null));

    await userEvent.type(screen.getByRole("textbox", { name: "Answer Q1" }), "first{Enter}");

    await waitFor(() => expect(screen.getByRole("textbox", { name: "Answer Q3" })).toHaveFocus());
    expect(line("Q1")).toBe("Q1 A? · your answer: first");
  });
});

describe("the all-answered bar", () => {
  it("with every question answered, everything folds and the bar offers ▶ Send answers; once sent it says the agent is carrying on", async () => {
    const backend = await openRound(q(1, "A?", "") + q(2, "B?", null));

    await userEvent.click(within(question("Q2")).getByRole("button", { name: "Accept suggestion" }));

    const bar = await within(form()).findByRole("status", { name: "Round answered" });
    expect(bar).toHaveTextContent("2/2 answered");
    expect(question("Q1")).toHaveAttribute("data-collapsed", "true");
    expect(question("Q2")).toHaveAttribute("data-collapsed", "true");
    await userEvent.click(within(bar).getByRole("button", { name: /Send answers/ }));

    await waitFor(() => expect(backend.of("agent_send_answers")).toHaveLength(1));
    await waitFor(() => expect(bar).toHaveTextContent("Sent: the agent is carrying on"));
    expect(within(bar).queryByRole("button", { name: /Send answers/ })).toBeNull();
    // No agent named.
    expect(bar).not.toHaveTextContent(/Claude|OpenCode/);
    form().focus();
    await userEvent.keyboard("{Control>}{Enter}{/Control}");
    expect(await screen.findByRole("alert")).toHaveTextContent("Sent already: the agent is carrying on");
    expect(backend.of("agent_send_answers")).toHaveLength(1);
  });

  it("says the agent is carrying on while a run on the round's page: is live", async () => {
    const backend = await openRound("", PAGE_ROUND);
    const bar = await within(form()).findByRole("status", { name: "Round answered" });
    expect(bar).toHaveTextContent("2/2 answered");

    await userEvent.click(within(bar).getByRole("button", { name: /Send answers/ }));

    await waitFor(() => expect(backend.of("agent_send_answers")).toHaveLength(1));
    await waitFor(() => expect(bar).toHaveTextContent("Sent: the agent is carrying on"));
  });
});

/** A headless run still going; each test says what it is on. */
const liveRun: AgentRun = {
  id: 1,
  space: "notes",
  page: PLAN,
  plan: PLAN,
  agent: "claude",
  mode: "headless",
  command: "claude -p /sw:grill",
  prompt: "/sw:grill",
  session: "u1",
  started: 1000,
  ended: null,
  exit_code: null,
  pages: [],
  running: true,
};

describe("a round opened from the Board or TODAY", () => {
  it("once answered, says the agent is carrying on (no Send answers) while the plan's run is live", async () => {
    const { PLAN: BOARD_PLAN, pages: boardPages, titles } = await import("./Plan.fixture");
    const backend = fakeBackend(boardPages(), { mode: "plan" });
    backend.agentRuns.push({ ...liveRun, page: BOARD_PLAN, plan: BOARD_PLAN });
    render(App);
    await waitFor(() => expect(titles("Awaiting you")).toHaveLength(2));
    await userEvent.keyboard("j{Enter}");
    const split = await screen.findByRole("region", { name: "Grill answers" });
    await waitFor(() => expect(split).toHaveTextContent("Q2"));

    await userEvent.keyboard("{Control>}y{/Control}");
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Answer Q3" })).toHaveFocus());
    await userEvent.keyboard("{Control>}y{/Control}");

    await waitFor(() => expect(within(split).getByRole("status", { name: "Round answered" })).toHaveTextContent("Sent: the agent is carrying on"));
    expect(within(split).queryByRole("button", { name: /Send answers/ })).toBeNull();
    // <c-cr> doesn't send a second time into the live run.
    await userEvent.keyboard("{Control>}{Enter}{/Control}");
    expect(await screen.findByRole("alert")).toHaveTextContent("Sent already: the agent is carrying on");
    expect(backend.of("agent_send_answers")).toEqual([]);
  });

  it("from TODAY, a round about an Inbox page says the agent is carrying on while the run on its page: is live", async () => {
    const backend = fakeBackend(pages(""), { mode: "today" });
    backend.agentRuns.push({ ...liveRun, page: "inbox/idea.md", plan: null });
    render(App);
    // The round about the Inbox page (titled by its heading), not the plan's.
    await userEvent.click(await screen.findByText("Round", { selector: "[data-title]" }));

    const split = await screen.findByRole("region", { name: "Grill answers" });
    await waitFor(() => expect(within(split).getByRole("status", { name: "Round answered" })).toHaveTextContent("Sent: the agent is carrying on"));
  });
});
