// BOARD: the Board's header (TICK-035). Quiet by default: the title, the
// count, Add, Compact and one Filters button. Filters opens a popover with
// the view, project, Done window, kind, agent, Recently modified and No
// project; each filter that is set shows as a removable chip by the title.
// The keys stay: v, /, D, r, u. A click on a chip opens Filters on that filter.
import { screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { board, openFilters, titles } from "./Plan.fixture";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const header = () => screen.getByTestId("board-header");
const popover = () => document.getElementById("board-filters")!;
/** Each chip's text with its ×, as the header shows it. */
const chips = () => {
  const set = within(header()).queryByRole("group", { name: "Filters set" });
  return set ? within(set).getAllByRole("button", { name: /^Filter: / }).map((c) => `${c.textContent?.trim()} ×`) : [];
};

describe("the Board's header", () => {
  it("opens on Agent, every project, Done this week: the title, the count, Add, Compact and Filters, and no chips", async () => {
    const backend = await board();

    expect(backend.of("board")[0].args.filter).toEqual({ project: null, agent: null, kind: null, done: "this-week", view: "agent" });
    expect(within(header()).getByText("Board")).toBeInTheDocument();
    expect(within(header()).getByTestId("board-count")).toHaveTextContent(/^6 open · 2 done$/);
    const shown = within(header())
      .getAllByRole("button")
      .map((b) => b.getAttribute("aria-label") ?? b.textContent?.trim());
    expect(shown).toEqual(["Add", "Compact cards", "Filters"]);
    expect(chips()).toEqual([]);
    expect(popover()).not.toBeVisible();
  });

  it("Filters opens a popover holding the view, project, Done window, kind, agent, Recently modified and No project", async () => {
    await board();

    await openFilters();
    expect(popover()).toBeVisible();
    const p = within(popover());
    expect(p.getAllByRole("button").map((b) => b.textContent?.trim())).toEqual(["Agent", "Personal", "All"]);
    for (const name of ["Project", "Done", "Kind", "Agent"]) expect(p.getByRole("combobox", { name })).toBeInTheDocument();
    expect(p.getByRole("combobox", { name: "Done" })).toHaveValue("this-week");
    expect(p.getByRole("checkbox", { name: "Recently modified" })).not.toBeChecked();
    expect(p.getByRole("checkbox", { name: "Only Pages with no project" })).not.toBeChecked();

    await userEvent.keyboard("{Escape}");
    expect(popover()).not.toBeVisible();
    expect(screen.getByRole("button", { name: /^Filters/ })).toHaveAttribute("aria-expanded", "false");
  });

  it("a set filter shows as a chip by the title; × on it takes the filter off", async () => {
    const backend = await board();

    await openFilters();
    await userEvent.selectOptions(within(popover()).getByRole("combobox", { name: "Project" }), "slate");
    await userEvent.selectOptions(within(popover()).getByRole("combobox", { name: "Done" }), "Last week");
    await waitFor(() => expect(chips()).toEqual(["slate ×", "Last week ×"]));
    expect(screen.getByRole("button", { name: /^Filters/ })).toHaveTextContent("2");

    await userEvent.click(within(header()).getByRole("button", { name: "Remove filter: slate" }));
    await waitFor(() => expect(chips()).toEqual(["Last week ×"]));
    await userEvent.click(within(header()).getByRole("button", { name: "Remove filter: Last week" }));
    await waitFor(() => expect(chips()).toEqual([]));
    expect(backend.of("board").at(-1)!.args.filter).toEqual({ project: null, agent: null, kind: null, done: "this-week", view: "agent" });
  });

  it("a click on a chip opens Filters on that filter, so it can be changed", async () => {
    await board();
    await openFilters();
    await userEvent.selectOptions(within(popover()).getByRole("combobox", { name: "Project" }), "slate");
    await userEvent.selectOptions(within(popover()).getByRole("combobox", { name: "Done" }), "Last week");
    await userEvent.keyboard("{Escape}");
    expect(popover()).not.toBeVisible();

    await userEvent.click(within(header()).getByRole("button", { name: "Filter: Last week (change it)" }));

    expect(popover()).toBeVisible();
    await waitFor(() => expect(document.activeElement).toBe(within(popover()).getByRole("combobox", { name: "Done" })));
    await userEvent.keyboard("{Escape}");
    await userEvent.click(within(header()).getByRole("button", { name: "Filter: slate (change it)" }));
    await waitFor(() => expect(document.activeElement).toBe(within(popover()).getByRole("combobox", { name: "Project" })));
    await userEvent.keyboard("{Escape}");

    // The view, Recently modified and No project chips open on their own controls too.
    await userEvent.keyboard("vru");
    await userEvent.click(within(header()).getByRole("button", { name: "Filter: Personal (change it)" }));
    await waitFor(() => expect(document.activeElement).toHaveAttribute("aria-pressed", "true"));
    await userEvent.keyboard("{Escape}");
    await userEvent.click(within(header()).getByRole("button", { name: "Filter: Recently modified (change it)" }));
    await waitFor(() => expect(document.activeElement).toHaveAttribute("aria-label", "Recently modified"));
    await userEvent.keyboard("{Escape}");
    await userEvent.click(within(header()).getByRole("button", { name: "Filter: No project (change it)" }));
    await waitFor(() => expect(document.activeElement).toHaveAttribute("aria-label", "Only Pages with no project"));
  });

  it("the keys stay: v the view, D the Done window, r Recently modified, u No project; each shows its chip", async () => {
    await board();

    await userEvent.keyboard("v");
    await waitFor(() => expect(chips()).toEqual(["Personal ×"]));
    await userEvent.keyboard("vv");
    await waitFor(() => expect(chips()).toEqual([]));
    await userEvent.keyboard("D");
    await waitFor(() => expect(chips()).toEqual(["Last week ×"]));
    await waitFor(() => expect(titles("Done")).toEqual(["Last week thing"]));
    await userEvent.keyboard("DD");
    await waitFor(() => expect(chips()).toEqual([]));
    await userEvent.keyboard("r");
    await waitFor(() => expect(chips()).toEqual(["Recently modified ×"]));
    expect(screen.getByRole("list", { name: "Recently modified" })).toBeInTheDocument();
    await userEvent.keyboard("u");
    await waitFor(() => expect(chips()).toEqual(["Recently modified ×", "No project ×"]));

    await userEvent.click(within(header()).getByRole("button", { name: "Remove filter: Recently modified" }));
    await waitFor(() => expect(screen.queryByRole("list", { name: "Recently modified" })).toBeNull());
    expect(chips()).toEqual(["No project ×"]);
  });

  it("/ opens Filters on the project; <esc> closes them and the Board's keys work again", async () => {
    await board();

    await userEvent.keyboard("/");
    await waitFor(() => expect(within(popover()).getByRole("combobox", { name: "Project" })).toHaveFocus());
    expect(popover()).toBeVisible();
    await userEvent.keyboard("{Escape}");
    expect(popover()).not.toBeVisible();
    await userEvent.keyboard("v");
    await waitFor(() => expect(chips()).toEqual(["Personal ×"]));
  });
});
