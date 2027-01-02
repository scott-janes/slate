// The in-progress guard in the UI (TICK-004): while a ticket of a plan is in
// progress, its plan card and the other ticket rows offer no Build, saying
// why ("waits for TICK-010 (building)", "TICK-010 is building in this
// checkout"); R says the same and starts nothing; the WRITE Run button is
// held with the reason; a ticket in Doing with no agent heard offers Build
// anyway in its card menu and the Run button's ▾. The guard itself is
// slate-core's (core/tests/in_progress.rs); here the fake backend hands it
// out by path.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import type { Guard } from "./lib/api";
import { card, selectedTitle } from "./Plan.fixture";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const V2 = "Projects/slate/plans/v2";
const PLAN = `${V2}/plan.md`;
const T = (n: number) => `${V2}/tickets/TICK-0${n}.md`;
const ticket = (n: number, front: string) => `---\ntype: ticket\nid: TICK-0${n}\n${front}---\n# TICK-0${n}: Ticket ${n}\n`;

const pages = (): Record<string, string> => ({
  [PLAN]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# CSV import\n",
  [T(10)]: ticket(10, "status: doing\n"),
  [T(11)]: ticket(11, "status: todo\n"),
  [T(12)]: ticket(12, "status: todo\nblocked_by: [TICK-010]\n"),
  // Its own card: an Awaiting you ticket isn't counted on its plan's.
  "inbox/stuck.md": "---\ntype: ticket\nid: TICK-099\nstatus: doing\n---\n# Stuck\n",
});

const BUSY: Guard = { kind: "busy", id: "TICK-010", reason: "TICK-010 is building in this checkout" };
const WAITS: Guard = { kind: "waits-for", id: "TICK-010", reason: "waits for TICK-010 (building)" };
const DOING: Guard = { kind: "in-progress", reason: null };
const guards = (): Record<string, Guard> => ({
  [PLAN]: BUSY,
  [T(10)]: { kind: "in-progress", activity: "working", reason: null },
  [T(11)]: BUSY,
  [T(12)]: WAITS,
});

const errorToast = () => document.querySelector("[data-toast=error]");

async function expanded() {
  const backend = fakeBackend(pages(), { mode: "plan", guards: guards() });
  render(App);
  await waitFor(() => expect(card("CSV import")).toBeTruthy());
  await userEvent.keyboard("ll");
  expect(selectedTitle()).toBe("CSV import");
  await userEvent.keyboard("l");
  return { backend, list: screen.getByRole("list", { name: "Tickets of CSV import" }) };
}

