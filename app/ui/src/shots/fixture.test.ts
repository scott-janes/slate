// The shots' fixture Space reads as a Space written today: `status:` (the
// column) and `stage:` (the lifecycle), never an old `state:`, and the
// 37-ticket plan is specced (it has its tickets).
import { describe, expect, it } from "vitest";
import { front } from "../test-fakes/rules";
import { BIG_PAGES, MANY_PAGES, PAGES } from "./fixture";
import { START_PAGES } from "./start";

describe("the shots' fixture", () => {
  it("writes status: and stage:, never state:", () => {
    const all: Record<string, string> = { ...PAGES, ...MANY_PAGES, ...BIG_PAGES, ...Object.assign({}, ...START_PAGES) };
    const frontmatter = (text: string) => (text.startsWith("---\n") ? text.split("\n---\n")[0] : "");
    expect(Object.entries(all).filter(([, text]) => /^state:/m.test(frontmatter(text))).map(([p]) => p)).toEqual([]);
  });

  it("gives the 37-ticket plan stage: specced", () => {
    const [, plan] = Object.entries(BIG_PAGES).find(([p]) => p.endsWith("/plan.md"))!;
    expect(front(plan, "stage")).toBe("specced");
  });
});
