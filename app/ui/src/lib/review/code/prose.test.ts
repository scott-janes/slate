// What a step of the Tour says, as the parts it shows in.
import { describe, expect, it } from "vitest";
import { partsOf, spansOf } from "./prose";

describe("partsOf", () => {
  it("joins the lines of a paragraph and of a list item, and keeps those of code", () => {
    expect(partsOf("One\ntwo.\n\n- a\n  more\n- b\n1. c\n\n#### Why\nSo.\n```ts\nlet a;\n\n  ~~~\n- x\n```\nEnd")).toEqual([
      { kind: "text", text: "One two." },
      { kind: "item", text: "• a more" },
      { kind: "item", text: "• b" },
      { kind: "item", text: "1. c" },
      { kind: "heading", text: "Why" },
      { kind: "text", text: "So." },
      { kind: "code", text: "let a;\n\n  ~~~\n- x" },
      { kind: "text", text: "End" },
    ]);
  });

  it("keeps all of a fence that isn't closed, and is nothing for nothing", () => {
    expect(partsOf("```\n## Comments")).toEqual([{ kind: "code", text: "## Comments" }]);
    expect(partsOf("")).toEqual([]);
  });
});

describe("spansOf", () => {
  it("tells code from text, and leaves everything else as it is typed", () => {
    expect(spansOf("`a` or ``b`c``, <b>not</b> ![x](https://a.b/c.png) and `open")).toEqual([
      { code: true, text: "a" },
      { code: false, text: " or " },
      { code: true, text: "b`c" },
      { code: false, text: ", <b>not</b> ![x](https://a.b/c.png) and `open" },
    ]);
  });
});
