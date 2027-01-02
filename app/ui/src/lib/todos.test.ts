// The plan a todo was made into.
import { describe, expect, it } from "vitest";
import type { Card } from "./api";
import { planOf } from "./todos";

const card = (more: Partial<Card>): Card => ({
  id: "todo.md:1:x",
  space: "notes",
  path: "todo.md",
  line: 1,
  title: "Book dentist",
  done: false,
  status: "todo",
  project: null,
  kind: null,
  agent: "claude",
  priority: null,
  done_date: null,
  due: null,
  group: null,
  personal: true,
  round: null,
  ...more,
});

describe("planOf", () => {
  it("is the plan a todo was made into (its title the plan's link), else null", () => {
    expect(planOf(card({ title: "[[inbox/Draft slate modes]]", done: true }))).toBe("inbox/Draft slate modes.md");
    expect(planOf(card({ title: "[[inbox/x|the x plan]]" }))).toBe("inbox/x.md");
    expect(planOf(card({}))).toBeNull();
  });
});
