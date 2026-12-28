// Run with options… (TICK-008): the Run button's ▾ on a plan, SPC a o and
// WRITE's ⋯ open a modal at the plan's best run (slate-core `run_options`,
// handed out by the fake backend). Blocked tickets can't be picked; the
// plan's session is greyed out in parallel and max at once in order; Run
// starts the run picked (`agent_run_options`), and a refusal is a toast.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";
import type { RunChoice } from "./lib/api";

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
  [T(4)]: "---\ntype: ticket\nid: TICK-004\nstatus: blocked\n---\n# TICK-004\n",
});

const choice = (n: number, ready: boolean, extra: Partial<RunChoice> = {}): RunChoice => ({
  path: T(n),
  id: `TICK-00${n}`,
  title: `TICK-00${n}: Step ${n}`,
  column: "todo",
  ready,
  waits_on: [],
  ...extra,
});

const CHOICES = [choice(1, true), choice(2, true), choice(3, false, { waits_on: ["TICK-001"] }), choice(4, false, { column: "blocked" })];

const PARALLEL = {
  mode: "parallel" as const,
  tickets: [T(1), T(2), T(3)],
  max_at_once: 2,
  agent: "claude" as const,
  session: "new-per-ticket" as const,
  label: "Run 3 in parallel, 2 at once",
};

