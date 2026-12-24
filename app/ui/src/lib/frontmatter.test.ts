import { describe, expect, it } from "vitest";
import { frontmatterEnd } from "./frontmatter";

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
