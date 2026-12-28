// The action registry: every action with a key can also be clicked
// somewhere, every click place in the UI names an action that exists, and
// each screen, rendered with its menus open, has a click place
// (`data-action`, or a footer key hint) for every action declared there.
import { render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "../App.svelte";
import { defaultSettings, fakeBackend, fakeCatalog } from "../test-fakes";
import { LEADER_PLACES, PLACES, type Place, SCOPES, WINDOW_KEYS, allActions, isAction, runAction, scopedItem } from "./actions";
import { leaderLabels } from "./leader";
import { hintKeys } from "./press";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const labels = leaderLabels(fakeCatalog());
const all = allActions(labels, defaultSettings().keys);

/** The UI's sources: every component, and the shell. */
const sources = {
  ...import.meta.glob<string>("./**/*.svelte", { query: "?raw", import: "default", eager: true }),
  ...import.meta.glob<string>("../App.svelte", { query: "?raw", import: "default", eager: true }),
};

/** The action ids the UI's click places name: `data-action`, menu items' `action:`, and `<scope>.<action>` literals. */
function clickPlaces(): { file: string; id: string }[] {
  const scopes = SCOPES.map((s) => s.id).join("|");
  const patterns = [
    /data-action="([^"{}]+)"/g,
    /\baction: "([^"]+)"/g,
    new RegExp(`["'\`]((?:${scopes})\\.[a-z0-9-]+)["'\`]`, "g"),
  ];
  return Object.entries(sources).flatMap(([file, text]) =>
    patterns
      .flatMap((p) => [...text.matchAll(p)].flatMap((m) => m[1].split(/\s+/).map((id) => ({ file, id }))))
      .filter((p) => !/\.(ts|svelte|md)$/.test(p.id)),
  );
}

describe("the action registry", () => {
  it("has every key: slate-core's leader actions, the global and window keys, every view's table", () => {
    expect(Object.keys(labels.actions).every((a) => all.some((x) => x.id === a))).toBe(true);
    expect(all.find((a) => a.id === "zen")).toMatchObject({ label: "Zen", keys: ["SPC z"] });
    expect(all.find((a) => a.id === "quick-switcher")?.keys).toEqual(["SPC f f", "⌘P"]);
    expect(all.find((a) => a.id === "board.view")).toMatchObject({ label: "view", keys: ["v"] });
    expect(all.find((a) => a.id === "review.accept-hunk")).toMatchObject({ keys: ["ga"] });
    expect(all.find((a) => a.id === "grill.accept")).toMatchObject({ keys: ["<c-y>"] });
  });

  it("fails when an action with a key has no click place", () => {
    const missing = all.filter((a) => a.keys.length && !a.places.length).map((a) => a.id);
    expect(missing).toEqual([]);
  });

  it("names only real places, and every leader action slate-core has gets some", () => {
    for (const a of all) for (const p of a.places) expect(PLACES, `${a.id} → ${p}`).toHaveProperty(p);
    for (const name of Object.keys(labels.actions)) expect(LEADER_PLACES[name]?.length, name).toBeGreaterThan(0);
  });

  it("a scope's places are for its own actions (a stale one fails)", () => {
    for (const s of SCOPES) {
      const actions = new Set(s.rows.map((r) => r.action));
      for (const a of Object.keys(s.places)) expect(actions.has(a), `${s.id}.${a}`).toBe(true);
    }
    for (const w of WINDOW_KEYS) expect(w.places.length, w.id).toBeGreaterThan(0);
  });

  it("fails when a click place in the UI names no action", () => {
    const places = clickPlaces();
    expect(places.length).toBeGreaterThan(10);
    const unknown = places.filter((p) => !isAction(p.id, labels));
    expect(unknown).toEqual([]);
    expect(isAction("board.view", labels)).toBe(true);
    expect(isAction("board.nothing", labels)).toBe(false);
    expect(isAction("nothing", labels)).toBe(false);
  });

  it("runs a leader action's handler, and presses a view action's key from where it was clicked", () => {
    const ran: string[] = [];
    expect(runAction("zen", { leader: { zen: () => ran.push("zen") } })).toBe(true);
    const row = document.createElement("button");
    document.body.append(row);
    row.addEventListener("keydown", (e) => ran.push(e.key));
    expect(runAction("write-sidebar.rename", { leader: {}, from: row })).toBe(true);
    scopedItem("review.accept-hunk", () => row).run();
    expect(ran).toEqual(["zen", "r", "g", "a"]);
    expect(runAction("board.nothing", { leader: {} })).toBe(false);
    row.remove();
  });
});

