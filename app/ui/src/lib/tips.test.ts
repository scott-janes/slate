import { describe, expect, it } from "vitest";
import { GRILL_TIP, chipTip, stepTip } from "./tips";

describe("pill tooltips", () => {
  it("a step's says what it does, with its key, naming no agent", () => {
    expect(stepTip("Grill", "R")).toBe(`${GRILL_TIP} (R)`);
    expect(stepTip("Grill with Claude", "SPC a a")).toBe(`${GRILL_TIP} (SPC a a)`);
    expect(stepTip("Build TICK-021", "R")).toBe("Build it test-first, then review it (R)");
    expect(stepTip("Pick up", "R")).toBe("Pick up from this handoff (R)");
    expect(stepTip("Something new", "R")).toBe("Run: Something new (R)");
    for (const step of ["Grill", "Write spec", "Make tickets", "Build", "Pick up", "Triage"]) {
      expect(stepTip(step, "R")).not.toMatch(/Claude|OpenCode/);
    }
  });

  it("a chip's names what its word is", () => {
    expect(["priority:P1", "status:Blocked", "kind:plan", "stage:grilled"].map((c) => chipTip(...(c.split(":") as [string, string])))).toEqual([
      "Priority 1",
      "Status: Blocked",
      "Type: plan",
      "Stage: grilled",
    ]);
  });
});
