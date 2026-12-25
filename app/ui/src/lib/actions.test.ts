// The action registry: every action with a key can also be clicked
// somewhere, and every click place in the UI names an action that exists.
import { describe, expect, it } from "vitest";
import { defaultSettings, fakeCatalog } from "../test-fakes";
import { LEADER_PLACES, PLACES, SCOPES, WINDOW_KEYS, allActions, isAction, runAction, scopedItem } from "./actions";
import { leaderLabels } from "./leader";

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
    patterns.flatMap((p) => [...text.matchAll(p)].map((m) => ({ file, id: m[1] }))).filter((p) => !/\.(ts|svelte|md)$/.test(p.id)),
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
