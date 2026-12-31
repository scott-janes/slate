// Run buttons (TICK-027): everything SPC a a / SPC a s do, with the mouse.
// The WRITE header's split button "Run ▸ <next step>" (labels from the
// core: Copy for Claude's mapping), its menu, Running… with Stop, the
// disabled state when no agent is set up; the Board card's run icon and
// menu; Send answers always offered; a plan's Sessions view (chip, list,
// runs, Resume here / Open in terminal / Make current / Forget / View
// conversation, each a button and a key); the BOARD sidebar's Agents tab;
// WezTerm in Settings → Agents. The runner and the CLIs are faked at
// `invoke` (their logic is tested in Rust).
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import type { AgentRun, AgentSessionInfo } from "./lib/api";
import { selectedTitle } from "./Plan.fixture";
import { fakeBackend } from "./test-fakes";
import { defaultSettings } from "./test-fakes/defaults";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PLAN = "plans/v1/plan.md";
const SPEC = "plans/v1/spec/spec.md";
const TICKET = "plans/v1/tickets/TICK-021-board.md";
const REVIEW = "plans/v1/tickets/TICK-022-review.md";
const ROUND = "plans/v1/grill/round-01.md";

const pages = (): Record<string, string> => ({
  [PLAN]: "---\ntype: plan\nstate: draft\n---\n# Plan v1\n",
  [SPEC]: "---\ntype: spec\nstate: ready\n---\n# Spec\n",
  // Doing, so its own card (a To do ticket is counted on its plan's card).
  [TICKET]: "---\ntype: ticket\nid: TICK-021\nstate: doing\n---\n# Board\n",
  [REVIEW]: "---\ntype: ticket\nid: TICK-022\nstatus: awaiting-you\n---\n# Review me\n",
  [ROUND]:
    "---\ntype: grill-round\nstatus: answered\n---\n# Grill — round 1\n\n* [x] **Q1 — Ids?**\n  * suggestion: slugs\n  * answer: slugs\n",
  "notes/plain.md": "# Plain\n",
});

const run = (id: number, session: string, over: Partial<AgentRun> = {}): AgentRun => ({
  id,
  space: "notes",
  page: PLAN,
  plan: PLAN,
  agent: "claude",
  mode: "headless",
  command: "claude -p --resume s1",
  prompt: '/sw:grill "/Users/me/notes/plans/v1/plan.md"',
  session,
  started: 1000 * id,
  ended: 1000 * id + 60,
  exit_code: 0,
  pages: [ROUND],
  running: false,
  ...over,
});

const now = () => Math.round(Date.now() / 1000);

const sessions = (): Record<string, Omit<AgentSessionInfo, "current">[]> => ({
  [PLAN]: [
    {
      agent: "claude",
      id: "s2",
      started: now() - 900,
      last_active: now() - 720,
      live: false,
      run_count: 1,
      pages: [ROUND],
      runs: [run(3, "s2", { started: now() - 900, ended: now() - 720 })],
      transcript: false,
    },
    {
      agent: "claude",
      id: "s1",
      started: 1000,
      last_active: 2060,
      live: false,
      run_count: 2,
      pages: [ROUND, PLAN],
      runs: [run(2, "s1", { exit_code: 1, pages: [PLAN] }), run(1, "s1")],
      transcript: true,
    },
  ],
});

async function focusEditor() {
  const content = await waitFor(() => {
    const content = document.querySelector(".cm-content");
    if (!content) throw new Error("no editor yet");
    return content as HTMLElement;
  });
  await waitFor(() => expect(EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!.state.doc.length).toBeGreaterThan(0));
  content.focus();
}

async function write(page: string, options: Parameters<typeof fakeBackend>[1] = {}) {
  const backend = fakeBackend(pages(), { page, sessions: sessions(), currentSessions: { [PLAN]: "claude:s2" }, ...options });
  render(App);
  await focusEditor();
  return backend;
}

const docText = () => EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!.state.doc.toString();
const runButton = () => screen.findByRole("button", { name: /^Run ▸/ });

