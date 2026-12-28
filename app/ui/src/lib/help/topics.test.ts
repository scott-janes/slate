import { describe, expect, it } from "vitest";
import { MOVED, TOPICS, findTopic, headingsOf, searchHelp, topicsOf } from "./topics";

describe("Help topics", () => {
  it("are the bundled docs/help pages in file order, titled by their heading: the path first, then features, then reference", () => {
    expect(TOPICS.map((t) => [t.id, t.title])).toEqual([
      ["start-here", "Start here"],
      ["your-first-plan", "Your first plan"],
      ["pages-cards-and-spaces", "Pages, cards and Spaces"],
      ["the-board", "The Board"],
      ["grill-rounds", "Grill rounds"],
      ["today-and-capture", "TODAY and capture"],
      ["the-sw-skills", "The sw skills"],
      ["running-agents", "Running agents"],
      ["review-and-history", "REVIEW and history"],
      ["search", "Search"],
      ["troubleshooting", "Troubleshooting"],
      ["reference-keys", "Reference: keys"],
      ["reference-settings-and-files", "Reference: settings and files"],
      ["reference-extras", "Reference: extras"],
      ["words", "Words"],
    ]);
  });

  it("Your first plan opens on the map of every step, with /sw:check as the check", () => {
    const flow = TOPICS.find((t) => t.id === "your-first-plan")!.text;
    for (const step of ["Idea", "Plan", "Grill", "Spec", "Tickets", "Build", "Check", "Done"]) expect(flow).toContain(`| ${step} |`);
    expect(flow).toContain("`/sw:check`");
  });

  it("an old topic's id or file opens the page it moved to", () => {
    const topics = topicsOf({ "x/01-a.md": "# A\n", "x/02-b.md": "# B\n" });
    const moved = { old: "b" };
    expect(findTopic(topics, "a", moved)?.id).toBe("a");
    expect(findTopic(topics, "02-b.md", moved)?.id).toBe("b");
    expect(findTopic(topics, "old", moved)?.id).toBe("b");
    expect(findTopic(topics, "07-old.md", moved)?.id).toBe("b");
    expect(findTopic(topics, "gone", moved)).toBeUndefined();
  });

  it("every page that went still opens: each old id leads to a topic there is, and no old id is a topic's", () => {
    const ids = TOPICS.map((t) => t.id);
    for (const [old, to] of Object.entries(MOVED)) {
      expect(ids, `${old} → ${to}`).toContain(to);
      expect(ids).not.toContain(old);
    }
    for (const old of ["getting-started", "modes-and-keys", "from-idea-to-done", "board-and-cards", "todos-and-today", "links-and-copy-for-claude", "settings", "driving-from-claude", "a-day-with-slate", "agents", "history-and-review", "insights", "sessions"])
      expect(findTopic(TOPICS, old)?.id, old).toBeDefined();
  });

  it("a topic's table of contents is its ## and ### headings outside code", () => {
    expect(headingsOf("# T\n## One `a`\ntext\n```\n## not this\n```\n### Two, too\n")).toEqual([
      { level: 2, text: "One a", id: "one-a" },
      { level: 3, text: "Two, too", id: "two-too" },
    ]);
  });

  it("search finds topics by every word, title matches first, with the line that matched", () => {
    const topics = topicsOf({
      "x/01-a.md": "# Alpha\n\nThe board has columns.\n",
      "x/02-board.md": "# The Board\n\nColumns and cards.\n",
      "x/03-c.md": "# Gamma\n\nNothing here.\n",
    });

    expect(searchHelp(topics, "board").map((h) => [h.topic.id, h.snippet])).toEqual([
      ["board", "The Board"],
      ["a", "The board has columns."],
    ]);
    expect(searchHelp(topics, "BOARD columns").map((h) => h.topic.id)).toEqual(["a", "board"]);
    expect(searchHelp(topics, "  ")).toEqual([]);
  });
});
