import { describe, expect, it } from "vitest";
import type { Card, RepoStatus } from "../api";
import { planOf, prLabel, repoBadge, repoBits } from "./repo";

const NOW = 1_800_000_000;

const status = (s: Partial<RepoStatus>): RepoStatus => ({
  repo: "/r",
  flow: "stacked",
  base: "main",
  branch: "feat/a",
  exists: true,
  checked_out: false,
  ahead: 0,
  behind: 0,
  dirty: 0,
  last_commit: null,
  commits: [],
  pr: null,
  ...s,
});

describe("repoBits", () => {
  it("a stacked branch: ahead/behind, uncommitted, PR and CI, then its last commit", () => {
    const bits = repoBits(
      status({
        ahead: 2,
        behind: 1,
        dirty: 3,
        checked_out: true,
        last_commit: { short: "a5bed79", subject: "TICK-001: two", time: NOW - 2 * 3600 },
        pr: { number: 12, state: "open", url: "https://x/12", checks: "failing" },
      }),
      NOW,
    );
    expect(bits.map((b) => [b.key, b.text, b.tone ?? null])).toEqual([
      ["branch", "feat/a", null],
      ["sync", "↑2 ↓1", null],
      ["dirty", "3 uncommitted", "warn"],
      ["pr", "PR #12 open", null],
      ["ci", "CI failing", "bad"],
      ["commit", "a5bed79 TICK-001: two · 2h", null],
    ]);
  });

  it("a branch not made yet says so and nothing else", () => {
    expect(repoBits(status({ exists: false }), NOW).map((b) => b.text)).toEqual(["feat/a", "no branch yet"]);
  });

  it("trunk: the base branch and the ticket's commits on it", () => {
    const bits = repoBits(
      status({
        flow: "trunk",
        branch: "main",
        commits: [
          { short: "b", subject: "TICK-017: more", time: NOW - 60 },
          { short: "a", subject: "TICK-017: start", time: NOW - 600 },
        ],
        last_commit: { short: "b", subject: "TICK-017: more", time: NOW - 60 },
      }),
      NOW,
    );
    expect(bits.map((b) => b.text)).toEqual(["main", "2 commits", "b TICK-017: more · 1m"]);
    expect(repoBits(status({ flow: "trunk", branch: "main" }), NOW).map((b) => b.text)).toEqual(["main", "no commits yet"]);
  });

  it("CI passing is good, pending is quiet, none is left out", () => {
    const ci = (checks: "passing" | "pending" | "none") =>
      repoBits(status({ pr: { number: 1, state: "draft", url: "u", checks } }), NOW).find((b) => b.key === "ci");
    expect(ci("passing")).toMatchObject({ text: "CI passing", tone: "good" });
    expect(ci("pending")).toMatchObject({ text: "CI pending" });
    expect(ci("none")).toBeUndefined();
  });
});

describe("repoBadge", () => {
  it("is the one bit a compact card shows: failing CI, else uncommitted files, else the PR, else where the branch is", () => {
    const pr = (checks: "passing" | "failing" | "pending") => ({ number: 7, state: "open" as const, url: "u", checks });
    expect(repoBadge(status({ dirty: 2, pr: pr("failing") }))).toEqual({ key: "ci", text: "CI failing", tone: "bad" });
    expect(repoBadge(status({ dirty: 2, pr: pr("passing") }))).toEqual({ key: "dirty", text: "2 uncommitted", tone: "warn" });
    expect(repoBadge(status({ pr: pr("passing") }))).toEqual({ key: "pr", text: "PR #7 open", tone: "good" });
    expect(repoBadge(status({ pr: pr("pending") }))).toEqual({ key: "pr", text: "PR #7 open" });
    expect(repoBadge(status({ ahead: 3 }))).toEqual({ key: "sync", text: "↑3" });
    expect(repoBadge(status({ exists: false }))).toEqual({ key: "none", text: "no branch yet" });
    expect(repoBadge(status({ flow: "trunk", branch: "main" }))?.text).toBe("no commits yet");
    expect(repoBadge(status({}))).toEqual({ key: "branch", text: "feat/a" });
  });
});

describe("prLabel", () => {
  it("names the PR and its state", () => {
    expect(prLabel({ number: 4, state: "merged", url: "u", checks: "none" })).toBe("PR #4 merged");
  });
});

describe("planOf", () => {
  const card = (kind: string, path: string, plan: string | null): Card =>
    ({ kind, path, page: { plan } }) as unknown as Card;
  it("a plan is its own; a ticket, round or spec its plan's; a todo none", () => {
    expect(planOf(card("plan", "p/plan.md", null))).toBe("p/plan.md");
    expect(planOf(card("ticket", "p/tickets/T.md", "p/plan.md"))).toBe("p/plan.md");
    expect(planOf(card("note", "n.md", null))).toBeNull();
    expect(planOf({ kind: null, path: "todo.md" } as unknown as Card)).toBeNull();
  });
});
