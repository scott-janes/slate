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

  it("gives a card To do and No priority when it names neither", () => {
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

  it("says which pills can be set (not a grill round's type or status)", () => {
    const ticket = pillsOf("---\ntype: ticket\nstatus: doing\npriority: 2\nproject: slate\n---\n", "projects/slate/plans/a/tickets/T.md");
    expect(ticket.map((p) => [p.key, p.settable])).toEqual([
      ["type", true],
      ["status", true],
      ["project", false],
      ["priority", true],
    ]);
    const round = pillsOf("---\ntype: grill-round\nstatus: awaiting-you\n---\n");
    expect(round.map((p) => [p.key, p.settable])).toEqual([
      ["type", false],
      ["status", false],
    ]);
  });
});

describe("pillMenu", () => {
  const menuOf = (text: string, key: string, path = "") => {
    const done: unknown[] = [];
    const pill = pillsOf(text, path).find((p) => p.key === key)!;
    const items = pillMenu(
      pill,
      {
        set: (e) => done.push(e),
        setType: (t) => done.push({ type: t }),
        setStage: (s) => done.push({ stage: s }),
        move: () => done.push("move"),
        edit: (line) => done.push({ line }),
      },
    );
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

  it("a stage pill offers its type's lifecycle; a spec's has two", () => {
    const { items, done } = menuOf("---\ntype: spec\nstage: ready\n---\n", "stage");
    expect(items.map((i) => [i.label, !!i.disabled])).toEqual([
      ["draft", false],
      ["ready", true],
      ["Edit in frontmatter", false],
    ]);
    items[0].run();
    expect(done).toEqual([{ stage: "draft" }]);
  });

  it("a plan.md without a type is a plan: its stage pill offers a plan's lifecycle", () => {
    const { items } = menuOf("---\nstage: grilled\n---\n", "stage", "plans/v1/plan.md");
    expect(items.map((i) => i.label)).toEqual(["draft", "grilling", "grilled", "specced", "Edit in frontmatter"]);
  });

  it("a type pill offers plan, spec, ticket and note; the project pill moves a plan.md", () => {
    const type = menuOf("---\ntype: ticket\nproject: slate\n---\n", "type");
    expect(type.items.map((i) => i.label)).toEqual(["plan", "spec", "ticket", "note", "Edit in frontmatter"]);
    type.items[1].run();
    expect(type.done).toEqual([{ type: "spec" }]);
    const project = menuOf("---\ntype: plan\nproject: slate\n---\n", "project", "projects/slate/plans/a/plan.md");
    expect(project.items.map((i) => i.label)).toEqual(["Move to project…", "Edit in frontmatter"]);
    project.items[0].run();
    expect(project.done).toEqual(["move"]);
  });

  it("an ADR's stage, a grill round's status and a ticket's project are edited in the frontmatter", () => {
    expect(menuOf("---\ntype: ticket\nproject: slate\n---\n", "project", "projects/slate/plans/a/tickets/TICK-001.md").items.map((i) => i.label)).toEqual(["Edit in frontmatter"]);
    expect(menuOf("---\ntype: adr\nstage: proposed\n---\n", "stage").items.map((i) => i.label)).toEqual(["Edit in frontmatter"]);
    expect(menuOf("---\ntype: grill-round\nstatus: awaiting-you\n---\n", "status").items.map((i) => i.label)).toEqual(["Edit in frontmatter"]);
  });
});

describe("the stage pill at its default", () => {
  it("hides while the stage is draft; shows any other stage", () => {
    expect(pillsOf("---\ntype: plan\nstage: draft\n---\n").map((p) => p.key)).not.toContain("stage");
    expect(pillsOf("---\ntype: plan\nstage: grilling\n---\n").map((p) => p.key)).toContain("stage");
    expect(pillsOf("---\ntype: adr\nstage: draft\n---\n").map((p) => p.key)).toContain("stage");
  });
});