describe("the WRITE header's run button", () => {
  it.each([
    [PLAN, "Run ▸ Grill with Claude"],
    [SPEC, "Run ▸ Make tickets with Claude"],
    [TICKET, "Run ▸ Build TICK-021"],
  ])("labels %s's next step from the core: %s", async (page, label) => {
    const backend = await write(page);

    expect(await runButton()).toHaveAccessibleName(label);
    expect(backend.of("next_step")[0].args).toMatchObject({ space: "notes", path: page });
  });

  it("is hidden when the Page has no next step", async () => {
    const backend = await write("notes/plain.md");
    await waitFor(() => expect(backend.of("next_step")).toHaveLength(1));
    expect(screen.queryByTestId("run-button")).toBeNull();
  });

  it("is hidden on a grill round with open questions, which says to answer them instead", async () => {
    const open = "plans/v1/grill/round-02.md";
    const backend = fakeBackend(
      {
        ...pages(),
        [open]: "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill — round 2\n\n* [ ] **Q1 — A?**\n  * answer:\n* [ ] **Q2 — B?**\n  * answer:\n",
      },
      { page: open, sessions: sessions() },
    );
    render(App);

    expect(await screen.findByTestId("run-waiting")).toHaveTextContent("Answer 2 questions");
    expect(screen.queryByTestId("run-button")).toBeNull();
    expect(backend.of("agent_run")).toEqual([]);
  });

  it("the main part runs the next step with the default agent, as SPC a a does", async () => {
    const backend = await write(PLAN);

    await userEvent.click(await runButton());

    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("agent_run")[0].args).toMatchObject({ space: "notes", path: PLAN, agent: null, mode: null });
  });

  it("▾ opens the menu: Claude Code, OpenCode, T3 Code, Copy for Claude, Open in terminal", async () => {
    const backend = await write(TICKET, { agentPaths: { claude: "/c/claude", opencode: "/c/opencode", t3: "/c/t3" } });
    await runButton();

    await userEvent.click(screen.getByRole("button", { name: "More ways to run" }));
    const menu = screen.getByRole("menu", { name: "Run Build TICK-021" });
    expect(within(menu).getAllByRole("menuitem").map((i) => i.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "Run with Claude Code SPC a a",
      "Run with OpenCode SPC a s",
      "Run with T3 Code SPC a s",
      "Copy for Claude SPC c",
      "Open in terminal",
    ]);

    await userEvent.click(within(menu).getByRole("menuitem", { name: "Run with T3 Code" }));
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("agent_run")[0].args).toMatchObject({ agent: "t3" });

    await userEvent.click(screen.getByRole("button", { name: "More ways to run" }));
    // The menu closed on the pick above: it is a new element now.
    const reopened = screen.getByRole("menu", { name: "Run Build TICK-021" });
    await userEvent.click(within(reopened).getByRole("menuitem", { name: "Run with OpenCode" }));
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(2));
    expect(backend.of("agent_run")[1].args).toMatchObject({ agent: "opencode" });

    await userEvent.click(screen.getByRole("button", { name: "More ways to run" }));
    await userEvent.click(screen.getByRole("menuitem", { name: /Copy for Claude/ }));
    await waitFor(() => expect(backend.system.clipboard).toBe('/sw:build "/Users/me/notes/plans/v1/tickets/TICK-021-board.md"'));

    await userEvent.click(screen.getByRole("button", { name: "More ways to run" }));
    await userEvent.click(screen.getByRole("menuitem", { name: "Open in terminal" }));
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(3));
    expect(backend.of("agent_run")[2].args).toMatchObject({ agent: null, mode: "terminal" });
  });

  it("with T3 Code the menu has no Open in terminal: it has none", async () => {
    const settings = defaultSettings();
    settings.agents = { ...settings.agents!, default: "t3" };
    await write(TICKET, { settings });
    await runButton();

    await userEvent.click(screen.getByRole("button", { name: "More ways to run" }));

    expect(screen.getByRole("menuitem", { name: /Run with T3 Code/ })).toBeInTheDocument();
    expect(screen.queryByRole("menuitem", { name: "Open in terminal" })).toBeNull();
  });

  it("the menu works from the keys: j/k and <cr>, <esc> closes", async () => {
    const backend = await write(PLAN);
    await runButton();
    await userEvent.click(screen.getByRole("button", { name: "More ways to run" }));

    // j moves down: Claude, OpenCode, T3 Code, then Copy for Claude.
    await userEvent.keyboard("jjj{Enter}");

    await waitFor(() => expect(backend.system.clipboard).toContain("/sw:grill"));
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("shows Running… with Stop while a run on its plan is live", async () => {
    const backend = await write(PLAN);
    await userEvent.click(await runButton());

    const split = await screen.findByTestId("run-button");
    const stop = await within(split).findByRole("button", { name: "Stop" });
    expect(split).toHaveTextContent("Running…");
    expect(screen.queryByRole("button", { name: /^Run ▸/ })).toBeNull();
    await userEvent.click(stop);

    await waitFor(() => expect(backend.of("agent_stop")).toHaveLength(1));
    expect(backend.of("agent_stop")[0].args).toMatchObject({ space: "notes", path: PLAN });
    const ended: AgentRun = { ...backend.agentRuns[0], running: false, ended: 1001 };
    await backend.agentEvent({ kind: "run", run: ended });
    expect(await runButton()).toBeInTheDocument();
  });

  it("the palette says the same as the button, with SPC a a's keys; a plan has its Sessions there too", async () => {
    const backend = await write(PLAN);
    await runButton();

    await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");
    const palette = await screen.findByRole("dialog", { name: "Commands" });
    const options = await waitFor(() => within(palette).getAllByRole("option").map((o) => o.textContent ?? ""));
    expect(options.find((o) => o.includes("Run ▸ Grill with Claude"))).toContain("SPC a a");
    await userEvent.click(within(palette).getByRole("option", { name: /Sessions of this plan/ }));

    expect(await screen.findByRole("dialog", { name: "Sessions" })).toBeInTheDocument();
    expect(backend.of("plan_sessions")[0].args).toMatchObject({ path: PLAN });
  });

  it("is disabled with a tooltip when no agent is set up; Copy for Claude still works", async () => {
    const backend = await write(PLAN, { agentPaths: {} });

    const main = await runButton();
    await waitFor(() => expect(main).toBeDisabled());
    expect(main.parentElement).toHaveAttribute("title", "Set up in Settings → Agents");
    await userEvent.click(screen.getByRole("button", { name: "More ways to run" }));
    expect(screen.getByRole("menuitem", { name: "Run with Claude Code" })).toBeDisabled();
    await userEvent.click(screen.getByRole("menuitem", { name: /Copy for Claude/ }));
    await waitFor(() => expect(backend.system.clipboard).toContain("/sw:grill"));
    expect(backend.of("agent_run")).toHaveLength(0);
  });
});

