// A plan's runs in the UI (TICK-006, TICK-007): on a plan whose Ticket Run
// Plan is parallel (slate-core `ticket_runs`, handed out by the fake
// backend), the WRITE Run button says "Run 2 in parallel" and starts each
// ticket in a terminal of its own; continuous, "Run 2 in order" and its
// first ticket; otherwise Run is unchanged. What a later Done starts
// arrives as a notice toast. Settings → Agents edits the run mode and max
// at once.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { card, selectedTitle } from "./Plan.fixture";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const V1 = "plans/v1";
const PLAN = `${V1}/plan.md`;
const T = (n: number) => `${V1}/tickets/TICK-00${n}.md`;
const ticket = (n: number, front = "") => `---\ntype: ticket\nid: TICK-00${n}\nstatus: todo\n${front}---\n# TICK-00${n}\n`;

const pages = (): Record<string, string> => ({
  [PLAN]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# CSV import\n",
  [T(1)]: ticket(1),
  [T(2)]: ticket(2),
  [T(3)]: ticket(3, "blocked_by: [TICK-001]\n"),
});

const PARALLEL = {
  mode: "parallel" as const,
  tickets: [T(1), T(2), T(3)],
  max_at_once: 3,
  agent: "claude" as const,
  session: "new-per-ticket" as const,
  label: "Run 2 in parallel",
};

async function write(page: string, options: Parameters<typeof fakeBackend>[1] = {}) {
  const backend = fakeBackend(pages(), { page, ...options });
  render(App);
  const content = await waitFor(() => {
    const content = document.querySelector(".cm-content");
    if (!content) throw new Error("no editor yet");
    return content as HTMLElement;
  });
  await waitFor(() => expect(EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!.state.doc.length).toBeGreaterThan(0));
  content.focus();
  return backend;
}

describe("Run on a plan with two or more ready tickets", () => {
  it("says Run 2 in parallel and starts the run: a terminal per ticket, and a toast", async () => {
    const backend = await write(PLAN, { ticketRuns: { [PLAN]: { ...PARALLEL, tickets: [T(1), T(2)] } } });

    const run = await screen.findByRole("button", { name: "Run 2 in parallel" });
    expect(run.parentElement).toHaveAttribute("title", "Run 2 in parallel: each ticket in its own worktree, terminal and session");
    await userEvent.click(run);

    await waitFor(() => expect(backend.of("agent_run_plan").map((c) => c.args.path)).toEqual([PLAN]));
    expect(backend.of("agent_run")).toHaveLength(0);
    await waitFor(() => expect(document.querySelector("[data-toast=info]")).toHaveTextContent("Building 2 tickets in parallel, each in its own worktree"));
    expect(backend.agentRuns.map((r) => r.page)).toEqual([T(1), T(2)]);
  });

  it("SPC a a runs the same parallel run as the button", async () => {
    const backend = await write(PLAN, { ticketRuns: { [PLAN]: { ...PARALLEL, tickets: [T(1), T(2)] } } });
    await screen.findByRole("button", { name: "Run 2 in parallel" });

    await userEvent.keyboard("{Escape} aa");
    await waitFor(() => expect(backend.of("agent_run_plan").map((c) => c.args.path)).toEqual([PLAN]));
    expect(backend.of("agent_run")).toHaveLength(0);
  });

  it("one ticket (or the One ticket setting) keeps Run as it was", async () => {
    const backend = await write(PLAN);

    const run = await screen.findByRole("button", { name: /^Run ▸/ });
    expect(screen.queryByRole("button", { name: /in parallel/ })).toBeNull();
    await userEvent.click(run);
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("agent_run_plan")).toHaveLength(0);
  });

  it("a ticket a parallel run started later (or failed to) is a toast", async () => {
    const backend = await write(PLAN, { ticketRuns: { [PLAN]: PARALLEL } });
    await screen.findByRole("button", { name: "Run 2 in parallel" });

    await backend.agentEvent({ kind: "notice", text: "Started plans/v1/tickets/TICK-003.md in its own worktree", error: false });
    await waitFor(() => expect(document.querySelector("[data-toast=info]")).toHaveTextContent("Started plans/v1/tickets/TICK-003.md in its own worktree"));
    await backend.agentEvent({ kind: "notice", text: "TICK-003's project has no repo", error: true });
    await waitFor(() => expect(document.querySelector("[data-toast=error]")).toHaveTextContent("TICK-003's project has no repo"));
  });
});

