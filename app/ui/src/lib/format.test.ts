// Format (SPEC-001, TICK-005): the open Page tidied by prettier's markdown
// formatter, the real one, loaded on demand. The frontmatter and
// `<!-- claude: -->` comments come back byte for byte.
import { describe, expect, it } from "vitest";
import { formatPage } from "./format";

const MESSY = `---
type: plan
status:   awaiting-you
uid: k3f9x2qa
---
#   Slate improvements
<!-- claude: bug: ask for a repro first -->
Some  prose that   stays on one line, however long the line runs on and on past eighty characters.

* one
+ two
- three

| Key | What it does |
|---|---|
| SPC f g | search every Page |
| R | run |
`;

const TIDY = `---
type: plan
status:   awaiting-you
uid: k3f9x2qa
---

# Slate improvements

<!-- claude: bug: ask for a repro first -->

Some prose that stays on one line, however long the line runs on and on past eighty characters.

- one

* two

- three

| Key     | What it does      |
| ------- | ----------------- |
| SPC f g | search every Page |
| R       | run               |
`;

describe("formatPage", () => {
  it("tidies headings, lists and tables, keeping the frontmatter and claude comments byte for byte", async () => {
    expect(await formatPage(MESSY)).toBe(TIDY);
  });

  it("leaves a Page already formatted as it is", async () => {
    expect(await formatPage(TIDY)).toBe(TIDY);
  });

  it("formats a Page without frontmatter", async () => {
    expect(await formatPage("#  Notes\n* a\n")).toBe("# Notes\n\n- a\n");
  });
});
