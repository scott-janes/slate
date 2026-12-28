import { render, screen, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import type { LeaderOption } from "./leader";
import WhichKey from "./WhichKey.svelte";

const option = (key: string, label: string, more: Partial<LeaderOption> = {}): LeaderOption => ({
  key,
  label,
  group: false,
  ready: true,
  ...more,
});

const OPTIONS: LeaderOption[] = [
  option("1", "WRITE", { action: "mode-write" }),
  option("2", "BOARD", { action: "mode-plan" }),
  option("b", "Board", { group: true }),
  option("c", "Copy for Claude", { action: "copy-for-claude", ready: false }),
  option("e", "Sidebar", { action: "toggle-tree" }),
  option("f", "Find", { group: true }),
  option("z", "Zen", { action: "zen" }),
];

describe("the which-key panel", () => {
  it("is a panel along the bottom: the leader, how many keys, then groups, modes and actions in columns", () => {
    render(WhichKey, { leader: "Space", prefix: "", options: OPTIONS });

    const panel = screen.getByRole("dialog", { name: "Leader keys" });
    expect(panel).toHaveAttribute("data-placement", "bottom");
    expect(within(panel).getByRole("heading")).toHaveTextContent("Space leader · 7 keys");
    const items = within(panel)
      .getAllByRole("listitem")
      .map((li) => li.textContent?.replace(/\s+/g, " ").trim());
    expect(items).toEqual([
      "b → +Board",
      "f → +Find",
      "1 → WRITE",
      "2 → BOARD",
      "c → Copy for Claude not yet",
      "e → Sidebar",
      "z → Zen",
    ]);
    expect(within(panel).getByRole("list")).toHaveClass("grid-flow-col");
    expect(panel).toHaveTextContent("<esc> close");
    expect(panel).toHaveTextContent("<bs> back");
  });

  it("shows the labels in plain text (modes too) and groups in the accent", () => {
    render(WhichKey, { leader: "Space", prefix: "", options: OPTIONS });

    const label = (text: string) => screen.getByText(text);
    expect(label("WRITE")).toHaveClass("text-chrome-fg");
    expect(label("WRITE").style.color).toBe("");
    expect(label("BOARD")).toHaveClass("text-chrome-fg");
    expect(label("+Board")).toHaveClass("text-chrome-accent");
    expect(label("Sidebar")).toHaveClass("text-chrome-fg");
  });

  it("names the keys typed so far", () => {
    render(WhichKey, { leader: "Space", prefix: "f", options: [option("b", "Open or recent Pages")] });

    expect(screen.getByRole("heading")).toHaveTextContent("Space f · 1 key");
  });
});
