import { describe, expect, it } from "vitest";
import { fuzzyFilter, fuzzyMatch, highlightParts } from "./fuzzy";

const PAGES = [
  "Archive/2026-q3-plan.md",
  "Inbox/planning-notes.md",
  "plans/2026-12-10-sw-plugin/plan.md",
  "plans/2026-12-24-v1/plan.md",
  "Skills/plan-folder.md",
  "todo.md",
];

describe("fuzzyMatch", () => {
  it("matches the letters in order, possibly apart, and not out of order", () => {
    expect(fuzzyMatch("tdo", "todo.md")?.positions).toEqual([0, 2, 3]);
    expect(fuzzyMatch("odt", "todo.md")).toBeNull();
    expect(fuzzyMatch("x", "todo.md")).toBeNull();
  });

  it("prefers the letters together in the file name", () => {
    expect(fuzzyMatch("plan", "plans/2026-12-24-v1/plan.md")?.positions).toEqual([20, 21, 22, 23]);
  });

  it("is smart-case: lower case matches any case, a capital only itself", () => {
    expect(fuzzyMatch("inbox", "Inbox/ideas.md")).not.toBeNull();
    expect(fuzzyMatch("Inbox", "inbox/ideas.md")).toBeNull();
  });

  it("each space-separated term must match", () => {
    expect(fuzzyMatch("plan v1", "plans/2026-12-24-v1/plan.md")).not.toBeNull();
    expect(fuzzyMatch("plan zz", "plans/2026-12-24-v1/plan.md")).toBeNull();
  });
});

describe("fuzzyFilter", () => {
  it("keeps every item in order for an empty query", () => {
    expect(fuzzyFilter(PAGES, " ", (p) => p).map((r) => r.item)).toEqual(PAGES);
  });

  it("ranks Pages named like the query first and drops the rest", () => {
    const ranked = fuzzyFilter(PAGES, "plan", (p) => p).map((r) => r.item);
    expect(ranked.slice(0, 2)).toEqual(["plans/2026-12-24-v1/plan.md", "plans/2026-12-10-sw-plugin/plan.md"]);
    expect(ranked).not.toContain("todo.md");
    expect(ranked).toHaveLength(5);
  });
});

describe("highlightParts", () => {
  it("cuts the text into matched and unmatched runs", () => {
    expect(highlightParts("plan.md", [0, 1, 2, 3])).toEqual([
      { text: "plan", match: true },
      { text: ".md", match: false },
    ]);
    expect(highlightParts("todo", [0, 2])).toEqual([
      { text: "t", match: true },
      { text: "o", match: false },
      { text: "d", match: true },
      { text: "o", match: false },
    ]);
  });
});