describe("Send answers", () => {
  it("is a visible primary button once every question is answered, though no agent ran from this window", async () => {
    const backend = await write(ROUND);
    const form = await screen.findByTestId("grill-form");

    const send = await within(form).findByRole("button", { name: /Send answers/ });
    expect(send).toHaveClass("btn-primary");
    await userEvent.click(send);

    await waitFor(() => expect(backend.of("agent_send_answers")).toHaveLength(1));
  });

  it("is disabled, saying why, when no agent is set up", async () => {
    await write(ROUND, { agentPaths: {} });
    const form = await screen.findByTestId("grill-form");

    const send = await within(form).findByRole("button", { name: /Send answers/ });
    await waitFor(() => expect(send).toBeDisabled());
    expect(send.parentElement).toHaveAttribute("title", "Set up in Settings → Agents");
  });
});

const cardOf = (title: string) =>
  Array.from(document.querySelectorAll<HTMLElement>("[data-card]")).find((c) => c.querySelector("[data-card-title]")?.textContent?.trim() === title);
const runIconOf = (title: string) => cardOf(title)?.parentElement?.querySelector<HTMLButtonElement>("[data-testid=card-run]") ?? null;

async function board(options: Parameters<typeof fakeBackend>[1] = {}) {
  const backend = fakeBackend(pages(), { mode: "plan", sessions: sessions(), currentSessions: { [PLAN]: "claude:s2" }, ...options });
  render(App);
  await waitFor(() => expect(cardOf("Board")).toBeTruthy());
  return backend;
}

