// INSIGHTS (TICK-020): the six tiles, their keys and clicks, empty states,
// drilling into a tile and opening what is behind it, the range and the
// Spaces, and the weekly review. slate-core's `insights` and
// `weekly_review` are faked here; their numbers are tested in Rust.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import type { Insights } from "./lib/api";
import { emptyInsights, fakeBackend, spaceInfo, type FakeOptions } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const T1 = "projects/slate/tickets/TICK-001.md";
const T2 = "projects/slate/tickets/TICK-002.md";

/** Numbers as slate-core would give them for `days` and `space`. */
function sample(days: number, space: string | null): Insights {
  const out = emptyInsights(days, space ? [space] : ["notes", "work"]);
  out.throughput.days[out.throughput.days.length - 1].count = 2;
  out.throughput.days[0].count = 1;
  out.throughput.total = 3;
  out.throughput.per_day = 0.2;
  out.throughput.best = { date: out.to, count: 2 };
  out.throughput.items = [
    { space: "notes", path: T1, line: null, title: "TICK-001: Schema", detail: "Dec 24" },
    { space: "notes", path: "inbox/cards.md", line: 3, title: "Write docs", detail: "Dec 24" },
    { space: "work", path: "t/TICK-009.md", line: null, title: "TICK-009: Elsewhere", detail: "Dec 11" },
  ];
  out.cycle = {
    ...out.cycle,
    count: 2,
    median: 2.4,
    p90: 6.1,
    earlier: 3.8,
    change_pct: -37,
    items: [{ space: "notes", path: T2, line: null, title: "TICK-002: Login", detail: "6.1d" }],
  };
  out.grill = { rounds: 11, closed: 9, open_rounds: 2, questions: 47, answered: 41, accepted: 30, avg_hours: 3.2, items: [] };
  out.edits = {
    claude: 1284,
    you: 786,
    groups: [
      { label: "all Pages", claude: 1284, you: 786 },
      { label: "plans", claude: 71, you: 29 },
      { label: "tickets", claude: 58, you: 42 },
      { label: "notes", claude: 24, you: 76 },
    ],
    items: [],
  };
  out.stale = { days: 7, items: [{ space: "notes", path: T2, line: null, title: "TICK-002: Login", detail: "19d" }] };
  out.projects = {
    rows: [{ project: "slate", open: 9, in_progress: 3, blocked: 1, done: 18 }],
    total: { project: "total", open: 9, in_progress: 3, blocked: 1, done: 18 },
    items: [],
  };
  return out;
}

const PAGES = { [T1]: "# TICK-001: Schema\n", [T2]: "# TICK-002: Login\n", "inbox/cards.md": "# Cards\n\n* [x] Write docs\n" };

async function insights(options: FakeOptions = {}) {
  const backend = fakeBackend(
    { ...PAGES },
    { mode: "insights", insights: sample, spaces: [spaceInfo("notes", { default: true }), spaceInfo("work")], ...options },
  );
  render(App);
  await screen.findByText("Done per day");
  return backend;
}

const view = () => document.querySelector<HTMLElement>("[data-pane=view]")!;
const tile = (n: number) => document.querySelector<HTMLElement>(`[data-tile="${n}"]`)!;
const press = (key: string) => fireEvent.keyDown(document.activeElement ?? view(), { key });
const appMode = () => screen.getByTestId("status-app-mode");