const PLAN = "plans/v1/plan.md";
const pages = (): Record<string, string> => ({
  [PLAN]: "---\ntype: plan\nstate: draft\n---\n# Plan v1\n\n* [ ] Build it [status: in-progress]\n",
  "plans/v1/tickets/TICK-001.md": "---\ntype: ticket\nstate: doing\n---\n# TICK-001\n",
  "notes/ideas.md": "---\nstatus: todo\n---\n# Ideas\n",
  "inbox/loose.md": "---\nstatus: todo\n---\n# Loose\n",
  "todo.md": "* [ ] Buy milk\n",
});

const cardOf = (title: string) =>
  waitFor(() => {
    const card = [...document.querySelectorAll<HTMLElement>("[data-card]")].find((c) => c.querySelector("[data-card-title]")?.textContent?.trim() === title);
    if (!card) throw new Error(`no card ${title} in ${[...document.querySelectorAll("[data-card-title]")].map((c) => c.textContent?.trim())}`);
    return card;
  });

/** The actions declared in `place` (of `scopes`, when given) with no matching click place under `root`. */
function missing(root: ParentNode, place: Place, scopes?: string[]): string[] {
  const actions = new Set([...root.querySelectorAll("[data-action]")].flatMap((e) => e.getAttribute("data-action")!.split(/\s+/)));
  const keys = new Set([...root.querySelectorAll("[data-keys]")].map((e) => e.getAttribute("data-keys")));
  // A footer cut to its first keys ends in `? more`, which lists the rest.
  const more = [...root.querySelectorAll("[data-keys='?']")].some((e) => e.getAttribute("title") === "more (?)");
  const inFooter = (a: (typeof all)[number]) => more || a.keys.some((k) => hintKeys(k).some((h) => keys.has(h)));
  return all
    .filter((a) => a.places.includes(place) && (!scopes || scopes.includes(a.scope)))
    .filter((a) => !actions.has(a.id) && !(place === "footer" && inFooter(a)))
    .map((a) => a.id);
}

async function openMenus(...names: string[]): Promise<Element[]> {
  const menus: Element[] = [];
  for (const name of names) {
    await userEvent.click(screen.getByRole("button", { name }));
    const menu = await screen.findByRole("menu");
    menus.push(menu.cloneNode(true) as Element);
    await userEvent.keyboard("{Escape}");
  }
  return menus;
}

