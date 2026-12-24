import { describe, expect, it } from "vitest";
import { attributesOf, chip, chipElement, chipHtml } from "./chips";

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
    expect(chip("status", "awaiting-you")).toEqual({
      label: "awaiting-you",
      color: "var(--chips-awaiting-you)",
      shape: "tinted",
    });
    expect(chip("status", "in-progress")?.color).toBe("var(--chips-in-progress)");
    expect(chip("status", "blocked")?.color).toBe("var(--chips-blocked)");
    expect(chip("status", "someday")?.color).toBe("var(--chips-fg)");
    expect(chip("priority", "1")).toMatchObject({ label: "P1", color: "var(--chips-priority-1)" });
    expect(chip("priority", "3")?.color).toBe("var(--chips-priority-3)");
    expect(chip("priority", "high")).toMatchObject({ label: "high", color: "var(--chips-fg)" });
    expect(chip("done", "2026-12-24")).toMatchObject({ label: "done 2026-12-24", color: "var(--chips-done)" });
    expect(chip("project", "slate")?.color).toBe("var(--chips-project)");
    expect(chip("agent", "claude")?.color).toBe("var(--chips-agent)");
    expect(chip("kind", "ticket")).toMatchObject({ label: "ticket", color: "var(--chips-fg)" });
    expect(chip("id", "TICK-007")).toMatchObject({ label: "TICK-007", color: "var(--chips-fg)" });
  });

  it("is only for Card attributes", () => {
    expect(chip("estimate", "3")).toBeNull();
  });
});

describe("chip shapes", () => {
  it("priority isn't colour alone: P1 is filled, P2 outlined, P3 plain text", () => {
    expect(chip("priority", "1")?.shape).toBe("filled");
    expect(chip("priority", "2")?.shape).toBe("outlined");
    expect(chip("priority", "3")?.shape).toBe("plain");
    expect(chip("priority", "high")?.shape).toBe("tinted");
  });

  it("kind is a quieter muted outline, unlike a status chip", () => {
    expect(chip("kind", "review")).toEqual({ label: "review", color: "var(--chips-fg)", shape: "kind" });
    expect(chip("status", "blocked")?.shape).toBe("tinted");
  });

  it("the shape is a class on the editor's and the preview's chips", () => {
    expect(chipElement("priority", "1")?.className).toBe("chip chip-filled");
    expect(chipElement("priority", "2")?.className).toBe("chip chip-outlined");
    expect(chipElement("priority", "3")?.className).toBe("chip chip-plain");
    expect(chipElement("kind", "decision")?.className).toBe("chip chip-kind");
    expect(chipElement("status", "done")?.className).toBe("chip chip-tinted");
    expect(chipHtml("priority", "1")).toContain('class="chip chip-filled"');
    expect(chipHtml("kind", "grill")).toContain('class="chip chip-kind"');
  });
});