describe("INSIGHTS", () => {
  it("shows six numbered tiles drawn from slate-core's numbers, each chart with a text equivalent", async () => {
    const backend = await insights();
    expect(backend.of("insights").at(-1)?.args).toEqual({ days: 14, space: null });

    for (const [n, title] of ["Done per day", "Cycle time", "Grill rounds answered", "Claude vs you edits", "Stale work", "Per project"].entries()) {
      expect(within(tile(n + 1)).getByText(title)).toBeInTheDocument();
    }
    expect(screen.getByText("Dec 11 – Dec 24 · all 2 Spaces")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: /^Done per day: Dec 11 1, Dec 12 0, .* Dec 24 2$/ })).toBeInTheDocument();
    expect(screen.getByTestId("cycle-median")).toHaveTextContent("2.4d");
    expect(tile(2)).toHaveTextContent("down 37% from 3.8d six weeks ago");
    expect(screen.getByRole("img", { name: /^Median cycle time by week: w47 none/ })).toBeInTheDocument();
    expect(tile(3)).toHaveTextContent("9 / 11");
    expect(screen.getByRole("img", { name: "41 of 47 questions answered (87%), 30 suggestions accepted" })).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "plans: Claude 71 lines (71%), you 29 lines (29%)" })).toBeInTheDocument();
    expect(tile(4)).toHaveTextContent("Claude 1,284 lines");
    expect(tile(5)).toHaveTextContent(/TICK-002: Login\s*19d/);
    expect(within(tile(6)).getByRole("table")).toHaveTextContent("slate93118");
    expect(Array.from(within(tile(6)).getAllByRole("columnheader")).map((h) => h.textContent)).toEqual(["project", "open", "doing", "blocked", "done 14d"]);
  });

  it("says what each empty tile means", async () => {
    fakeBackend({}, { mode: "insights" });
    render(App);
    expect(await screen.findByText("No cards or tasks done in these 14 days.")).toBeInTheDocument();
    expect(screen.getByText("No card went from Doing to Done in these 14 days.")).toBeInTheDocument();
    expect(screen.getByText("No grill rounds open or answered in these 14 days.")).toBeInTheDocument();
    expect(screen.getByText("No changes by you or Claude in History in these 14 days.")).toBeInTheDocument();
    expect(screen.getByText("Nothing stale: every open card and task changed in the last 7 days.")).toBeInTheDocument();
    expect(screen.getByText("No cards or tasks open or done in these 14 days.")).toBeInTheDocument();
  });

  it("1-6 pick a tile and <cr> drills in: the Cards behind it, j/k and <cr> open one in WRITE at its line, <esc> back", async () => {
    await insights();
    view().focus();
    press("3");
    expect(tile(3)).toHaveAttribute("aria-current", "true");
    press("1");
    press("Enter");

    const behind = await screen.findByRole("region", { name: "Behind Done per day" });
    expect(within(behind).getByText("3 items behind it")).toBeInTheDocument();
    expect(document.querySelector("[data-item='0']")).toHaveClass("selected");
    press("j");
    expect(document.querySelector("[data-item='1']")).toHaveClass("selected");
    press("Enter");

    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    await waitFor(() => expect(screen.getByRole("textbox")).toHaveTextContent("Write docs"));
    // <C-o> comes back to the drilled tile.
    await userEvent.keyboard("{Control>}o{/Control}");
    await waitFor(() => expect(appMode()).toHaveTextContent("INSIGHTS"));
    expect(await screen.findByRole("region", { name: "Behind Done per day" })).toBeInTheDocument();
    view().focus();
    press("Escape");
    expect(screen.queryByRole("region", { name: "Behind Done per day" })).toBeNull();
    expect(tile(2)).toBeInTheDocument();
  });

  it("a click drills into a tile and a click on an item opens it; a stale Card opens from its tile", async () => {
    const backend = await insights();
    await userEvent.click(within(tile(2)).getByText("Cycle time"));
    const behind = await screen.findByRole("region", { name: "Behind Cycle time" });
    await userEvent.click(within(behind).getByRole("button", { name: /TICK-002: Login/ }));
    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    expect(backend.of("read_page").at(-1)?.args).toMatchObject({ path: T2 });

    await userEvent.keyboard(" ti");
    await screen.findByRole("region", { name: "Behind Cycle time" });
    await userEvent.click(within(view()).getByRole("button", { name: /Overview/ }));
    await userEvent.click(within(tile(5)).getByRole("button", { name: /TICK-002: Login/ }));
    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
  });

  it("an item in another Space opens through its slate:// link", async () => {
    const backend = await insights();
    view().focus();
    press("Enter");
    await userEvent.click(await screen.findByRole("button", { name: /TICK-009: Elsewhere/ }));
    expect(backend.of("open_link").at(-1)?.args).toEqual({ link: "slate://work/open/t/TICK-009.md" });
  });

  it("gp (or the to PLAN button) goes to the Board from a drilled tile", async () => {
    await insights();
    view().focus();
    press("Enter");
    await screen.findByRole("region", { name: "Behind Done per day" });
    press("g");
    press("p");
    await waitFor(() => expect(appMode()).toHaveTextContent("PLAN"));

    await userEvent.keyboard(" ti");
    await screen.findByRole("region", { name: "Behind Done per day" });
    await userEvent.click(screen.getByRole("button", { name: /^to PLAN/ }));
    await waitFor(() => expect(appMode()).toHaveTextContent("PLAN"));
  });

  it("[ ] and the range buttons change the range, R and Refresh read again", async () => {
    const backend = await insights();
    view().focus();
    press("]");
    await waitFor(() => expect(backend.of("insights").at(-1)?.args).toEqual({ days: 30, space: null }));
    press("[");
    press("[");
    await waitFor(() => expect(backend.of("insights").at(-1)?.args).toEqual({ days: 7, space: null }));
    expect(within(screen.getByRole("group", { name: "Range" })).getByRole("button", { name: "7d" })).toHaveAttribute("aria-pressed", "true");

    await userEvent.click(within(screen.getByRole("group", { name: "Range" })).getByRole("button", { name: "90d" }));
    await waitFor(() => expect(backend.of("insights").at(-1)?.args).toEqual({ days: 90, space: null }));
    expect(screen.getByText("Sep 26 – Dec 24 · all 2 Spaces")).toBeInTheDocument();

    const before = backend.of("insights").length;
    view().focus();
    press("R");
    await waitFor(() => expect(backend.of("insights").length).toBe(before + 1));
    await userEvent.click(screen.getByRole("button", { name: "Refresh" }));
    await waitFor(() => expect(backend.of("insights").length).toBe(before + 2));
  });

  it("the sidebar lists dashboards, the range and the Spaces, each clickable", async () => {
    const backend = await insights();
    const dashboards = await screen.findByRole("list", { name: "Dashboards" });
    expect(within(dashboards).getAllByRole("button").map((b) => b.textContent?.trim())).toEqual([
      "Overview",
      "Throughput",
      "Cycle time",
      "Grill rounds",
      "Claude vs you",
      "Stale work",
      "Projects",
      "Weekly review SPC t w",
    ]);
    await userEvent.click(within(dashboards).getByRole("button", { name: "Stale work" }));
    expect(await screen.findByRole("region", { name: "Behind Stale work" })).toBeInTheDocument();
    await userEvent.click(within(dashboards).getByRole("button", { name: "Overview" }));
    expect(screen.queryByRole("region", { name: "Behind Stale work" })).toBeNull();

    await userEvent.click(within(screen.getByRole("group", { name: "Sidebar range" })).getByRole("button", { name: "30d" }));
    await waitFor(() => expect(backend.of("insights").at(-1)?.args).toEqual({ days: 30, space: null }));

    const spaces = screen.getByRole("list", { name: "Spaces" });
    expect(within(spaces).getAllByRole("button").map((b) => b.textContent?.trim())).toEqual(["all Spaces", "notes", "work"]);
    await userEvent.click(within(spaces).getByRole("button", { name: "work" }));
    await waitFor(() => expect(backend.of("insights").at(-1)?.args).toEqual({ days: 30, space: "work" }));
    expect(await screen.findByText("Nov 25 – Dec 24 · work")).toBeInTheDocument();
  });

  it("SPC t w, the Weekly review button and the sidebar entry write this week's page once and open it", async () => {
    const backend = await insights();
    await userEvent.click(within(view()).getByRole("button", { name: "Weekly review" }));
    await waitFor(() => expect(appMode()).toHaveTextContent("WRITE"));
    expect(backend.pages["reviews/weekly/2026-W52.md"]).toContain("# Weekly review: 2026-W52");
    expect(await screen.findByText("Wrote this week's review: reviews/weekly/2026-W52.md")).toBeInTheDocument();

    // Edited afterwards; SPC t w again opens it as it is.
    backend.pages["reviews/weekly/2026-W52.md"] = "# Mine\n";
    await userEvent.keyboard(" ti");
    await screen.findByText("Done per day");
    view().focus();
    await userEvent.keyboard(" tw");
    expect(await screen.findByText("This week's review is already there: opened it as it is")).toBeInTheDocument();
    expect(backend.pages["reviews/weekly/2026-W52.md"]).toBe("# Mine\n");
    expect(backend.of("weekly_review")).toHaveLength(2);

    await userEvent.keyboard(" ti");
    await userEvent.click(within(await screen.findByRole("list", { name: "Dashboards" })).getByRole("button", { name: /Weekly review/ }));
    await waitFor(() => expect(backend.of("weekly_review")).toHaveLength(3));
  });

  it("a refused read says why", async () => {
    const backend = fakeBackend({}, { mode: "insights" });
    backend.fail("insights", "the folder of Space `notes` can't be read");
    render(App);
    expect(await screen.findByText("the folder of Space `notes` can't be read")).toBeInTheDocument();
  });
});