describe("the Board while a ticket is in progress", () => {
  it("the plan card offers no Build: a held one saying why; R says it too and starts nothing", async () => {
    const backend = fakeBackend(pages(), { mode: "plan", guards: guards() });
    render(App);
    await waitFor(() => expect(card("CSV import")).toBeTruthy());

    const slot = card("CSV import").parentElement!;
    expect(slot.querySelector("[data-testid=card-run]")).toBeNull();
    const held = within(slot).getByTestId("card-held");
    expect(held).toHaveAttribute("title", "TICK-010 is building in this checkout");
    expect(within(held).getByRole("button")).toBeDisabled();

    await userEvent.keyboard("ll");
    expect(selectedTitle()).toBe("CSV import");
    await userEvent.keyboard("R");
    await waitFor(() => expect(errorToast()).toHaveTextContent("TICK-010 is building in this checkout"));
    expect(backend.of("agent_run")).toHaveLength(0);
  });

  it("a card with a held Build keeps room for it at its foot, as one with a Run button does", async () => {
    fakeBackend(pages(), { mode: "plan", guards: guards() });
    render(App);
    await waitFor(() => expect(card("CSV import")).toBeTruthy());
    within(card("CSV import").parentElement!).getByTestId("card-held");

    // Read from disk: vitest empties CSS imports, `?raw` too.
    const areasCss = readFileSync(resolve(import.meta.dirname, "styles/areas.css"), "utf8");
    const rule = /^li:has\([^{]*\{[^}]*\}/m.exec(areasCss)![0];
    const style = document.head.appendChild(document.createElement("style"));
    style.textContent = rule;
    try {
      expect(getComputedStyle(card("CSV import")).paddingBottom).toBe("42px");
    } finally {
      style.remove();
    }
  });

  it("a row waiting on it is held, saying why; a ready one offers Build in a worktree; the one in progress shows no Build; R starts nothing", async () => {
    const { backend, list } = await expanded();

    const row = (n: number) => list.querySelector<HTMLElement>(`[data-ticket="${T(n)}"]`)!;
    expect(within(row(10)).queryByRole("button", { name: /^Build/ })).toBeNull();
    expect(within(row(12)).getByTestId("row-held")).toHaveAttribute("title", "waits for TICK-010 (building)");
    expect(within(row(11)).queryByRole("button", { name: "Build TICK-011" })).toBeNull();
    const worktree = within(row(11)).getByRole("button", { name: "Build TICK-011 in a worktree" });
    expect(worktree).toHaveAttribute("data-action", "plan-row.worktree");
    expect(worktree).toHaveAttribute("title", "TICK-010 is building in this checkout: build TICK-011 in its own worktree (W)");

    // Rows: TICK-010 (Doing), TICK-011 (Next), TICK-012 (Blocked).
    await userEvent.keyboard("jj");
    await userEvent.keyboard("R");
    await waitFor(() => expect(errorToast()).toHaveTextContent("TICK-010 is building in this checkout"));
    expect(backend.of("agent_run")).toHaveLength(0);
  });

  it("W on a ready row (or its button) builds it in its own worktree; W on a waiting row starts nothing", async () => {
    const { backend } = await expanded();

    // Rows: TICK-010 (Doing), TICK-011 (Next), TICK-012 (Blocked).
    await userEvent.keyboard("jj");
    expect(screen.getByRole("note", { name: "Card keys" })).toHaveTextContent("build TICK-011 in a worktree");
    await userEvent.keyboard("W");
    await waitFor(() => expect(backend.of("agent_run_worktree").map((c) => c.args.path)).toEqual([T(11)]));
    expect(backend.of("agent_run")).toHaveLength(0);

    await userEvent.keyboard("j");
    await userEvent.keyboard("W");
    await waitFor(() => expect(errorToast()).toHaveTextContent("W builds a ready ticket in its own worktree"));
    expect(backend.of("agent_run_worktree")).toHaveLength(1);
  });

  it("a ticket in Doing with no agent heard offers Build anyway in its menu, which builds it", async () => {
    const backend = fakeBackend(pages(), { mode: "plan", guards: { "inbox/stuck.md": DOING } });
    render(App);
    await waitFor(() => expect(card("Stuck")).toBeTruthy());
    expect(card("Stuck").parentElement!.querySelector("[data-testid=card-run]")).toBeNull();

    await userEvent.pointer({ keys: "[MouseRight]", target: card("Stuck") });
    const menu = await screen.findByRole("menu");
    const anyway = within(menu).getByRole("menuitem", { name: /Build anyway/ });
    expect(anyway).toHaveAttribute("data-action", "card-menu.anyway");
    await userEvent.click(anyway);
    await waitFor(() => expect(backend.of("agent_run").map((c) => c.args.path)).toEqual(["inbox/stuck.md"]));
    expect(backend.of("agent_run")[0].args).toMatchObject({ anyway: true });
  });

  it("a ticket built on another computer says where, on its card and in Build anyway", async () => {
    const files = { ...pages(), "inbox/stuck.md": "---\ntype: ticket\nid: TICK-099\nstatus: doing\nbuilding: Desk k3f9x2qa\n---\n# Stuck\n" };
    const backend = fakeBackend(files, { mode: "plan", guards: { "inbox/stuck.md": { ...DOING, computer: "Desk" } } });
    render(App);
    await waitFor(() => expect(card("Stuck")).toBeTruthy());
    expect(within(card("Stuck")).getByTestId("building")).toHaveTextContent("Building on Desk");
    expect(within(card("Stuck").parentElement!).getByTestId("card-held")).toHaveAttribute("title", "Being built on Desk: Build anyway is in its menu");

    await userEvent.pointer({ keys: "[MouseRight]", target: card("Stuck") });
    await userEvent.click(within(await screen.findByRole("menu")).getByRole("menuitem", { name: /Build anyway \(building on Desk\)/ }));
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("agent_run")[0].args).toMatchObject({ path: "inbox/stuck.md", anyway: true });
  });

  it("no Build anyway while an agent works on it", async () => {
    fakeBackend(pages(), { mode: "plan", guards: { "inbox/stuck.md": { kind: "in-progress", activity: "waiting", reason: null } } });
    render(App);
    await waitFor(() => expect(card("Stuck")).toBeTruthy());
    await userEvent.pointer({ keys: "[MouseRight]", target: card("Stuck") });
    expect(within(await screen.findByRole("menu")).queryByRole("menuitem", { name: /Build anyway/ })).toBeNull();
  });
});

