import { describe, expect, it } from "vitest";
import { nextCommand, planOfRound } from "./next";

const ROUND = "Projects/slate/plans/v1/grill/round-02.md";

describe("Copy next", () => {
  it("is /sw:grill with the plan.md beside the grill folder, absolute and quoted", () => {
    expect(nextCommand("/Users/me/notes/", ROUND, [ROUND, "Projects/slate/plans/v1/plan.md"])).toBe(
      '/sw:grill "/Users/me/notes/Projects/slate/plans/v1/plan.md"',
    );
  });

  it("finds a plan.md beside the round itself", () => {
    expect(planOfRound("plans/v2/round-01.md", ["plans/v2/plan.md"])).toBe("plans/v2/plan.md");
  });

  it("is `next` when the round's plan isn't known", () => {
    expect(nextCommand("/Users/me/notes", ROUND, [ROUND])).toBe("next");
    expect(nextCommand("/Users/me/notes", "round-01.md", ["round-01.md"])).toBe("next");
    expect(nextCommand(null, ROUND, ["Projects/slate/plans/v1/plan.md"])).toBe("next");
  });
});
