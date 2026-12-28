// BOARD: an expanded plan card's ticket list (TICK-038): open work first in
// groups (Doing, Awaiting you, Next, Blocked), the first Next marked
// next, a blocked row's `waits on`, titles without their id, row actions
// (r builds, <cr> opens), the 8-row cap pointing at the Pipeline and the
// done ones folded to "N done ▸".
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { appMode, card, selectedTitle } from "./Plan.fixture";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const V2 = "Projects/slate/plans/v2";
const T = (n: number, slug: string) => `${V2}/tickets/TICK-0${n}-${slug}.md`;
const ticket = (n: number, title: string, front: string) => `---\ntype: ticket\nid: TICK-0${n}\n${front}---\n# TICK-0${n}: ${title}\n`;

const planPages = (): Record<string, string> => ({
  [`${V2}/plan.md`]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# CSV import\n",
  [T(10, "parse")]: ticket(10, "Parse the rows", "status: doing\n"),
  [T(11, "themes")]: ticket(11, "Themes", "status: awaiting-you\n"),
  [T(12, "export")]: ticket(12, "Export with a very long title that goes on past two lines of a narrow column", "status: todo\n"),
  [T(13, "old")]: ticket(13, "Old", "status: done\ndone: 2026-12-22\n"),
  [T(14, "import")]: ticket(14, "Import", "status: todo\nblocked_by: [TICK-012, TICK-013]\n"),
  [T(15, "docs")]: ticket(15, "Docs", "status: todo\n"),
});

async function expanded(extra: Record<string, string> = {}, options: Parameters<typeof fakeBackend>[1] = {}) {
  const backend = fakeBackend({ ...planPages(), ...extra }, { mode: "plan", ...options });
  render(App);
  await waitFor(() => expect(card("CSV import")).toBeTruthy());
  // Awaiting you, To do, then Doing: the plan; l expands it.
  await userEvent.keyboard("ll");
  expect(selectedTitle()).toBe("CSV import");
  await userEvent.keyboard("l");
  return { backend, list: screen.getByRole("list", { name: "Tickets of CSV import" }) };
}

const rowsOf = (list: HTMLElement) =>
  Array.from(list.querySelectorAll<HTMLElement>("[data-row]")).map((r) => r.getAttribute("data-row-label"));
const selectedRow = () => document.querySelector("[data-row][aria-current=true]")?.getAttribute("data-row-label");
const hints = () => screen.getByRole("note", { name: "Card keys" }).textContent;

