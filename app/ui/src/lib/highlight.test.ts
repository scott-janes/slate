import { describe, expect, it } from "vitest";
import { highlight, languageOf } from "./highlight";

describe("highlight", () => {
  it("knows a small set of languages by their usual names", () => {
    expect(languageOf("ts")).toBe("typescript");
    expect(languageOf("TypeScript")).toBe("typescript");
    expect(languageOf("sh")).toBe("shellscript");
    expect(languageOf("zsh")).toBe("shellscript");
    expect(languageOf("rs")).toBe("rust");
    expect(languageOf("yml")).toBe("yaml");
    expect(languageOf("brainfuck")).toBeNull();
    expect(languageOf("")).toBeNull();
  });

  it("colours code with the theme's code tokens as CSS variables", async () => {
    const html = await highlight("const answer = 42; // why\n", "ts");

    const host = document.createElement("div");
    host.innerHTML = html!;
    expect(host).toHaveTextContent("const answer = 42; // why");
    const colourOf = (text: string) =>
      Array.from(host.querySelectorAll("span")).find((s) => s.textContent?.trim() === text)?.style.color;
    expect(colourOf("const")).toBe("var(--code-keyword)");
    expect(colourOf("42")).toBe("var(--code-number)");
    expect(colourOf("// why")).toBe("var(--code-comment)");
  });

  it("leaves code in a language it doesn't know alone", async () => {
    expect(await highlight("anything", "brainfuck")).toBeNull();
  });
});
