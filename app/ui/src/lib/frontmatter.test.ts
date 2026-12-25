import { describe, expect, it } from "vitest";
import { frontmatterEnd, frontmatterFields } from "./frontmatter";

describe("frontmatterEnd", () => {
  it("is the end of the closing --- line", () => {
    const text = "---\ntype: ticket\nid: TICK-005\n---\n# Title\n";
    expect(text.slice(0, frontmatterEnd(text)!)).toBe("---\ntype: ticket\nid: TICK-005\n---");
  });

  it("works with \\r\\n line breaks", () => {
    const text = "---\r\nuid: k3f9x2qa\r\n---\r\nbody\r\n";
    expect(text.slice(0, frontmatterEnd(text)!)).toBe("---\r\nuid: k3f9x2qa\r\n---");
  });

  it("is null without frontmatter, or with an unclosed one", () => {
    expect(frontmatterEnd("# Title\n---\n")).toBeNull();
    expect(frontmatterEnd("---\nkey: value\n")).toBeNull();
    expect(frontmatterEnd(" ---\nkey: v\n---\n")).toBeNull();
  });

  it("finds a closing fence at the very end of the text", () => {
    expect(frontmatterEnd("---\na: 1\n---")).toBe(12);
  });
});

describe("frontmatterFields", () => {
  it("reads each top-level key's value and 1-based line, quotes taken off", () => {
    const text = "---\ntype: ticket\nstatus: 'doing'\ntags:\n  - a\npriority: 2\n---\n# T\nstatus: not this\n";
    expect(frontmatterFields(text)).toEqual({
      type: { value: "ticket", line: 2 },
      status: { value: "doing", line: 3 },
      tags: { value: "", line: 4 },
      priority: { value: "2", line: 6 },
    });
  });

  it("is empty without frontmatter", () => {
    expect(frontmatterFields("# T\nstatus: todo\n")).toEqual({});
  });
});