async function write(page: string, pageGuards: Record<string, Guard>) {
  const backend = fakeBackend(pages(), { page, guards: pageGuards });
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

describe("the WRITE Run button while a ticket is in progress", () => {
  it("on a ready ticket the checkout is busy for, ▾ offers Build in a worktree, which starts it there", async () => {
    const backend = await write(T(11), { [T(11)]: BUSY });

    const main = await screen.findByRole("button", { name: /^Run ▸/ });
    await waitFor(() => expect(main).toBeDisabled());
    expect(main.parentElement).toHaveAttribute("title", "TICK-010 is building in this checkout");
    await userEvent.click(screen.getByRole("button", { name: "More ways to run" }));
    await userEvent.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: "Build in a worktree" }));
    await waitFor(() => expect(backend.of("agent_run_worktree").map((c) => c.args.path)).toEqual([T(11)]));
    expect(backend.of("agent_run")).toHaveLength(0);
  });

  it("is held, saying why; SPC a a says it too and starts nothing", async () => {
    const backend = await write(T(12), { [T(12)]: WAITS });

    const main = await screen.findByRole("button", { name: /^Run ▸/ });
    await waitFor(() => expect(main).toBeDisabled());
    expect(main.parentElement).toHaveAttribute("title", "waits for TICK-010 (building)");
    await userEvent.click(screen.getByRole("button", { name: "More ways to run" }));
    const items = within(screen.getByRole("menu")).getAllByRole("menuitem").map((i) => i.getAttribute("aria-label"));
    expect(items).toEqual(["Copy for Claude"]);
    await userEvent.keyboard("{Escape}");

    await userEvent.keyboard(" aa");
    await waitFor(() => expect(errorToast()).toHaveTextContent("waits for TICK-010 (building)"));
    expect(backend.of("agent_run")).toHaveLength(0);
  });

  it("on a ticket in Doing with no agent heard, ▾ offers Build anyway, which runs it", async () => {
    const backend = await write("inbox/stuck.md", { "inbox/stuck.md": DOING });

    const main = await screen.findByRole("button", { name: /^Run ▸/ });
    await waitFor(() => expect(main).toBeDisabled());
    await userEvent.click(screen.getByRole("button", { name: "More ways to run" }));
    await userEvent.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: "Build anyway" }));
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("agent_run")[0].args).toMatchObject({ path: "inbox/stuck.md", agent: null, anyway: true });
  });
});

describe("TODAY while a ticket is in progress", () => {
  it("its Doing row shows what the agent is doing instead of Build; a stuck one offers Build anyway; R says why", async () => {
    const backend = fakeBackend(pages(), {
      mode: "today",
      guards: { [PLAN]: BUSY, [T(10)]: { kind: "in-progress", activity: "working", reason: null }, "inbox/stuck.md": DOING },
    });
    render(App);
    const doing = await screen.findByRole("list", { name: "Doing" });
    await waitFor(() => expect(within(doing).getAllByTestId("today-held")).toHaveLength(3));
    expect(within(doing).queryByRole("button", { name: /^Run:/ })).toBeNull();

    const rowOf = (title: string) => within(doing).getByText(title).closest("li")!;
    const held = within(rowOf("TICK-010: Ticket 10")).getByTestId("today-held");
    expect(held).toHaveTextContent("working");
    expect(held).toHaveAttribute("title", "In progress: the agent is working on it");
    expect(within(rowOf("CSV import")).getByTestId("today-held")).toHaveAttribute("title", "TICK-010 is building in this checkout");

    const anyway = within(rowOf("Stuck")).getByRole("button", { name: "Build anyway: Stuck" });
    expect(anyway).toHaveAttribute("data-action", "card-menu.anyway");
    await userEvent.click(anyway);
    await waitFor(() => expect(backend.of("agent_run").map((c) => c.args.path)).toEqual(["inbox/stuck.md"]));
    expect(backend.of("agent_run")[0].args).toMatchObject({ anyway: true });

    // The cursor is on the stuck row now: R says why it holds.
    await userEvent.keyboard("R");
    await waitFor(() => expect(errorToast()).toHaveTextContent("In progress (Doing), no agent heard: Build anyway is in its menu"));
    expect(backend.of("agent_run")).toHaveLength(1);
  });
});
