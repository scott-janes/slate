import { describe, expect, it } from "vitest";
import { buildTree } from "./tree";

describe("buildTree", () => {
  it("nests Pages in folders, folders first, names without .md", () => {
    expect(buildTree(["b.md", "plans/v1/plan.md", "plans/TICK-002.md", "A.md"])).toEqual([
      {
        kind: "folder",
        name: "plans",
        path: "plans",
        children: [
          {
            kind: "folder",
            name: "v1",
            path: "plans/v1",
            children: [{ kind: "page", name: "plan", path: "plans/v1/plan.md" }],
          },
          { kind: "page", name: "TICK-002", path: "plans/TICK-002.md" },
        ],
      },
      { kind: "page", name: "A", path: "A.md" },
      { kind: "page", name: "b", path: "b.md" },
    ]);
  });
});
