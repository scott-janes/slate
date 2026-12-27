import { describe, expect, it } from "vitest";
import { linkAt, resolveRelative, wikiPath } from "./links";

/** The format document: every file in `docs/space-format/`, one after another. */
const FORMAT_DOC = Object.values(
  import.meta.glob<string>("../../../../docs/space-format/*.md", { query: "?raw", import: "default", eager: true }),
).join("\n");

/** The text of the first fenced block of the format doc's example `id`. */
function example(id: string): string {
  const after = FORMAT_DOC.split(`#### Example: ${id}\n`)[1];
  if (!after) throw new Error(`no example ${id}`);
  return after.split("```text\n")[1].split("\n```")[0];
}

describe("the format doc's link-targets example (slate-core's links graph is tested on it too)", () => {
  for (const line of example("link-targets").split("\n")) {
    const [from, link, want] = line.split(" → ");
    it(`${link} from ${from} is ${want}`, () => {
      expect(linkAt(link, 0, from)).toBe(want === "none" ? null : want);
    });
  }
});

describe("wikiPath", () => {
  it("is the Page name with .md, without a heading or label", () => {
    expect(wikiPath("Projects/slate/GLOSSARY")).toBe("Projects/slate/GLOSSARY.md");
    expect(wikiPath("plans/v1/plan#Goals|the plan")).toBe("plans/v1/plan.md");
    expect(wikiPath("notes/idea.md")).toBe("notes/idea.md");
    expect(wikiPath(" |x")).toBeNull();
  });
});

describe("resolveRelative", () => {
  it("resolves against the linking Page's folder", () => {
    expect(resolveRelative("plans/v1/tickets/TICK-001.md", "../plan.md")).toBe("plans/v1/plan.md");
    expect(resolveRelative("Inbox/x.md", "auth%20flow.md#top")).toBe("Inbox/auth flow.md");
    expect(resolveRelative("a.md", "./b/c.md")).toBe("b/c.md");
  });

  it("is null for URLs, absolute paths, other files and links leaving the Space", () => {
    expect(resolveRelative("a.md", "https://e.com/x.md")).toBeNull();
    expect(resolveRelative("a.md", "slate://notes/open/x")).toBeNull();
    expect(resolveRelative("a.md", "/x.md")).toBeNull();
    expect(resolveRelative("a.md", "x.png")).toBeNull();
    expect(resolveRelative("b/a.md", "../../x.md")).toBeNull();
  });
});

describe("linkAt", () => {
  const line = "See [[plans/v1/plan|the plan]] and [the ticket](tickets/T1.md).";
  it("finds the wiki link or markdown link under the cursor", () => {
    expect(linkAt(line, 4, "plans/v1/x.md")).toBe("plans/v1/plan.md");
    expect(linkAt(line, 12, "plans/v1/x.md")).toBe("plans/v1/plan.md");
    expect(linkAt(line, 40, "plans/v1/x.md")).toBe("plans/v1/tickets/T1.md");
  });

  it("is null between links", () => {
    expect(linkAt(line, 0, "x.md")).toBeNull();
    expect(linkAt(line, 32, "x.md")).toBeNull();
  });
});
