import { describe, expect, it } from "vitest";
import type { Activity, Presence } from "../api";
import { pageBadge } from "./agents.svelte";

const NOW = 10_000;
const act = (session: string, state: Activity["state"], page = "plans/v1/plan.md", agent: Activity["agent"] = "claude"): Activity => ({ session, agent, space: "notes", page, state, at: NOW - 30 });
const wrote = (client: string, path: string, at: number): Presence => ({ id: client, client, last_seen: at, pages: [{ space: "notes", path, at }] });

describe("a Page's agent badge", () => {
  it("says working mid-turn and waiting once the turn ended", () => {
    expect(pageBadge([act("s1", "working")], [], "notes", "plans/v1/plan.md", NOW)).toMatchObject({ state: "working", text: "Claude · working" });
    expect(pageBadge([act("s1", "waiting")], [], "notes", "plans/v1/plan.md", NOW)).toMatchObject({ state: "waiting", text: "Claude · waiting" });
  });

  it("prefers working when one session works and another waits", () => {
    expect(pageBadge([act("s1", "waiting"), act("s2", "working", "plans/v1/plan.md", "opencode")], [], "notes", "plans/v1/plan.md", NOW)?.text).toBe("OpenCode · working");
  });

  it("wins over presence; with no activity on the Page, presence says who edited it and when", () => {
    const presence = [wrote("claude-code", "plans/v1/plan.md", NOW - 120), wrote("opencode", "idea.md", NOW - 60)];
    expect(pageBadge([act("s1", "waiting")], presence, "notes", "plans/v1/plan.md", NOW)?.text).toBe("Claude · waiting");
    expect(pageBadge([act("s1", "working", "other.md")], presence, "notes", "plans/v1/plan.md", NOW)).toMatchObject({ state: "edited", text: "Claude · edited 2m ago" });
    expect(pageBadge([], presence, "notes", "idea.md", NOW)?.text).toBe("OpenCode · edited 1m ago");
  });

  it("is nothing for a Page no session is on, or another Space's", () => {
    expect(pageBadge([act("s1", "working")], [], "notes", "idea.md", NOW)).toBeNull();
    expect(pageBadge([act("s1", "working")], [], "work", "plans/v1/plan.md", NOW)).toBeNull();
  });
});