describe("the Board card's run icon", () => {
  it("shows on cards whose next step is an agent's; Awaiting you cards keep their own action", async () => {
    await board();

    expect(runIconOf("Board")).toHaveAccessibleName("Run: Build TICK-021");
    expect(runIconOf("Spec"), "its plan already has tickets: no Make tickets").toBeNull();
    expect(runIconOf("Review me")).toBeNull();
    expect(within(cardOf("Review me")!).getByTestId("action")).toHaveTextContent("Review TICK-022");
    // A draft plan offers its next step beside Review plan; this one has tickets, which outrank its stage.
    expect(runIconOf("Plan v1"), "a draft plan is yours to review, or to run").toHaveAccessibleName("Run: Build");
    expect(within(cardOf("Plan v1")!).getByTestId("action")).toHaveTextContent("Review plan");
  });

  // The held ticket's change, pending in REVIEW.
  const held = () => ({ reviewGate: [TICKET], history: { review: { [TICKET]: { base: "---\ntype: ticket\n---\n", by: "claude" as const, who: "Claude", time: now() - 60 } } } });

  it("a card the review gate holds says Review first, why in its tooltip; a click opens it in REVIEW", async () => {
    const backend = await board(held());

    const review = runIconOf("Board")!;
    expect(review).toHaveAccessibleName("Review first: Board");
    expect(review).toHaveAttribute("title", "Review first: open it in REVIEW and accept it");
    await userEvent.click(review);

    await waitFor(() => expect(backend.of("review_diff").map((c) => c.args.path)).toEqual([TICKET]));
    expect(screen.getByRole("region", { name: "Review" })).toBeInTheDocument();
    expect(backend.of("agent_run")).toHaveLength(0);
  });

  it("a held card is let go once a sync brings its review from another computer", async () => {
    const backend = await board(held());
    expect(runIconOf("Board")).toHaveAccessibleName("Review first: Board");

    // No Page changes on disk: only the lists of reviewed Pages did.
    backend.reviewGate.delete(TICKET);
    await backend.committed();

    await waitFor(() => expect(runIconOf("Board")).toHaveAccessibleName("Run: Build TICK-021"));
  });

  it("R on a held card opens it in REVIEW too", async () => {
    const backend = await board(held());
    // The Board card is the first in Doing, the third column: the first key
    // lands the selection on Awaiting you's first card, then l, l.
    await userEvent.keyboard("jll");
    expect(selectedTitle()).toBe("Board");
    await userEvent.keyboard("R");

    await waitFor(() => expect(backend.of("review_diff").map((c) => c.args.path)).toEqual([TICKET]));
    expect(backend.of("agent_run")).toHaveLength(0);
  });

  it("a held plan's Review first opens the plan's first pending change, not the plan", async () => {
    const backend = await board(held());

    const review = runIconOf("Plan v1")!;
    expect(review).toHaveAccessibleName("Review first: Plan v1");
    await userEvent.click(review);

    await waitFor(() => expect(backend.of("review_diff").map((c) => c.args.path)).toEqual([TICKET]));
  });

  it("a click runs the card's next step with the default agent", async () => {
    const backend = await board();

    await userEvent.click(runIconOf("Board")!);

    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("agent_run")[0].args).toMatchObject({ space: "notes", path: TICKET, agent: null });
  });

  it("is disabled with the tooltip when no agent is set up", async () => {
    await board({ agentPaths: {} });

    await waitFor(() => expect(runIconOf("Board")).toBeDisabled());
    expect(runIconOf("Board")).toHaveAttribute("title", "Set up in Settings → Agents");
  });

  it("the card's menu has Run (r) and its plan's Sessions (S)", async () => {
    const backend = await board();
    const card = cardOf("Board")!;

    await userEvent.pointer({ keys: "[MouseRight]", target: card });
    const menu = await screen.findByRole("menu", { name: "Card menu: Board" });
    expect(within(menu).getByRole("menuitem", { name: /Run: Build/ }).querySelector("[data-accel]")).toHaveTextContent("r");
    // Pipeline and Stack show their Board keys.
    expect(within(menu).getByRole("menuitem", { name: /Pipeline/ }).querySelector("kbd")).toHaveTextContent("i");
    expect(within(menu).getByRole("menuitem", { name: /Stack/ }).querySelector("kbd")).toHaveTextContent("s");
    await userEvent.click(within(menu).getByRole("menuitem", { name: /Sessions…/ }));

    const view = await screen.findByRole("dialog", { name: "Sessions" });
    expect(view).toHaveTextContent("Sessions · Plan v1");
    expect(backend.of("plan_sessions")[0].args).toMatchObject({ path: PLAN });
  });
});

