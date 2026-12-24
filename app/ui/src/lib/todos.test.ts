// "Grill with Claude" on a todo: `/sw:grill <slate link>`, the link encoded
// as slate-core's `Link::open` (see "slate:// links" in docs/space-format.md).
import { describe, expect, it } from "vitest";
import type { Card } from "./api";
import { grillCommand, openLink } from "./todos";

const card = (more: Partial<Card>): Card => ({
  id: "todo.md:1:x",
  space: "notes",
  path: "todo.md",
  line: 1,
  title: "Book dentist",
  done: false,
  status: "todo",
  project: null,
  kind: null,
  agent: "claude",
  priority: null,
  done_date: null,
  due: null,
  group: null,
  personal: true,
  round: null,
  ...more,
});

describe("grillCommand", () => {
  it("links the todo's Page, then its title", () => {
    expect(grillCommand(card({}))).toBe("/sw:grill slate://notes/open/todo Book dentist");
  });

  it("links the plan a todo was made into", () => {
    expect(grillCommand(card({ title: "[[inbox/Draft slate modes]]", done: true }))).toBe(
      "/sw:grill slate://notes/open/inbox/Draft%20slate%20modes",
    );
  });
});

describe("openLink", () => {
  it("percent-encodes each segment as the core does (link-open-path), dropping .md", () => {
    expect(openLink("work", "Inbox/auth flow.md")).toBe("slate://work/open/Inbox/auth%20flow");
    expect(openLink("work", "a/(b)!'*.md")).toBe("slate://work/open/a/%28b%29%21%27%2A");
  });
});
