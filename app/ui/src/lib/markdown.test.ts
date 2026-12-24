import { describe, expect, it } from "vitest";
import { renderMarkdown } from "./markdown";

function dom(text: string): HTMLElement {
  const host = document.createElement("div");
  host.innerHTML = renderMarkdown(text);
  return host;
}

describe("renderMarkdown", () => {
  it("renders headings, links, emphasis and tables", () => {
    const host = dom(
      "# Title\n\nSee [the spec](https://example.com/spec) and **this**.\n\n| A | B |\n|---|---|\n| 1 | 2 |\n",
    );

    expect(host.querySelector("h1")).toHaveTextContent("Title");
    expect(host.querySelector("a")).toHaveAttribute("href", "https://example.com/spec");
    expect(host.querySelector("strong")).toHaveTextContent("this");
    expect(Array.from(host.querySelectorAll("th")).map((c) => c.textContent)).toEqual(["A", "B"]);
    expect(Array.from(host.querySelectorAll("td")).map((c) => c.textContent)).toEqual(["1", "2"]);
  });

  it("leaves the frontmatter out but numbers blocks by their line in the file", () => {
    const host = dom("---\ntype: ticket\n---\n# Title\n\nBody\n");

    expect(host).not.toHaveTextContent("type: ticket");
    expect(host.querySelector("h1")).toHaveAttribute("data-line", "4");
    expect(host.querySelector("p")).toHaveAttribute("data-line", "6");
  });

  it("renders task lines as checkboxes carrying their line number", () => {
    const host = dom(
      "---\nuid: k3f9x2qa\n---\n* [ ] Ship [status: in-progress]\n- [x] milk\n  + [X] nested\n",
    );

    const boxes = Array.from(host.querySelectorAll<HTMLInputElement>("input[type=checkbox]"));
    expect(boxes.map((b) => [b.dataset.line, b.checked, b.getAttribute("aria-label")])).toEqual([
      ["4", false, "Ship [status: in-progress]"],
      ["5", true, "milk"],
      ["6", true, "nested"],
    ]);
    expect(host.querySelector("li")).not.toHaveTextContent("[ ]");
  });

  it("only lines the core reads as tasks get a checkbox", () => {
    const host = dom("> - [ ] quoted\n\n1. [ ] numbered\n\n-   [ ] wide\n\n```\n- [ ] in code\n```\n");

    expect(host.querySelectorAll("input")).toHaveLength(0);
  });

  it("marks Mermaid blocks for the diagram renderer, keeping the source", () => {
    const host = dom("# D\n\n```mermaid\ngraph TD\n  A --> B\n```\n");

    const block = host.querySelector<HTMLElement>(".mermaid-block")!;
    expect(block).toHaveAttribute("data-line", "3");
    expect(block.dataset.source).toBe("graph TD\n  A --> B\n");
    expect(block).toHaveTextContent("A --> B");
  });

  it("marks fenced code with its language for the highlighter, escaped", () => {
    const host = dom("```ts\nconst a = 1 < 2;\n```\n\n```\nplain <b>\n```\n");

    const [ts, plain] = Array.from(host.querySelectorAll<HTMLElement>("pre.code-block"));
    expect(ts.dataset.lang).toBe("ts");
    expect(ts.querySelector("code")).toHaveTextContent("const a = 1 < 2;");
    expect(plain.dataset.lang).toBe("");
    expect(plain.querySelector("b")).toBeNull();
  });

  it("leaves raw HTML as text", () => {
    const host = dom("<script>alert(1)</script>\n");

    expect(host.querySelector("script")).toBeNull();
  });
});
