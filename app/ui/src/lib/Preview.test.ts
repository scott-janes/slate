import { render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import Preview from "./Preview.svelte";
import { blockAtLine } from "./scrollsync";
import { theme } from "./themes";

// Mermaid needs real layout, which jsdom hasn't got: fake the library.
const mermaid = vi.hoisted(() => ({
  render: vi.fn(async (id: string, source: string, _options?: unknown) => ({
    svg: `<svg id="${id}" data-testid="diagram"><text>${String(source).trim()}</text></svg>`,
  })),
}));
vi.mock("mermaid", () => ({ default: mermaid }));

beforeEach(() => mermaid.render.mockClear());

function setup(text: string, props: Partial<{ theme: "tokyo-night-moon" | "catppuccin-latte"; font: string }> = {}) {
  const ontoggle = vi.fn();
  const result = render(Preview, {
    text,
    theme: props.theme ?? "tokyo-night-moon",
    font: props.font ?? "Monaspace Neon NF",
    ontoggle,
  });
  return { ontoggle, ...result };
}

describe("Preview", () => {
  it("renders the Page and updates as the text changes", async () => {
    const { rerender } = setup("# First\n");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("First");

    await rerender({ text: "# Second\n\n- [ ] new task\n" });

    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Second");
    expect(screen.getByRole("checkbox", { name: "new task" })).not.toBeChecked();
  });

  it("ticking a task asks for the toggle with its line and that line's text, without changing the box itself", async () => {
    const text = "---\nuid: k3f9x2qa\n---\n# Ticket\n\n* [ ] Ship it [status: in-progress]\n- [x] plain\n";
    const { ontoggle } = setup(text);

    await userEvent.click(screen.getByRole("checkbox", { name: "Ship it" }));
    await userEvent.click(screen.getByRole("checkbox", { name: "plain" }));

    expect(ontoggle.mock.calls).toEqual([
      [6, "* [ ] Ship it [status: in-progress]"],
      [7, "- [x] plain"],
    ]);
    expect(screen.getByRole("checkbox", { name: "Ship it" })).not.toBeChecked();
    expect(screen.getByRole("checkbox", { name: "plain" })).toBeChecked();
  });

  it("draws Mermaid blocks as diagrams in the theme's colours and font", async () => {
    setup("# D\n\n```mermaid\ngraph TD\n  A --> B\n```\n", { theme: "catppuccin-latte", font: "Menlo" });

    expect(await screen.findByTestId("diagram")).toHaveTextContent("graph TD A --> B");
    expect(mermaid.render).toHaveBeenCalledTimes(1);
    const [, source, options] = mermaid.render.mock.calls[0];
    expect(source).toBe("graph TD\n  A --> B\n");
    expect(options).toMatchObject({
      config: {
        theme: "base",
        securityLevel: "strict",
        themeVariables: {
          primaryColor: theme("catppuccin-latte").tokens.mermaid.primaryColor,
          darkMode: false,
          fontFamily: expect.stringContaining('"Menlo"'),
        },
      },
    });
  });

  it("redraws diagrams when the theme changes, but not as other text is typed", async () => {
    const diagram = "```mermaid\ngraph TD\n  A --> B\n```\n";
    const { rerender } = setup(diagram);
    await screen.findByTestId("diagram");

    await rerender({ text: `${diagram}\nmore text\n` });
    await screen.findByTestId("diagram");
    expect(mermaid.render).toHaveBeenCalledTimes(1);

    await rerender({ theme: "catppuccin-latte" });
    await waitFor(() => expect(mermaid.render).toHaveBeenCalledTimes(2));
  });

  it("shows a Mermaid error with the source when a diagram can't be drawn", async () => {
    mermaid.render.mockRejectedValueOnce(new Error("Parse error on line 1"));
    setup("```mermaid\nnot a diagram\n```\n");

    expect(await screen.findByRole("note")).toHaveTextContent("Mermaid: Parse error on line 1");
    expect(screen.getByText("not a diagram")).toBeInTheDocument();
  });

  it("highlights fenced code with Shiki in the theme's code colours", async () => {
    setup("```rust\nfn main() {}\n```\n");

    await waitFor(() => {
      const keyword = Array.from(document.querySelectorAll("pre.code-block span")).find(
        (s) => s.textContent === "fn",
      ) as HTMLElement | undefined;
      expect(keyword?.style.color).toBe("var(--code-keyword)");
    });
    expect(mermaid.render).not.toHaveBeenCalled();
  });

  it("leaves code in an unknown language as plain text", async () => {
    setup("```brainfuck\n+++.\n```\n");

    await new Promise((r) => setTimeout(r, 20));
    expect(document.querySelector("pre.code-block code")?.innerHTML).toBe("+++.\n");
  });

  it("clicking a link doesn't navigate the window", async () => {
    setup("[out](https://example.com)\n");
    const link = screen.getByRole("link", { name: "out" });
    const event = new MouseEvent("click", { bubbles: true, cancelable: true });

    link.dispatchEvent(event);

    expect(event.defaultPrevented).toBe(true);
  });
});

describe("blockAtLine", () => {
  const blocks = (lines: number[]) =>
    lines.map((line) => {
      const el = document.createElement("div");
      el.dataset.line = String(line);
      return el;
    });

  it("is the last block starting on or before the line", () => {
    const b = blocks([4, 6, 6, 10]);

    expect(blockAtLine(b, 3)).toBeNull();
    expect(blockAtLine(b, 4)).toBe(b[0]);
    expect(blockAtLine(b, 7)).toBe(b[2]);
    expect(blockAtLine(b, 99)).toBe(b[3]);
  });
});

describe("links", () => {
  it("clicking a wiki link or a relative .md link opens that Page; other links open nothing", async () => {
    const onopen = vi.fn();
    render(Preview, {
      text: "[[Inbox/ideas|ideas]] [the plan](../plan.md) [web](https://example.com/x.md)\n",
      theme: "tokyo-night-moon",
      font: "Monaspace Neon NF",
      ontoggle: vi.fn(),
      path: "plans/v1/tickets/T1.md",
      pages: ["Inbox/ideas.md"],
      onopen,
    });

    await userEvent.click(screen.getByRole("link", { name: "ideas" }));
    await userEvent.click(screen.getByRole("link", { name: "the plan" }));
    await userEvent.click(screen.getByRole("link", { name: "web" }));

    expect(onopen.mock.calls).toEqual([["Inbox/ideas.md"], ["plans/v1/plan.md"]]);
  });
});
