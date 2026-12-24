import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import Help from "./Help.svelte";
import { topicsOf } from "./topics";

const topics = topicsOf({
  "help/01-start.md": "# Start\n\nWelcome. See [the Board](02-board.md).\n\n## Spaces\n\nA folder.\n\n### Pages\n\nFiles.\n",
  "help/02-board.md": "# The Board\n\nColumns and cards.\n\n## Keys\n\n`h` `l` move.\n",
  "help/03-end.md": "# The end\n\nNothing else about cards.\n",
});

const article = () => screen.getByRole("article");
const topicNav = () => screen.getByRole("navigation", { name: "Help topics" });

describe("Help", () => {
  it("lists every topic and shows the first, rendered", () => {
    render(Help, { topics });

    expect(within(topicNav()).getAllByRole("button").map((b) => b.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "1 Start",
      "2 The Board",
      "3 The end",
    ]);
    expect(within(topicNav()).getByRole("button", { name: /Start/ })).toHaveAttribute("aria-current", "page");
    expect(within(article()).getByRole("heading", { level: 1 })).toHaveTextContent("Start");
    expect(article()).toHaveClass("preview");
  });

  it("a topic in the list opens it", async () => {
    render(Help, { topics });

    await userEvent.click(within(topicNav()).getByRole("button", { name: /The end/ }));

    expect(article()).toHaveAccessibleName("The end");
  });

  it("the table of contents lists the topic's headings, linked to them", () => {
    render(Help, { topics });
    const toc = screen.getByRole("navigation", { name: "On this page" });

    expect(within(toc).getAllByRole("link").map((a) => [a.textContent, a.getAttribute("href")])).toEqual([
      ["Spaces", "#spaces"],
      ["Pages", "#pages"],
    ]);
    expect(within(article()).getByRole("heading", { name: "Spaces" })).toHaveAttribute("id", "spaces");
  });

  it("previous and next go through the topics in order", async () => {
    render(Help, { topics });
    const pager = () => screen.getByRole("navigation", { name: "Previous and next" });

    expect(within(pager()).queryByRole("button", { name: /Previous/ })).toBeNull();
    await userEvent.click(within(pager()).getByRole("button", { name: /Next.*The Board/ }));
    expect(article()).toHaveAccessibleName("The Board");
    await userEvent.click(within(pager()).getByRole("button", { name: /Previous.*Start/ }));
    expect(article()).toHaveAccessibleName("Start");
  });

  it("a link to another topic opens it", async () => {
    render(Help, { topics });

    await userEvent.click(within(article()).getByRole("link", { name: "the Board" }));

    expect(article()).toHaveAccessibleName("The Board");
  });

  it("search lists the topics that match with the line that did; <cr> opens the first", async () => {
    render(Help, { topics });
    const search = screen.getByRole("searchbox", { name: "Search Help" });

    await userEvent.type(search, "cards");
    const results = screen.getByRole("list", { name: "Search results" });
    expect(within(results).getAllByRole("button").map((b) => b.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "The Board Columns and cards.",
      "The end Nothing else about cards.",
    ]);
    await userEvent.keyboard("{Enter}");
    expect(article()).toHaveAccessibleName("The Board");
    expect(search).toHaveValue("");

    await userEvent.type(search, "nowhere");
    expect(screen.getByText(/Nothing in Help matches "nowhere"/)).toBeInTheDocument();
  });

  it("opens at the topic asked for", () => {
    render(Help, { topics, topic: "end" });

    expect(article()).toHaveAccessibleName("The end");
  });

  it("[ and ] go to the previous and next topic, / searches", async () => {
    const { component } = render(Help, { topics });
    const press = (key: string) => component.key(new KeyboardEvent("keydown", { key }));

    expect(press("]")).toBe(true);
    expect(await screen.findByRole("article", { name: "The Board" })).toBeInTheDocument();
    press("[");
    expect(await screen.findByRole("article", { name: "Start" })).toBeInTheDocument();
    press("/");
    await new Promise((r) => setTimeout(r));
    expect(screen.getByRole("searchbox", { name: "Search Help" })).toHaveFocus();
  });
});
