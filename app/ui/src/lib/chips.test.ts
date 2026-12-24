import { describe, expect, it } from "vitest";
import { attributesOf, chip } from "./chips";

describe("attributesOf", () => {
  it("finds the attributes of a task line with their ranges, skipping wiki links", () => {
    const line =
      "- [ ] Approve [[projects/aeris/plans/2026-01-14-auth/plan]] before Friday [status: awaiting-you] [project: aeris]";

    expect(attributesOf(line)).toEqual([
      { key: "status", value: "awaiting-you", from: 74, to: 96 },
      { key: "project", value: "aeris", from: 97, to: 113 },
    ]);
  });

  it("only reads task lines, and only after the box", () => {
    expect(attributesOf("Plain [status: blocked] text")).toEqual([]);
    expect(attributesOf("  * [x] Renew [done: 2026-12-24]")).toEqual([
      { key: "done", value: "2026-12-24", from: 14, to: 32 },
    ]);
  });

  it("skips brackets that aren't attributes", () => {
    expect(attributesOf("- [ ] Read [the docs] [Key: x] [priority: 1]")).toEqual([
      { key: "priority", value: "1", from: 31, to: 44 },
    ]);
  });
});

describe("chip", () => {
  it("colours each Card attribute from the theme's chip tokens", () => {
    expect(chip("status", "awaiting-you")).toEqual({ label: "awaiting-you", color: "var(--chips-awaiting-you)" });
    expect(chip("status", "in-progress")?.color).toBe("var(--chips-in-progress)");
    expect(chip("status", "blocked")?.color).toBe("var(--chips-blocked)");
    expect(chip("status", "someday")?.color).toBe("var(--chips-fg)");
    expect(chip("priority", "1")).toEqual({ label: "P1", color: "var(--chips-priority-1)" });
    expect(chip("priority", "3")?.color).toBe("var(--chips-priority-3)");
    expect(chip("priority", "high")).toEqual({ label: "high", color: "var(--chips-fg)" });
    expect(chip("done", "2026-12-24")).toEqual({ label: "done 2026-12-24", color: "var(--chips-done)" });
    expect(chip("project", "slate")?.color).toBe("var(--chips-project)");
    expect(chip("agent", "claude")?.color).toBe("var(--chips-agent)");
    expect(chip("kind", "ticket")).toEqual({ label: "ticket", color: "var(--chips-fg)" });
    expect(chip("id", "TICK-007")).toEqual({ label: "TICK-007", color: "var(--chips-fg)" });
  });

  it("is only for Card attributes", () => {
    expect(chip("estimate", "3")).toBeNull();
  });
});
