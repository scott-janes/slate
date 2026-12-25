import { describe, expect, it } from "vitest";
import { applyHunk, revertHunk } from "../test-fakes";
import { countLines, diffLines, signs, wordDiff } from "./diff";

const OLD = "## Tasks\n- [ ] Build [status: todo]\n- [ ] Wire\n- [x] Pins\n\nInbox --> Board\n";
const NEW = "## Tasks\n- [ ] Build [status: in-progress]\n- [ ] Wire\n- [ ] Filters\n- [x] Pins\n\n";

describe("line diffs", () => {
  it("are hunks with no context, as slate-core's", () => {
    expect(diffLines(OLD, NEW)).toEqual([
      { old_start: 1, old: ["- [ ] Build [status: todo]"], new_start: 1, new: ["- [ ] Build [status: in-progress]"] },
      { old_start: 3, old: [], new_start: 3, new: ["- [ ] Filters"] },
      { old_start: 5, old: ["Inbox --> Board"], new_start: 6, new: [] },
    ]);
    expect(countLines(diffLines(OLD, NEW))).toEqual({ added: 2, removed: 2 });
    expect(diffLines("a\n", "a\n")).toEqual([]);
  });

  it("the fakes apply and revert one hunk at a time, as slate-core does", () => {
    const hunks = diffLines(OLD, NEW);
    expect(revertHunk(NEW, hunks[2])).toBe(`${NEW}Inbox --> Board\n`);
    expect(applyHunk(OLD, hunks[0])).toBe(OLD.replace("todo", "in-progress"));
  });

  it("mark added, changed and removed lines for the gutter", () => {
    expect(signs(OLD, NEW)).toEqual([
      { line: 2, kind: "changed" },
      { line: 4, kind: "added" },
      { line: 6, kind: "removed" },
    ]);
    expect(signs("gone\nkept\n", "kept\n")).toEqual([{ line: 1, kind: "removed" }]);
  });
});

describe("word diffs", () => {
  it("highlight only the words that changed", () => {
    const { old, next } = wordDiff("- [ ] Build [status: todo]", "- [ ] Build [status: in-progress] [priority: 1]");
    expect(old.filter((p) => p.changed).map((p) => p.text)).toEqual(["todo"]);
    expect(next.filter((p) => p.changed).map((p) => p.text)).toEqual(["in-progress", " [priority: 1]"]);
    expect(old.map((p) => p.text).join("")).toBe("- [ ] Build [status: todo]");
  });
});
