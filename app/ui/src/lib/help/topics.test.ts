import { describe, expect, it } from "vitest";
import { TOPICS, headingsOf, searchHelp, topicsOf } from "./topics";

describe("Help topics", () => {
  it("are the bundled docs/help pages in file order, titled by their heading", () => {
    expect(TOPICS.map((t) => t.id)).toEqual([
      "getting-started",
      "modes-and-keys",
      "from-idea-to-done",
      "board-and-page-cards",
      "grill-rounds",
      "todos-and-today",
      "links-and-copy-for-claude",
      "settings",
      "troubleshooting",
      "driving-from-claude",
      "the-sw-skills",
      "a-day-with-slate",
      "agents",
      "search",
      "history-and-review",
      "insights",
      "sessions",
    ]);
    expect(TOPICS[0].title).toBe("Getting started");
    expect(TOPICS[2].title).toBe("From idea to done");
    expect(TOPICS.slice(9).map((t) => t.title)).toEqual([
      "Driving from Claude",
      "The sw skills",
      "A day with slate",
      "Agents",
      "Search",
      "History and REVIEW",
      "INSIGHTS",
      "Sessions",
    ]);
  });

  it("the flow map names every step, with /sw:check as the check", () => {
    const flow = TOPICS.find((t) => t.id === "from-idea-to-done")!.text;
    for (const step of ["Idea", "Inbox", "Plan", "Grill + project", "Spec", "Tickets", "Build", "Check", "Done"])
      expect(flow).toContain(`. ${step} |`);
    expect(flow).toContain("`/sw:check`");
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
