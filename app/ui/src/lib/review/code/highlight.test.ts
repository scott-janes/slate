// The colours of a file in a code review, as cuts in its own lines.
import { describe, expect, it, vi } from "vitest";
import { linesOf } from "../../diff";
import { Highlights, coloured } from "./highlight.svelte";

const STRING = "var(--code-string)";

describe("a line in its colours", () => {
  it("is cut where the words or the colours change; a changed word has the text's own", () => {
    const pieces = [
      { text: 'a = "x', changed: false },
      { text: "yz", changed: true },
      { text: '";', changed: false },
    ];
    expect(coloured('a = "xyz";', pieces, [{ to: 4 }, { to: 9, color: STRING }, { to: 10 }])).toEqual([
      { text: "a = ", changed: false, color: undefined },
      { text: '"x', changed: false, color: STRING },
      { text: "yz", changed: true, color: undefined },
      { text: '"', changed: false, color: STRING },
      { text: ";", changed: false, color: undefined },
    ]);
  });

  it("is always the whole line, plain where there is no colour", () => {
    expect(coloured("plain", undefined)).toEqual([{ text: "plain", changed: false, color: undefined }]);
    expect(coloured("ab\r", undefined, [{ to: 2, color: STRING }]).map((r) => r.text)).toEqual(["ab", "\r"]);
    expect(coloured("", undefined)).toEqual([]);
  });
});

describe("a text's colours", () => {
  it("are the same from a few lines at a time: a string over many lines stays one", async () => {
    const text = `const a = \`\n${"const b\n".repeat(50)}\`;\nconst c = 1;\n`;
    const tinted = new Highlights().of("a.ts", text);
    expect(tinted.lines).toEqual([]);
    await vi.waitFor(() => expect(tinted.lines).toHaveLength(linesOf(text).length));
    expect(tinted.lines[45]).toEqual([{ to: 7, color: STRING }]);
    expect(tinted.lines[52][0]).toEqual({ to: 5, color: "var(--code-keyword)" });
  });

  it("are worked out once for a text, and not for a big one, a very long line, or after the review closed", async () => {
    const highlights = new Highlights();
    const first = highlights.of("a.ts", "let a;\n");
    expect(highlights.of("other/b.ts", "let a;\n")).toBe(first);
    expect(highlights.of("a.py", "let a;\n")).not.toBe(first);
    const big = highlights.of("a.ts", "let a;\n".repeat(30_000));
    const long = highlights.of("a.ts", `let a = "${"x".repeat(1_000)}";\nlet b;\n`);
    const closed = new Highlights();
    const late = closed.of("a.ts", "let a;\n");
    closed.stop();

    await vi.waitFor(() => expect(long.lines).toHaveLength(2));
    expect(long.lines[0].every((t) => !t.color)).toBe(true);
    expect(long.lines[1][0].color).toBe("var(--code-keyword)");
    expect(big.lines).toEqual([]);
    expect(late.lines).toEqual([]);
  });
});
