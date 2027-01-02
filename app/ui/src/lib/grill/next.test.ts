import { describe, expect, it } from "vitest";
import { planOfRound } from "./next";

const ROUND = "Projects/slate/plans/v1/grill/round-02.md";

describe("the plan Copy next continues", () => {
  it("is the plan.md beside the grill folder", () => {
    expect(planOfRound(ROUND, [ROUND, "Projects/slate/plans/v1/plan.md"])).toBe("Projects/slate/plans/v1/plan.md");
  });

  it("is a plan.md beside the round itself", () => {
    expect(planOfRound("plans/v2/round-01.md", ["plans/v2/plan.md"])).toBe("plans/v2/plan.md");
  });

  it("is null when the round's plan isn't known", () => {
    expect(planOfRound(ROUND, [ROUND])).toBeNull();
    expect(planOfRound("round-01.md", ["round-01.md"])).toBeNull();
  });
});