describe("an expanded plan card", () => {
  it("reads its bar, then lists open work first in groups, the first Next marked next, Done folded", async () => {
    const { list } = await expanded();

    expect(within(card("CSV import")).getByTestId("progress")).toHaveTextContent("1/6 done");
    expect(list.querySelector("[data-testid=open-count]")).toHaveTextContent("5 open");
    expect(Array.from(list.querySelectorAll("[data-group]")).map((g) => g.textContent?.trim())).toEqual(["Doing", "Awaiting you", "Next", "Blocked"]);
    expect(rowsOf(list)).toEqual(["TICK-010", "TICK-011", "TICK-012", "TICK-015", "TICK-014", "1 done"]);
    const next = list.querySelector<HTMLElement>(`[data-ticket="${T(12, "export")}"]`)!;
    expect(within(next).getByTestId("next")).toHaveTextContent("next");
    expect(list.querySelectorAll("[data-testid=next]")).toHaveLength(1);
    expect(list).not.toHaveTextContent("TICK-013");
  });

  it("shows a title without its id, clamped to two lines with the whole of it as a tooltip, and no state word", async () => {
    const { list } = await expanded();

    const title = list.querySelector(`[data-ticket="${T(12, "export")}"] [data-testid=ticket-title]`)!;
    expect(title).toHaveTextContent(/^Export with a very long title/);
    expect(title).toHaveClass("line-clamp-2");
    expect(title).toHaveAttribute("title", "Export with a very long title that goes on past two lines of a narrow column");
    expect(list.querySelector("[data-testid=ticket-state]")).toBeNull();
  });

  it("a blocked row says what it waits on; <cr> or a click on it selects that ticket", async () => {
    const { list } = await expanded();

    const blocked = list.querySelector<HTMLElement>(`[data-ticket="${T(14, "import")}"]`)!;
    expect(within(blocked).getByTestId("waits-on")).toHaveTextContent("waits on TICK-012");
    await userEvent.keyboard("jjjjj");
    expect(selectedRow()).toBe("TICK-014");
    expect(hints()).toContain("<cr> go to TICK-012");
    await userEvent.keyboard("{Enter}");
    expect(selectedRow()).toBe("TICK-012");
    expect(appMode()).toHaveTextContent("BOARD");

    await userEvent.keyboard("jj");
    await userEvent.click(within(blocked).getByTestId("waits-on"));
    expect(selectedRow()).toBe("TICK-012");
  });

  it("R builds the selected row's ticket, <cr> opens it; both are buttons on the row", async () => {
    const { backend, list } = await expanded();

    await userEvent.keyboard("jjj");
    expect(selectedRow()).toBe("TICK-012");
    expect(hints()).toContain("R build TICK-012");
    expect(hints()).toContain("<cr> open");
    const row = list.querySelector<HTMLElement>(`[data-ticket="${T(12, "export")}"]`)!;
    expect(within(row).getByRole("button", { name: "Build TICK-012" })).toHaveAttribute("data-action", "plan-row.build");
    // The row's title is its Open button (<cr>).
    const title = within(row).getByRole("button", { name: /^TICK-012 Export/ });
    expect(title).toHaveAttribute("data-action", "plan-row.open");
    expect(title).toHaveAttribute("title", "Open TICK-012 (<cr>)");
    // Compact: the icon and its key; the name is its label and tooltip.
    expect(within(row).getByRole("button", { name: "Build TICK-012" })).toHaveTextContent(/^R$/);
    expect(within(row).getByRole("button", { name: "Build TICK-012" })).toHaveAttribute("title", "Build TICK-012 (R)");
    await userEvent.keyboard("R");
    await waitFor(() => expect(backend.of("agent_run").map((c) => c.args.path)).toEqual([T(12, "export")]));
    // On a row it can't build, R does nothing.
    await userEvent.keyboard("jj");
    expect(selectedRow()).toBe("TICK-014");
    await userEvent.keyboard("R");
    expect(backend.of("agent_run")).toHaveLength(1);
    await userEvent.keyboard("kk");

    // A click on another row's Build builds that one.
    const doing = list.querySelector<HTMLElement>(`[data-ticket="${T(10, "parse")}"]`)!;
    await userEvent.click(within(doing).getByRole("button", { name: "Build TICK-010" }));
    await waitFor(() => expect(backend.of("agent_run").map((c) => c.args.path)).toEqual([T(12, "export"), T(10, "parse")]));
    // Awaiting you and blocked rows aren't built from here.
    expect(within(list.querySelector<HTMLElement>(`[data-ticket="${T(11, "themes")}"]`)!).queryByRole("button", { name: /^Build/ })).toBeNull();
    expect(within(list.querySelector<HTMLElement>(`[data-ticket="${T(14, "import")}"]`)!).queryByRole("button", { name: /^Build/ })).toBeNull();

    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
  });

  it("each row's title has one right-hand slot beside it: next at rest, Build in the same place when selected, never over the title", async () => {
    const { list } = await expanded();

    const row = list.querySelector<HTMLElement>(`[data-ticket="${T(12, "export")}"]`)!;
    const title = within(row).getByRole("button", { name: /^TICK-012 Export/ });
    const slot = within(row).getByTestId("row-slot");
    // The slot sits beside the title on its line, not inside it or on a line of its own.
    expect(slot.parentElement).toBe(title.parentElement);
    expect(title.contains(slot)).toBe(false);
    expect(within(slot).getByTestId("next")).toHaveTextContent("next");
    expect(within(slot).getByRole("button", { name: "Build TICK-012" })).toBeInTheDocument();
    // Only Build sits in the slot; the title itself opens the ticket.
    expect(within(slot).getAllByRole("button")).toHaveLength(1);
    // Hovered or selected, CSS shows Build in place of the chip (`:hover` and
    // `display` aren't in jsdom: the shot checks how it looks); selected is the row's aria-current.
    await userEvent.keyboard("jjj");
    expect(selectedRow()).toBe("TICK-012");
    expect(row).toHaveAttribute("aria-current", "true");
    // A blocked row keeps its slot too, with what it waits on under the title.
    const blocked = list.querySelector<HTMLElement>(`[data-ticket="${T(14, "import")}"]`)!;
    expect(within(blocked).getByTestId("row-slot")).toBeInTheDocument();
    expect(within(blocked).getByTestId("row-slot").contains(within(blocked).getByTestId("waits-on"))).toBe(false);
  });

  it("a ticket an agent is on shows its badge under its title: working, waiting, else edited Nm ago", async () => {
    const at = Math.floor(Date.now() / 1000) - 120;
    const { list } = await expanded(
      {},
      {
        activity: [{ session: "s1", agent: "claude", space: "notes", page: T(10, "parse"), state: "working", at }],
        presence: [{ id: "o1", client: "opencode", last_seen: at, pages: [{ space: "notes", path: T(11, "themes"), at }] }],
      },
    );
    const badge = (n: number, slug: string) => list.querySelector(`[data-ticket="${T(n, slug)}"] [data-presence]`);
    await waitFor(() => expect(badge(10, "parse")).toHaveTextContent("Claude · working"));
    expect(badge(11, "themes")).toHaveTextContent("OpenCode · edited 2m ago");
    expect(badge(12, "export")).toBeNull();
  });

  it("a click on a row's title opens its ticket in WRITE", async () => {
    const { list } = await expanded();

    const row = list.querySelector<HTMLElement>(`[data-ticket="${T(15, "docs")}"]`)!;
    await userEvent.click(within(row).getByRole("button", { name: /^TICK-015 Docs/ }));

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
  });

  it("N done ▸ shows the done ones with l or a click, and h folds them", async () => {
    const { list } = await expanded();

    await userEvent.keyboard("jjjjjj");
    expect(selectedRow()).toBe("1 done");
    expect(hints()).toContain("l show done");
    await userEvent.keyboard("l");
    expect(rowsOf(list).slice(-2)).toEqual(["1 done", "TICK-013"]);
    expect(selectedRow()).toBe("1 done");
    await userEvent.keyboard("j");
    expect(selectedRow()).toBe("TICK-013");
    await userEvent.keyboard("h");
    expect(rowsOf(list).at(-1)).toBe("1 done");
    expect(selectedRow()).toBe("1 done");
    expect(screen.getByRole("list", { name: "Tickets of CSV import" })).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: /^1 done/ }));
    expect(rowsOf(list).at(-1)).toBe("TICK-013");
    await userEvent.click(screen.getByRole("button", { name: /^1 done/ }));
    expect(rowsOf(list).at(-1)).toBe("1 done");
  });

  it("a done list opened stays open until the app quits, across leaving BOARD and coming back", async () => {
    await expanded();
    await userEvent.click(screen.getByRole("button", { name: /^1 done/ }));
    expect(rowsOf(screen.getByRole("list", { name: "Tickets of CSV import" })).at(-1)).toBe("TICK-013");

    await userEvent.keyboard("{Escape} 4");
    await waitFor(() => expect(appMode()).toHaveTextContent("TODAY"));
    await userEvent.keyboard(" 2");
    await waitFor(() => expect(card("CSV import")).toBeTruthy());
    await userEvent.keyboard("ll");
    expect(selectedTitle()).toBe("CSV import");
    await userEvent.keyboard("l");

    expect(rowsOf(screen.getByRole("list", { name: "Tickets of CSV import" })).at(-1)).toBe("TICK-013");
  });

  it("caps its open rows at 8, then +N more · Pipeline i, which opens the Pipeline", async () => {
    const more = Object.fromEntries(
      Array.from({ length: 5 }, (_, i) => [T(20 + i, `more-${i}`), ticket(20 + i, `More ${i}`, "status: todo\n")]),
    );
    const { list } = await expanded(more);

    expect(rowsOf(list)).toHaveLength(8 + 2);
    const link = within(list).getByRole("button", { name: /\+2 more/ });
    expect(link).toHaveTextContent("+2 more · Pipeline i");
    expect(link).toHaveAttribute("data-action", "card.pipeline");
    await userEvent.keyboard("jjjjjjjjj");
    expect(selectedRow()).toBe("+2 more");
    await userEvent.keyboard("{Enter}");
    expect(await screen.findByRole("region", { name: /Pipeline/ })).toBeInTheDocument();
  });

  it("shows each open ticket's wave, and says why one has none", async () => {
    const { list } = await expanded({ [T(16, "export")]: ticket(16, "Export", "status: todo\nblocked_by: [TICK-099]\n") });

    const wave = (n: number, slug: string) => within(list.querySelector<HTMLElement>(`[data-ticket="${T(n, slug)}"]`)!).getByTestId("wave");
    expect(wave(10, "parse")).toHaveTextContent("W1");
    expect(wave(14, "import")).toHaveTextContent("W2");
    expect(wave(14, "import")).toHaveAttribute("title", "Wave 2: can be built side by side with the plan's other wave 2 tickets");
    expect(wave(16, "export")).toHaveTextContent("no wave");
    expect(wave(16, "export")).toHaveAttribute("title", "No wave: blocked_by names TICK-099, which isn't a ticket of this plan");
  });
});

describe("a comfortable card's rows on a narrow column", () => {
  it("wrap to a second line instead of clipping: the kind and count, project · agent · age, the pills", async () => {
    fakeBackend(
      { ...planPages(), "inbox/triage.md": "---\ntype: plan\nstatus: todo\nstage: needs-triage\n---\n# A plan to triage\n" },
      { mode: "plan" },
    );
    render(App);
    await waitFor(() => expect(card("A plan to triage")).toBeTruthy());

    const c = card("A plan to triage");
    expect(within(c).getByTestId("kind")).toHaveClass("flex-wrap");
    expect(within(c).getByTestId("kind")).not.toHaveClass("h-4");
    expect(within(c).getByTestId("meta")).toHaveClass("flex-wrap");
    expect(within(c).getByTestId("meta")).not.toHaveClass("truncate");
    const pills = within(c).getByTestId("pills");
    expect(pills).toHaveClass("flex-wrap");
    for (const pill of [within(c).getByTestId("unfiled"), within(c).getByTestId("stage")]) expect(pill).toHaveClass("pill-wrap");
    expect(within(c).getByTestId("stage")).toHaveTextContent("needs-triage");
  });
});