async function write(options: Parameters<typeof fakeBackend>[1] = {}) {
  const backend = fakeBackend(pages(), { page: PLAN, ticketRuns: { [PLAN]: PARALLEL }, runChoices: { [PLAN]: CHOICES }, ...options });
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

async function openFromRunMenu() {
  await screen.findByRole("button", { name: "Run 3 in parallel, 2 at once" });
  await userEvent.click(screen.getByRole("button", { name: "More ways to run" }));
  await userEvent.click(await screen.findByRole("menuitem", { name: "Run with options…" }));
  return screen.findByRole("dialog", { name: "Run with options" });
}

describe("Run with options…", () => {
  it("opens at the plan's best run: its tickets picked, Blocked ones greyed out", async () => {
    await write();
    const dialog = await openFromRunMenu();
    const box = (n: number) => within(dialog).getByRole("checkbox", { name: `TICK-00${n}: Step ${n}` });

    expect([1, 2, 3].map((n) => (box(n) as HTMLInputElement).checked)).toEqual([true, true, true]);
    expect(box(4)).toBeDisabled();
    expect(box(4).closest("label")).toHaveAttribute("title", "Blocked: unblock it first");
    expect(box(3).closest("label")).toHaveAttribute("title", "Starts once TICK-001 is Done");
    expect(within(dialog).getByRole("button", { name: "In parallel" })).toHaveAttribute("aria-pressed", "true");
    expect(within(dialog).getByRole("spinbutton", { name: "Max at once" })).toHaveValue(2);
    expect(within(dialog).getByRole("combobox", { name: "Agent" })).toHaveValue("claude");
    expect(within(dialog).getByRole("button", { name: "New per ticket" })).toHaveAttribute("aria-pressed", "true");
    // The plan's session doesn't apply to a parallel run: greyed out, saying why.
    const planSession = within(dialog).getByRole("button", { name: "The plan's" });
    expect(planSession).toBeDisabled();
    expect(planSession.parentElement).toHaveAttribute("title", "A parallel run gives each ticket a new session");
    expect(within(dialog).getByRole("button", { name: /^Run 3 in parallel/ })).toBeEnabled();
  });

  it("starts the run picked: in order, on the plan's session, with OpenCode", async () => {
    const backend = await write();
    const dialog = await openFromRunMenu();

    await userEvent.click(within(dialog).getByRole("checkbox", { name: "TICK-002: Step 2" }));
    await userEvent.click(within(dialog).getByRole("button", { name: "One after another" }));
    // In order, max at once doesn't apply; the plan's session does.
    expect(within(dialog).getByRole("spinbutton", { name: "Max at once" })).toBeDisabled();
    await userEvent.click(within(dialog).getByRole("button", { name: "The plan's" }));
    await userEvent.selectOptions(within(dialog).getByRole("combobox", { name: "Agent" }), "opencode");
    await userEvent.click(within(dialog).getByRole("button", { name: /^Run 2 in order/ }));

    await waitFor(() => expect(backend.of("agent_run_options")).toHaveLength(1));
    expect(backend.of("agent_run_options")[0].args.run).toEqual({
      plan: PLAN,
      mode: "continuous",
      tickets: [T(1), T(3)],
      max_at_once: 1,
      agent: "opencode",
      session: "plan",
    });
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Run with options" })).toBeNull());
    expect(backend.agentRuns.map((r) => r.page)).toEqual([T(1)]);
    await waitFor(() => expect(document.querySelector("[data-toast=info]")).toHaveTextContent("Building 2 tickets in order: the rest follow at each Done"));
  });

  it("SPC a o opens it; nothing picked can't run; Esc closes it", async () => {
    await write();
    await screen.findByRole("button", { name: "Run 3 in parallel, 2 at once" });
    await userEvent.keyboard("{Escape} ao");
    const dialog = await screen.findByRole("dialog", { name: "Run with options" });

    await userEvent.click(within(dialog).getByRole("button", { name: "Ready now" }));
    expect(within(dialog).getAllByRole("checkbox").map((b) => (b as HTMLInputElement).checked)).toEqual([true, true, false, false]);
    for (const n of [1, 2]) await userEvent.click(within(dialog).getByRole("checkbox", { name: `TICK-00${n}: Step ${n}` }));
    const run = within(dialog).getByRole("button", { name: /^Run 0 in parallel/ });
    expect(run).toBeDisabled();
    expect(run.parentElement).toHaveAttribute("title", "Pick at least one ticket");

    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Run with options" })).toBeNull());
  });

  it("from a best run in order: the plan's session, Settings' max at once; a building ticket can't be picked", async () => {
    const backend = await write({
      ticketRuns: { [PLAN]: { mode: "continuous", tickets: [T(1), T(3)], max_at_once: 1, agent: "claude", session: "plan", label: "Run 2 in order" } },
      runChoices: { [PLAN]: [choice(1, true), choice(2, false, { column: "doing" }), choice(3, false, { waits_on: ["TICK-001"] })] },
    });
    await screen.findByRole("button", { name: "Run 2 in order" });
    await userEvent.click(screen.getByRole("button", { name: "More ways to run" }));
    await userEvent.click(await screen.findByRole("menuitem", { name: "Run with options…" }));
    const dialog = await screen.findByRole("dialog", { name: "Run with options" });

    expect(within(dialog).getByRole("button", { name: "One after another" })).toHaveAttribute("aria-pressed", "true");
    expect(within(dialog).getByRole("button", { name: "The plan's" })).toHaveAttribute("aria-pressed", "true");
    const building = within(dialog).getByRole("checkbox", { name: "TICK-002: Step 2" });
    expect(building).toBeDisabled();
    expect(building.closest("label")).toHaveAttribute("title", "Building already");

    // Parallel: new sessions and Settings' max at once; back in order, the plan's session again.
    await userEvent.click(within(dialog).getByRole("button", { name: "In parallel" }));
    expect(within(dialog).getByRole("spinbutton", { name: "Max at once" })).toHaveValue(3);
    expect(within(dialog).getByRole("button", { name: "New per ticket" })).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(within(dialog).getByRole("button", { name: "One after another" }));
    expect(within(dialog).getByRole("button", { name: "The plan's" })).toHaveAttribute("aria-pressed", "true");

    // Enter on a focused Cancel cancels: it doesn't run.
    within(dialog).getByRole("button", { name: /^Cancel/ }).focus();
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Run with options" })).toBeNull());
    expect(backend.of("agent_run_options")).toEqual([]);
  });

  it("a run slate-core refuses is a toast and the modal stays open", async () => {
    const backend = await write();
    backend.fail("agent_run_options", "TICK-002 is Blocked: unblock it first");
    const dialog = await openFromRunMenu();
    await userEvent.click(within(dialog).getByRole("button", { name: /^Run 3 in parallel/ }));

    await waitFor(() => expect(document.querySelector("[data-toast=error]")).toHaveTextContent("TICK-002 is Blocked: unblock it first"));
    expect(screen.getByRole("dialog", { name: "Run with options" })).toBeInTheDocument();
    expect(backend.agentRuns).toEqual([]);
  });

  it("is off a plan a toast from WRITE's ⋯", async () => {
    await write({ page: T(1) });
    await userEvent.click(await screen.findByRole("button", { name: "More Page actions" }));
    await userEvent.click(await screen.findByRole("menuitem", { name: /Run with options…/ }));
    await waitFor(() => expect(document.querySelector("[data-toast=error]")).toHaveTextContent("Open a plan to run it with options"));
  });
});