describe("every declared click place is on screen", () => {
  it("WRITE: the title bar and the Page header", async () => {
    fakeBackend(pages(), { page: PLAN });
    render(App);
    await screen.findByRole("button", { name: "Close Page" });
    await screen.findByRole("button", { name: /^Run ▸/ });
    const menus = await openMenus("Find", "Copy", "More Page actions");
    const root = document.createElement("div");
    root.append(document.body.cloneNode(true), ...menus);
    expect(missing(root, "title-bar")).toEqual([]);
    // Back shows only after a Page is opened from a view: the Board test opens one.
    // Build anyway shows only on a ticket in Doing with no agent heard (RunButton.test.ts).
    expect(missing(root, "write-header").filter((a) => a !== "jump-back" && a !== "card-menu.anyway")).toEqual([]);
  });

  it("BOARD: the Board's footer and buttons, a card's menu; WRITE's Back after opening a card", async () => {
    fakeBackend(pages(), { mode: "plan" });
    render(App);
    const card = await cardOf("Ideas");
    expect(missing(document.body, "button", ["board"])).toEqual([]);
    // The card keys are the selected card's: each column's first card in turn (a plan, a ticket, a plain Page).
    const footers = document.createElement("div");
    for (let i = 0; i < 5; i++) {
      footers.append(document.querySelector("[aria-label='Board keys']")!.parentElement!.cloneNode(true));
      await userEvent.keyboard("l");
    }
    await userEvent.keyboard("{Escape}");
    expect(missing(footers, "footer", ["board", "card"])).toEqual([]);

    // Menus on a plain Page, a plan, a ticket (Run), an Unfiled Page (File) and a todo (Make plan, Grill).
    const menus = document.createElement("div");
    const menuOn = async (title: string) => {
      await userEvent.pointer({ keys: "[MouseRight]", target: await cardOf(title) });
      menus.append((await screen.findByRole("menu")).cloneNode(true));
      await userEvent.keyboard("{Escape}");
    };
    for (const title of ["Ideas", "Plan v1", "TICK-001", "Loose"]) await menuOn(title);
    await userEvent.keyboard("v");
    await menuOn("Buy milk");
    await userEvent.keyboard("vv");
    // Build anyway: only on a ticket in Doing with no agent heard (Board.test.ts covers it).
    expect(missing(menus, "card-menu", ["card", "card-menu"]).filter((a) => a !== "card-menu.anyway")).toEqual([]);

    await userEvent.click(card);
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(document.querySelector('[data-action~="jump-back"]')).not.toBeNull());
  });

  it("BOARD: an expanded plan card's rows, their buttons and the hint line", async () => {
    fakeBackend(
      {
        [PLAN]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Plan v1\n",
        "plans/v1/tickets/TICK-001.md": "---\ntype: ticket\nstatus: todo\n---\n# TICK-001: A\n",
        "plans/v1/tickets/TICK-002.md": "---\ntype: ticket\nstatus: todo\nblocked_by: [TICK-001]\n---\n# TICK-002: B\n",
        "plans/v1/tickets/TICK-003.md": "---\ntype: ticket\nstatus: done\ndone: 2026-12-22\n---\n# TICK-003: C\n",
      },
      { mode: "plan" },
    );
    render(App);
    await cardOf("Plan v1");
    await userEvent.keyboard("ll");
    await userEvent.keyboard("l");
    const list = await screen.findByRole("list", { name: "Tickets of Plan v1" });
    // Build in a worktree shows only on a ready row while another ticket builds (InProgress.test.ts).
    expect(missing(list, "button", ["plan-row"]).filter((a) => a !== "plan-row.worktree")).toEqual([]);
    expect(missing(list, "row", ["plan-row"])).toEqual([]);
    // Each row's keys in the hint line: a ticket to build, a blocked one, "1 done".
    const footers = document.createElement("div");
    for (let i = 0; i < 3; i++) {
      await userEvent.keyboard("j");
      footers.append(document.querySelector("[aria-label='Card keys']")!.cloneNode(true));
    }
    expect(missing(footers, "footer", ["plan-row"]).filter((a) => a !== "plan-row.worktree")).toEqual([]);
  });

  it("TODAY: its footer and buttons, a row's menu", async () => {
    fakeBackend(pages(), { mode: "today" });
    render(App);
    await screen.findByText("Buy milk");
    expect(missing(document.body, "footer", ["today"])).toEqual([]);
    expect(missing(document.body, "button", ["today"])).toEqual([]);
    await userEvent.pointer({ keys: "[MouseRight]", target: screen.getByText("Buy milk").closest("button")! });
    const menu = await screen.findByRole("menu");
    expect(missing(menu, "today-menu", ["today"])).toEqual([]);
  });
});
