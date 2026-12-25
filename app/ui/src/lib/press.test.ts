// A click presses its key: what a hint's keys stand for, as keydowns.
import { describe, expect, it } from "vitest";
import { hintKeys, keyEvents, press } from "./press";

describe("keyEvents", () => {
  it("reads single keys, sequences, named keys and Ctrl chords", () => {
    expect(keyEvents("x")).toEqual([{ key: "x" }]);
    expect(keyEvents("]c")).toEqual([{ key: "]" }, { key: "c" }]);
    expect(keyEvents("gA")).toEqual([{ key: "g" }, { key: "A" }]);
    expect(keyEvents("<cr>")).toEqual([{ key: "Enter" }]);
    expect(keyEvents("<esc>")).toEqual([{ key: "Escape" }]);
    expect(keyEvents("<c-y>")).toEqual([{ key: "y", ctrlKey: true }]);
    expect(keyEvents("<c-enter>")).toEqual([{ key: "Enter", ctrlKey: true }]);
    expect(keyEvents("<tab>")).toEqual([{ key: "Tab" }]);
  });

  it("reads the leader as Space, and macOS symbols", () => {
    expect(keyEvents("SPC g d")).toEqual([{ key: " " }, { key: "g" }, { key: "d" }]);
    expect(keyEvents("SPC 2")).toEqual([{ key: " " }, { key: "2" }]);
    expect(keyEvents("⌃C")).toEqual([{ ctrlKey: true, key: "c" }]);
    expect(keyEvents("⌘↵")).toEqual([{ metaKey: true, key: "Enter" }]);
  });

  it("keeps a lone < or / as the key it is", () => {
    expect(keyEvents("<")).toEqual([{ key: "<" }]);
    expect(keyEvents("/")).toEqual([{ key: "/" }]);
  });
});

describe("hintKeys", () => {
  it("splits a hint's alternatives", () => {
    expect(hintKeys("j/k")).toEqual(["j", "k"]);
    expect(hintKeys("h l")).toEqual(["h", "l"]);
    expect(hintKeys("[ ]")).toEqual(["[", "]"]);
    expect(hintKeys("< >")).toEqual(["<", ">"]);
    expect(hintKeys("<cr>/l")).toEqual(["<cr>", "l"]);
    expect(hintKeys("<c-j>/<c-k>")).toEqual(["<c-j>", "<c-k>"]);
  });

  it("keeps a sequence, a range's first key, / and the leader whole", () => {
    expect(hintKeys("]c")).toEqual(["]c"]);
    expect(hintKeys("1-6")).toEqual(["1"]);
    expect(hintKeys("/")).toEqual(["/"]);
    expect(hintKeys("SPC g d")).toEqual(["SPC g d"]);
    expect(hintKeys("?")).toEqual(["?"]);
  });
});

describe("press", () => {
  it("sends bubbling keydowns from the target, in order", () => {
    const host = document.createElement("div");
    const button = document.createElement("button");
    host.append(button);
    const seen: string[] = [];
    host.addEventListener("keydown", (e) => seen.push(`${e.ctrlKey ? "C-" : ""}${e.key}`));
    press(button, "]c");
    press(button, "<c-s>");
    expect(seen).toEqual(["]", "c", "C-s"]);
  });
});
