// WRITE's frontmatter pills: what each shows for a Page's frontmatter.
import { describe, expect, it } from "vitest";
import { pillMenu, pillsOf } from "./pills";

describe("pillsOf", () => {
  it("shows type, status, stage, project and priority, in that order, as words", () => {
    const text = "---\npriority: 1\nproject: slate\nstage: grilled\nstatus: awaiting-you\ntype: plan\nuid: k3f9x2qa\n---\n# P\n";
    expect(pillsOf(text).map((p) => [p.key, p.label, p.line])).toEqual([
      ["type", "plan", 6],
      ["status", "Awaiting you", 5],
      ["stage", "grilled", 4],
      ["project", "slate", 3],
      ["priority", "P1", 2],
    ]);
  });

  it("gives a Page card To do and No priority when it names neither", () => {
    const pills = pillsOf("---\ntype: ticket\nid: TICK-001\n---\n# T\n");
    expect(pills.map((p) => [p.key, p.label, p.line, p.unset ?? false])).toEqual([
      ["type", "ticket", 2, false],
      ["status", "To do", null, true],
      ["priority", "No priority", null, true],
    ]);
  });

  it("shows only what a plain note has, and an old status word as it is", () => {
    expect(pillsOf("---\ntype: note\n---\n# N\n").map((p) => p.label)).toEqual(["note"]);
    expect(pillsOf("---\nstatus: review\n---\n# N\n").map((p) => p.label)).toEqual(["review", "No priority"]);
    expect(pillsOf("# No frontmatter\n")).toEqual([]);
  });

  it("says when a Page's status and priority can be set through the core (not a grill round's status)", () => {
    const ticket = pillsOf("---\ntype: ticket\nstatus: doing\npriority: 2\n---\n");
    expect(ticket.map((p) => p.settable)).toEqual([false, true, true]);
    const round = pillsOf("---\ntype: grill-round\nstatus: awaiting-you\n---\n");
    expect(round.map((p) => [p.key, p.settable])).toEqual([
      ["type", false],
      ["status", false],
    ]);
  });
});

describe("pillMenu", () => {
  const menuOf = (text: string, key: string) => {
    const done: unknown[] = [];
    const pill = pillsOf(text).find((p) => p.key === key)!;
    const items = pillMenu(pill, { set: (e) => done.push(e), edit: (line) => done.push({ line }) });
    return { items, done };
  };

  it("a status pill offers the five columns, the current one greyed, then Edit in frontmatter", () => {
    const { items, done } = menuOf("---\ntype: ticket\nstatus: doing\n---\n", "status");
    expect(items.map((i) => [i.label, !!i.disabled])).toEqual([
      ["Awaiting you", false],
      ["To do", false],
      ["Doing", true],
      ["Blocked", false],
      ["Done", false],
      ["Edit in frontmatter", false],
    ]);
    items[3].run();
    items[5].run();
    expect(done).toEqual([{ column: "blocked" }, { line: 3 }]);
  });

  it("a priority pill sets 1 to 3 through the core", () => {
    const { items, done } = menuOf("---\ntype: plan\n---\n", "priority");
    expect(items.map((i) => i.label)).toEqual(["Priority 1 (top)", "Priority 2", "Priority 3 (low)", "Edit in frontmatter"]);
    items[0].run();
    expect(done).toEqual([{ priority: 1 }]);
  });

  it("type, stage and project (and a grill round's status) are edited in the frontmatter", () => {
    const { items, done } = menuOf("---\ntype: plan\nstage: draft\n---\n", "stage");
    expect(items.map((i) => i.label)).toEqual(["Edit in frontmatter"]);
    items[0].run();
    expect(done).toEqual([{ line: 3 }]);
    expect(menuOf("---\ntype: grill-round\nstatus: awaiting-you\n---\n", "status").items.map((i) => i.label)).toEqual(["Edit in frontmatter"]);
  });
});