async function openSessions() {
  const backend = await write(PLAN, {
    transcripts: {
      s1: [
        { role: "user", text: '/sw:grill "/s/plan.md"', target: null, at: null },
        { role: "assistant", text: "Writing round 1.", target: null, at: null },
        { role: "tool", text: "mcp__slate__write", target: "plans/v1/grill/round-02.md", at: null },
        { role: "tool", text: "(result)", target: null, at: null },
      ],
    },
  });
  const chip = await screen.findByTestId("session-chip");
  expect(chip).toHaveTextContent("Claude · 3 runs · 12m ago");
  await userEvent.click(chip);
  const view = await screen.findByRole("dialog", { name: "Sessions" });
  await waitFor(() => expect(view.querySelectorAll("[data-session]")).toHaveLength(2));
  return { backend, view };
}

describe("the session chip and agent activity", () => {
  it("says what its latest session is doing instead of how long ago it ran", async () => {
    await write(PLAN, { activity: [{ session: "s2", agent: "claude", space: "notes", page: PLAN, state: "waiting", at: now() - 30 }] });
    const chip = await screen.findByTestId("session-chip");
    await waitFor(() => expect(chip).toHaveTextContent("Claude · 3 runs · waiting"));
    expect(chip).toHaveAttribute("data-state", "waiting");
  });
});

describe("Sessions on a Page outside a plan", () => {
  const IDEA = "inbox/idea.md";

  it("its chip lists the Page's own sessions, and Open in terminal resumes the one picked", async () => {
    const idea = { ...sessions()[PLAN][1], id: "t1", run_count: 1, runs: [run(1, "t1", { page: IDEA, plan: null })] };
    const backend = fakeBackend({ ...pages(), [IDEA]: "# Idea\n" }, { page: IDEA, sessions: { [IDEA]: [idea] }, currentSessions: { [IDEA]: "claude:t1" } });
    render(App);
    await focusEditor();

    const chip = await screen.findByTestId("session-chip");
    expect(chip).toHaveTextContent("Claude · 1 run");
    await userEvent.click(chip);
    const view = await screen.findByRole("dialog", { name: "Sessions" });
    expect(view).toHaveTextContent("Sessions · Idea");
    await waitFor(() => expect(view.querySelectorAll("[data-session]")).toHaveLength(1));
    expect(backend.of("plan_sessions").at(-1)!.args).toMatchObject({ path: IDEA });

    await userEvent.click(within(sessionRow(view, "t1")).getByRole("button", { name: /Open in terminal/ }));
    await waitFor(() => expect(backend.of("agent_open_terminal")).toHaveLength(1));
    expect(backend.of("agent_open_terminal")[0].args).toMatchObject({ path: IDEA, session: "claude:t1" });
  });

  it("a T3 Code session opens in T3 Code: it has no terminal", async () => {
    const mine = { ...sessions()[PLAN][1], agent: "t3" as const, id: "t1", run_count: 1, runs: [run(1, "t1", { page: IDEA, plan: null, agent: "t3" })] };
    const backend = fakeBackend({ ...pages(), [IDEA]: "# Idea\n" }, { page: IDEA, sessions: { [IDEA]: [mine] }, currentSessions: { [IDEA]: "t3:t1" } });
    render(App);
    await userEvent.click(await screen.findByTestId("session-chip"));
    const view = await screen.findByRole("dialog", { name: "Sessions" });
    await waitFor(() => expect(view.querySelectorAll("[data-session]")).toHaveLength(1));

    expect(within(view).queryByRole("button", { name: /Open in terminal/ })).toBeNull();
    await userEvent.click(within(sessionRow(view, "t1")).getByRole("button", { name: /Open in T3 Code/ }));

    await waitFor(() => expect(backend.of("agent_open_terminal")).toHaveLength(1));
    expect(await screen.findByText("Opened in T3 Code")).toBeInTheDocument();
  });
});

describe("a first run on a Page with no uid", () => {
  it("gives the open Page its uid in place, so the next save isn't a conflict", async () => {
    const IDEA = "inbox/idea.md";
    const backend = fakeBackend({ ...pages(), [IDEA]: "# Idea\n" }, { page: IDEA });
    render(App);
    await focusEditor();

    await userEvent.click(await runButton());
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.pages[IDEA]).toBe("---\nuid: fake0001\n---\n# Idea\n");
    await waitFor(() => expect(docText()).toBe("---\nuid: fake0001\n---\n# Idea\n"));
    expect(document.querySelector("[data-toast=error]")).toBeNull();
  });
});

