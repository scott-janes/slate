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

  it("hides <!-- claude: --> instructions, on their own lines or inline, but not in code", () => {
    const host = dom(
      "# Title\n\n<!-- claude: list the options;\ndon't pick one -->\n## Options\n\n<!-- claude: keep it short --> Write here.\n\n```\n<!-- claude: in code -->\n```\n\n<!-- not for claude -->\n",
    );

    expect(host).not.toHaveTextContent("list the options");
    expect(host).not.toHaveTextContent("don't pick one");
    expect(host).not.toHaveTextContent("keep it short");
    expect(host.querySelector("h2")).toHaveTextContent("Options");
    expect(host.querySelector("h2")).toHaveAttribute("data-line", "5");
    expect(host.querySelectorAll("p")[0]).toHaveTextContent(/^Write here\.$/);
    expect(host.querySelector("pre")).toHaveTextContent("<!-- claude: in code -->");
    expect(host).toHaveTextContent("<!-- not for claude -->");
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
      ["4", false, "Ship"],
      ["5", true, "milk"],
      ["6", true, "nested"],
    ]);
    expect(host.querySelector("li")).not.toHaveTextContent("[ ]");
  });

  it("shows a Card's attributes as chips in the theme's chip colours, and labels the box with its title", () => {
    const host = dom(
      "* [ ] Build [[Projects/slate/TICK-007]] chips [status: awaiting-you] [priority: 1] [project: slate] [estimate: 3]\n" +
        "* [x] Ship [status: in-progress] [done: 2026-12-24] [agent: claude] [kind: ticket] [id: TICK-007]\n",
    );

    const chips = Array.from(host.querySelectorAll<HTMLElement>(".chip"));
    expect(chips.map((c) => [c.getAttribute("aria-label"), c.textContent, c.style.getPropertyValue("--chip-color")])).toEqual([
      ["status: awaiting-you", "awaiting-you", "var(--chips-awaiting-you)"],
      ["priority: 1", "P1", "var(--chips-priority-1)"],
      ["project: slate", "slate", "var(--chips-project)"],
      ["status: in-progress", "in-progress", "var(--chips-in-progress)"],
      ["done: 2026-12-24", "done 2026-12-24", "var(--chips-done)"],
      ["agent: claude", "claude", "var(--chips-agent)"],
      ["kind: ticket", "ticket", "var(--chips-fg)"],
      ["id: TICK-007", "TICK-007", "var(--chips-fg)"],
    ]);
    const first = host.querySelector("li")!;
    expect(first).not.toHaveTextContent("[status:");
    // Not a Card attribute: left as written.
    expect(first).toHaveTextContent("[estimate: 3]");
    expect(first.querySelector("input")).toHaveAttribute("aria-label", "Build [[Projects/slate/TICK-007]] chips");
  });

  it("leaves attributes outside task lines, and in code, as written", () => {
    const host = dom("Plain [status: blocked] text\n\n- [ ] Use `[status: blocked]` here\n\n```\n- [ ] x [status: blocked]\n```\n");

    expect(host.querySelectorAll(".chip")).toHaveLength(0);
    expect(host).toHaveTextContent("Plain [status: blocked] text");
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

describe("wiki links", () => {
  it("render as links carrying the Page they name, with the label or the name as text", () => {
    const host = document.createElement("div");
    host.innerHTML = renderMarkdown(
      "See [[plans/v1/plan|the plan]], [[Inbox/ideas#Later]] and [[gone]].\n\n- [ ] Read [[plans/v1/plan]] [status: todo]\n",
      ["plans/v1/plan.md", "Inbox/ideas.md"],
    );

    const links = [...host.querySelectorAll("a.wiki-link")].map((a) => [a.textContent, a.getAttribute("data-page")]);
    expect(links).toEqual([
      ["the plan", "plans/v1/plan.md"],
      ["Inbox/ideas#Later", "Inbox/ideas.md"],
      ["gone", "gone.md"],
      ["plans/v1/plan", "plans/v1/plan.md"],
    ]);
    expect(host.querySelector('a[data-page="gone.md"]')).toHaveClass("missing");
    expect(host.querySelector('a[data-page="Inbox/ideas.md"]')).not.toHaveClass("missing");
  });

  it("stay text in code", () => {
    const host = document.createElement("div");
    host.innerHTML = renderMarkdown("`[[a]]`\n\n```\n[[b]]\n```\n");
    expect(host.querySelector("a")).toBeNull();
  });
});