describe("Run on a plan with one ready ticket and more after it", () => {
  const CONTINUOUS = { ...PARALLEL, mode: "continuous" as const, tickets: [T(1), T(3)], max_at_once: 1, label: "Run 2 in order" };

  it("says Run 2 in order and starts its first ticket; the rest follow (or it stops) with a toast", async () => {
    const backend = await write(PLAN, { ticketRuns: { [PLAN]: CONTINUOUS } });

    const run = await screen.findByRole("button", { name: "Run 2 in order" });
    expect(run.parentElement).toHaveAttribute("title", "Run 2 in order: one ticket after another in this checkout, stopping at one Blocked or Awaiting you");
    await userEvent.click(run);

    await waitFor(() => expect(backend.of("agent_run_plan").map((c) => c.args.path)).toEqual([PLAN]));
    expect(backend.agentRuns.map((r) => r.page)).toEqual([T(1)]);
    await waitFor(() => expect(document.querySelector("[data-toast=info]")).toHaveTextContent("Run 2 in order: the first ticket started, the rest follow at each Done"));

    await backend.agentEvent({ kind: "notice", text: "Run stopped: TICK-003 is Awaiting you", error: false });
    const toasts = () => Array.from(document.querySelectorAll("[data-toast=info]"), (t) => t.textContent ?? "");
    await waitFor(() => expect(toasts().some((t) => t.includes("Run stopped: TICK-003 is Awaiting you"))).toBe(true));
  });
});

describe("the Board's plan card", () => {
  it("its ▶ starts the plan's run as the Run button does, and so does R", async () => {
    const backend = fakeBackend(pages(), { mode: "plan", ticketRuns: { [PLAN]: { ...PARALLEL, tickets: [T(1), T(2)] } } });
    render(App);
    await waitFor(() => expect(card("CSV import")).toBeTruthy());

    await userEvent.click(within(card("CSV import").parentElement!).getByTestId("card-run"));
    await waitFor(() => expect(backend.of("agent_run_plan").map((c) => c.args.path)).toEqual([PLAN]));
    expect(backend.of("agent_run")).toHaveLength(0);

    await userEvent.keyboard("ll");
    expect(selectedTitle()).toBe("CSV import");
    await userEvent.keyboard("R");
    await waitFor(() => expect(backend.of("agent_run_plan")).toHaveLength(2));
    expect(backend.of("agent_run")).toHaveLength(0);
  });
});

describe("Settings → Agents: Run defaults", () => {
  it("sets the run mode and max at once", async () => {
    const backend = await write(PLAN);
    await userEvent.keyboard("{Meta>},{/Meta}");
    await userEvent.click(await screen.findByRole("button", { name: "Agents" }));

    expect(await screen.findByLabelText("Run mode")).toHaveDisplayValue("Auto");
    await userEvent.selectOptions(screen.getByLabelText("Run mode"), "one");
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { run_mode: "one" } } }));

    const max = screen.getByLabelText("Max at once");
    expect(max).toHaveValue(3);
    await userEvent.clear(max);
    await userEvent.type(max, "5");
    max.blur();
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { max_at_once: 5 } } }));
  });

  it("sets an in-order run's session", async () => {
    const backend = await write(PLAN);
    await userEvent.keyboard("{Meta>},{/Meta}");
    await userEvent.click(await screen.findByRole("button", { name: "Agents" }));

    const session = await screen.findByLabelText("In-order session");
    expect(session).toHaveDisplayValue("New per ticket");
    await userEvent.selectOptions(session, "plan");
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { in_order_session: "plan" } } }));
  });

  it("sets the days after which a done plan's sessions are cleaned up (0 never)", async () => {
    const backend = await write(PLAN);
    await userEvent.keyboard("{Meta>},{/Meta}");
    await userEvent.click(await screen.findByRole("button", { name: "Agents" }));

    const days = await screen.findByLabelText("Clean up sessions after");
    expect(days).toHaveValue(7);
    await userEvent.clear(days);
    await userEvent.type(days, "0");
    days.blur();
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { cleanup_days: 0 } } }));
  });
});