const sessionRow = (view: HTMLElement, id: string) => view.querySelector<HTMLElement>(`[data-session="${id}"]`)!;

describe("a plan's Sessions view", () => {
  it("lists the plan's sessions newest first: agent, id, current, live or ended, runs and Pages", async () => {
    const { view } = await openSessions();

    const ids = Array.from(view.querySelectorAll<HTMLElement>("[data-session]")).map((r) => r.dataset.session);
    expect(ids).toEqual(["s2", "s1"]);
    expect(sessionRow(view, "s2")).toHaveTextContent("current");
    expect(sessionRow(view, "s2")).toHaveTextContent("ended");
    expect(sessionRow(view, "s1")).toHaveTextContent("2 runs · 2 Pages");
    expect(within(sessionRow(view, "s2")).queryByRole("button", { name: /Make current/ })).toBeNull();
    expect(within(sessionRow(view, "s2")).queryByRole("button", { name: /View conversation/ })).toBeNull();
  });

  it("a session expands to its runs: step, command, exit code, Pages (a click opens one)", async () => {
    await openSessions();
    const view = screen.getByRole("dialog", { name: "Sessions" });

    await userEvent.click(within(sessionRow(view, "s1")).getByRole("button", { name: "Show runs" }));
    const runs = within(view).getByRole("list", { name: "Runs of s1" });
    expect(runs.querySelectorAll("[data-run]")).toHaveLength(2);
    expect(runs.querySelector('[data-run="2"]')).toHaveTextContent("grill");
    expect(runs.querySelector('[data-run="2"]')).toHaveTextContent("exit 1");
    expect(runs.querySelector('[data-run="2"]')).toHaveTextContent("claude -p --resume s1");

    await userEvent.click(within(runs).getAllByRole("button", { name: PLAN })[0]);
    expect(screen.queryByRole("dialog", { name: "Sessions" })).toBeNull();
  });

  it("Make current and Open in terminal are buttons", async () => {
    const { backend, view } = await openSessions();

    await userEvent.click(within(sessionRow(view, "s1")).getByRole("button", { name: /Make current/ }));
    await waitFor(() => expect(backend.of("session_make_current")).toHaveLength(1));
    expect(backend.of("session_make_current")[0].args).toMatchObject({ path: PLAN, session: "claude:s1" });
    await waitFor(() => expect(sessionRow(view, "s1")).toHaveTextContent("current"));

    await userEvent.click(within(sessionRow(view, "s1")).getByRole("button", { name: /Open in terminal/ }));
    await waitFor(() => expect(backend.of("agent_open_terminal")).toHaveLength(1));
    expect(backend.of("agent_open_terminal")[0].args).toMatchObject({ path: PLAN, session: "claude:s1" });
  });

  it("Resume here makes the session current and runs the plan's next step in it", async () => {
    const { backend, view } = await openSessions();

    await userEvent.click(within(sessionRow(view, "s1")).getByRole("button", { name: /Resume here/ }));

    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("session_make_current")[0].args).toMatchObject({ session: "claude:s1" });
    expect(backend.of("agent_run")[0].args).toMatchObject({ path: PLAN, agent: "claude" });
    expect(screen.queryByRole("dialog", { name: "Sessions" })).toBeNull();
  });

  it("Forget asks first, then drops the session", async () => {
    const { backend, view } = await openSessions();

    await userEvent.click(within(sessionRow(view, "s1")).getByRole("button", { name: /Forget/ }));
    const confirm = within(sessionRow(view, "s1")).getByRole("group", { name: "Confirm forget" });
    expect(confirm).toHaveTextContent("Forget its 2 runs?");
    await userEvent.click(within(confirm).getByRole("button", { name: /Forget/ }));

    await waitFor(() => expect(backend.of("session_forget")).toHaveLength(1));
    await waitFor(() => expect(view.querySelectorAll("[data-session]")).toHaveLength(1));
  });

  it("View conversation opens the agent's own transcript, read-only; esc goes back", async () => {
    const { view } = await openSessions();

    await userEvent.click(within(sessionRow(view, "s1")).getByRole("button", { name: /View conversation/ }));

    const talk = await within(view).findByRole("region", { name: "Conversation" });
    expect(talk).toHaveTextContent("Writing round 1.");
    // As the live panel shows a call: its name without the MCP prefix, then its target.
    expect(talk).toHaveTextContent("→ slate write plans/v1/grill/round-02.md");
    expect(talk).toHaveTextContent("→ (result)");
    expect(talk.querySelector("textarea, input, [contenteditable]")).toBeNull();
    await userEvent.keyboard("{Escape}");
    expect(within(view).queryByRole("region", { name: "Conversation" })).toBeNull();
    expect(screen.getByRole("dialog", { name: "Sessions" })).toBeInTheDocument();
  });

  it("every action has its key, running the same thing: j, c, t, d y, v, q", async () => {
    const { backend, view } = await openSessions();

    await userEvent.keyboard("j");
    expect(sessionRow(view, "s1")).toHaveAttribute("aria-current", "true");
    await userEvent.keyboard("c");
    await waitFor(() => expect(backend.of("session_make_current")).toHaveLength(1));
    await userEvent.keyboard("t");
    await waitFor(() => expect(backend.of("agent_open_terminal")).toHaveLength(1));
    await userEvent.keyboard("l");
    expect(within(view).getByRole("list", { name: "Runs of s1" })).toBeInTheDocument();
    await userEvent.keyboard("v");
    expect(await within(view).findByRole("region", { name: "Conversation" })).toBeInTheDocument();
    await userEvent.keyboard("q");
    await userEvent.keyboard("dy");
    await waitFor(() => expect(backend.of("session_forget")).toHaveLength(1));
    await userEvent.keyboard("q");
    expect(screen.queryByRole("dialog", { name: "Sessions" })).toBeNull();
  });
});

