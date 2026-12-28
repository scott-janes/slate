// BOARD's pipeline and stack views (TICK-017), the repo status on ticket
// cards and the Jira badge on plan cards. slate-core's commands are faked
// (`plan_pipeline`, `plan_stack`, `repo_status`: git and gh never run here;
// their rules are tested in Rust).
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import type { RepoStatus } from "./lib/api";
import { type FakeOptions, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const V1 = "projects/app/plans/v1";
const PLAN = `${V1}/plan.md`;
const T1 = `${V1}/tickets/TICK-001-schema.md`;
const T2 = `${V1}/tickets/TICK-002-login.md`;
const T3 = `${V1}/tickets/TICK-003-ui.md`;

const pages = (): Record<string, string> => ({
  [PLAN]:
    "---\ntype: plan\nstate: grilled\nticket: ENG-142\nticket_type: Story\n---\n# Auth\n\n## Ticket\n\n[ENG-142](https://acme.atlassian.net/browse/ENG-142) · Story\n",
  [`${V1}/grill/round-01.md`]: "---\ntype: grill-round\nstatus: answered\n---\n# G\n\n* [x] **Q1 — A?**\n  * answer: yes\n",
  [T1]: "---\ntype: ticket\nid: TICK-001\nstate: done\nblocked_by: []\nbranch: auth/schema\n---\n# TICK-001: Schema\n",
  [T2]: "---\ntype: ticket\nid: TICK-002\nstate: doing\nblocked_by: [TICK-003]\nbranch: auth/login\n---\n# TICK-002: Login\n",
  [T3]: "---\ntype: ticket\nid: TICK-003\nstate: blocked\nblocked_by: [TICK-001]\nbranch: auth/ui\n---\n# TICK-003: UI\n",
  [`${V1}/reviews/2026-12-24-m1.md`]: "---\ntype: review\n---\n# Review\n\n* [ ] Fix: a\n",
  "notes/x.md": "---\nstatus: todo\n---\n# X\n",
});

const NOW = Math.floor(Date.now() / 1000);
const login: RepoStatus = {
  repo: "/Users/me/git/app",
  flow: "stacked",
  base: "main",
  branch: "auth/login",
  exists: true,
  checked_out: true,
  ahead: 3,
  behind: 1,
  dirty: 2,
  last_commit: { short: "a5bed79", subject: "TICK-002: form", time: NOW - 600 },
  commits: [],
  pr: { number: 12, state: "open", url: "https://github.com/o/app/pull/12", checks: "failing" },
};

async function board(options: FakeOptions = {}) {
  const backend = fakeBackend(pages(), { mode: "plan", repo: { [T2]: login }, ...options });
  render(App);
  await waitFor(() => expect(document.querySelector(`[data-card="${T2}"]`)).not.toBeNull());
  return backend;
}

const cardOf = (path: string) => document.querySelector<HTMLElement>(`[data-card="${path}"]`)!;
const view = () => document.querySelector<HTMLElement>("[data-pane=view]")!;
const press = (key: string) => fireEvent.keyDown(document.activeElement ?? view(), { key });
/** Selects the card at `path` (a click would open it: walk the keys instead). */
async function select(path: string) {
  view().focus();
  for (let i = 0; i < 40 && !cardOf(path).closest("li")?.hasAttribute("aria-current"); i++) {
    const cols = Array.from(document.querySelectorAll("section[data-column]"));
    const here = cols.findIndex((c) => c.contains(cardOf(path)));
    const focused = cols.findIndex((c) => c.getAttribute("data-focused") === "true");
    await press(focused < here ? "l" : focused > here ? "h" : "j");
  }
  expect(cardOf(path).closest("li")).toHaveAttribute("aria-current", "true");
}

describe("repo status on ticket cards", () => {
  it("shows the branch, ahead/behind, uncommitted files, PR and CI and the last commit, read without holding up the Board", async () => {
    const backend = fakeBackend(pages(), { mode: "plan", repo: { [T2]: login } });
    const release = backend.hold("repo_status");
    render(App);
    // The Board shows before git and gh answer.
    await waitFor(() => expect(cardOf(T2)).not.toBeNull());
    expect(within(cardOf(T2)).queryByTestId("repo-status")).toBeNull();
    release();
    const line = await waitFor(() => within(cardOf(T2)).getByTestId("repo-status"));
    expect(line.textContent).toMatch(/auth\/login.*↑3 ↓1.*2 uncommitted.*PR #12 open.*CI failing.*a5bed79 TICK-002: form · 10m/);
    expect(backend.of("repo_status").map((c) => c.args.path)).toContain(T2);
    // Only tickets are asked about.
    expect(backend.of("repo_status").every((c) => /tickets\//.test(c.args.path as string))).toBe(true);
  });

  it("a ticket with no repo, or whose repo can't be read, shows nothing and reports nothing", async () => {
    const backend = fakeBackend(pages(), { mode: "plan" });
    backend.fail("repo_status", "can't read the repo");
    render(App);
    await waitFor(() => expect(backend.of("repo_status").length).toBeGreaterThan(0));
    expect(within(cardOf(T2)).queryByTestId("repo-status")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("the Jira badge", () => {
  it("a plan with ticket: shows its key and type, and a click opens the issue", async () => {
    const backend = await board();
    const badge = within(cardOf(PLAN)).getByTestId("jira");
    expect(badge.textContent).toMatch(/ENG-142.*Story/);
    await fireEvent.click(badge);
    await waitFor(() =>
      expect(backend.of("open_external").map((c) => c.args.url)).toEqual(["https://acme.atlassian.net/browse/ENG-142"]),
    );
  });
});

describe("the pipeline view", () => {
  it("i on a ticket opens its plan's pipeline: idea to done, each stage's state and what it holds; <esc> goes back", async () => {
    await board();
    await select(T2);
    await press("i");
    const pipeline = await screen.findByRole("region", { name: "Pipeline" });
    const stages = Array.from(pipeline.querySelectorAll<HTMLElement>("[data-stage]"));
    expect(stages.map((s) => [s.dataset.stage, s.dataset.state])).toEqual([
      ["idea", "done"],
      ["grill", "done"],
      ["spec", "skipped"],
      ["tickets", "active"],
      ["build", "active"],
      ["check", "active"],
      ["done", "active"],
    ]);
    // The tickets stage counts the plan's tickets as its card does: done of all.
    expect(within(stages[3]).getByTestId("ticket-count")).toHaveTextContent(/^1\/3 done$/);
    const build = stages[4];
    expect(build.textContent).toMatch(/TICK-002.*doing.*Login/);
    expect(stages[5].textContent).toMatch(/1 open/);
    expect(within(pipeline).getByTestId("jira").textContent).toMatch(/ENG-142/);

    await press("Escape");
    await waitFor(() => expect(screen.queryByRole("region", { name: "Pipeline" })).toBeNull());
    expect(cardOf(T2)).not.toBeNull();
  });

  it("h/l and j/k walk the stages' Pages and <cr> opens one in WRITE", async () => {
    await board();
    await select(T2);
    await press("i");
    await screen.findByRole("region", { name: "Pipeline" });
    // Starts on the first active stage's first Page: TICK-003 in Tickets.
    expect(document.querySelector("[data-item][aria-current=true]")?.getAttribute("data-item")).toBe(T3);
    await press("l");
    expect(document.querySelector("[data-item][aria-current=true]")?.getAttribute("data-item")).toBe(T2);
    await press("Enter");
    await waitFor(() => expect(screen.getByTestId("status-app-mode").textContent).toMatch(/WRITE/));
  });
});

describe("the stack view", () => {
  it("s lists the plan's tickets in blocked_by order, indented, each with its repo status; o opens its PR", async () => {
    const backend = await board();
    await select(PLAN);
    await press("s");
    const stack = await screen.findByRole("region", { name: "Stack" });
    const rows = Array.from(stack.querySelectorAll<HTMLElement>("[data-ticket]"));
    expect(rows.map((r) => [r.dataset.ticket, r.dataset.depth])).toEqual([
      [T1, "0"],
      [T3, "1"],
      [T2, "2"],
    ]);
    await waitFor(() => expect(rows[2].textContent).toMatch(/PR #12 open.*CI failing/));

    // j to the login ticket, o opens its PR.
    await press("j");
    await press("j");
    await press("o");
    await waitFor(() => expect(backend.of("open_external").map((c) => c.args.url)).toEqual([login.pr!.url]));

    // r asks git and gh again; i switches to the pipeline.
    await press("r");
    await waitFor(() => expect(backend.of("repo_status").some((c) => c.args.refresh === true)).toBe(true));
    await press("i");
    await screen.findByRole("region", { name: "Pipeline" });
  });

  it("a stack row's dot is its column's colour, as the core sends it", async () => {
    await board({});
    await select(PLAN);
    await press("s");
    const stack = await screen.findByRole("region", { name: "Stack" });
    const dot = (path: string) => stack.querySelector<HTMLElement>(`[data-ticket="${path}"] .dot`)!.style.getPropertyValue("--dot");

    expect([dot(T1), dot(T3), dot(T2)]).toEqual(["var(--chips-done)", "var(--chips-blocked)", "var(--chips-in-progress)"]);
  });

  it("a stack row awaiting you is coloured as Awaiting you, not as doing", async () => {
    fakeBackend({ ...pages(), [T2]: pages()[T2].replace("state: doing", "status: awaiting-you") }, { mode: "plan" });
    render(App);
    await waitFor(() => expect(cardOf(PLAN)).toBeTruthy());
    await select(PLAN);
    await press("s");
    const stack = await screen.findByRole("region", { name: "Stack" });

    expect(stack.querySelector<HTMLElement>(`[data-ticket="${T2}"] .dot`)!.style.getPropertyValue("--dot")).toBe("var(--chips-awaiting-you)");
    // Its word is the column's, as the Board and the sidebar say it.
    expect(stack.querySelector(`[data-ticket="${T2}"]`)).toHaveTextContent(/TICK-002 W2 Login Awaiting you/);
  });

  it("a stack row shows its ticket's wave, a done one none", async () => {
    await board();
    await select(PLAN);
    await press("s");
    const stack = await screen.findByRole("region", { name: "Stack" });
    const wave = (path: string) => stack.querySelector<HTMLElement>(`[data-ticket="${path}"] [data-testid=wave]`);

    expect([wave(T1), wave(T3)?.textContent, wave(T2)?.textContent]).toEqual([null, "W1", "W2"]);
    expect(wave(T2)).toHaveAttribute("title", "Wave 2: can be built side by side with the plan's other wave 2 tickets");
  });

  it("i and s say what they are for on a card outside a plan", async () => {
    await board();
    await select("notes/x.md");
    await press("s");
    expect((await screen.findByRole("alert")).textContent).toMatch(/plan's pipeline and stack/);
    expect(screen.queryByRole("region", { name: "Stack" })).toBeNull();
  });
});