describe("the Agent panel", () => {
  it("Sessions (a button, and S) opens the shown run's plan's Sessions view", async () => {
    await write(PLAN);
    await userEvent.click(await runButton());
    const panel = await screen.findByRole("region", { name: "Agent panel" });

    await userEvent.click(within(panel).getByRole("button", { name: /Sessions/ }));
    expect(await screen.findByRole("dialog", { name: "Sessions" })).toBeInTheDocument();
    await userEvent.keyboard("q");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Sessions" })).toBeNull());

    panel.focus();
    await userEvent.keyboard("S");
    expect(await screen.findByRole("dialog", { name: "Sessions" })).toBeInTheDocument();
  });
});

describe("BOARD's Agents tab", () => {
  it("lists the live sessions across plans; a row opens its plan's Sessions view", async () => {
    const backend = await board({
      live: [
        { id: "s9", agent: "Claude", plan: PLAN, plan_title: "Plan v1", pages: [ROUND], last_seen: now() - 60 },
        { id: "x1", agent: "OpenCode", plan: null, plan_title: null, pages: ["notes/plain.md"], last_seen: now() - 120 },
      ],
    });
    await userEvent.click(screen.getByRole("tab", { name: "Agents" }));

    const list = await screen.findByRole("list", { name: "Agents" });
    await waitFor(() => expect(list.querySelectorAll("[data-session]")).toHaveLength(2));
    expect(list.querySelector('[data-session="s9"]')).toHaveTextContent("Claude");
    expect(list.querySelector('[data-session="s9"]')).toHaveTextContent("Plan v1");
    await userEvent.click(list.querySelector<HTMLElement>('[data-session="s9"]')!);

    expect(await screen.findByRole("dialog", { name: "Sessions" })).toHaveTextContent("Plan v1");
    expect(backend.of("live_sessions")[0].args).toMatchObject({ space: "notes" });
  });
});

describe("Settings → Agents", () => {
  it("lists WezTerm with Terminal, Ghostty and iTerm; unset means WezTerm when installed", async () => {
    const backend = await write("notes/plain.md");
    await userEvent.keyboard(" ,");
    await userEvent.click(await screen.findByRole("button", { name: /^Agents/ }));

    const terminal = await screen.findByLabelText("Terminal");
    expect(Array.from((terminal as HTMLSelectElement).options).map((o) => o.textContent)).toEqual([
      "Automatic (WezTerm when installed, else Terminal)",
      "WezTerm",
      "Terminal",
      "Ghostty",
      "iTerm",
    ]);
    expect(terminal).toHaveValue("");
    await userEvent.selectOptions(terminal, "wezterm");

    await waitFor(() => expect(backend.of("save_settings").at(-1)?.args).toMatchObject({ settings: { agents: { terminal: "wezterm" } } }));
  });
});
