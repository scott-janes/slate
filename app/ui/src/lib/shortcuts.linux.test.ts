// The shortcuts off macOS, where `cmd` is the Ctrl key.
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { setOs } from "./platform";
import { keyEvents } from "./press";
import { globalActionOf, shortcutOf, showShortcut } from "./shortcuts";

const key = (init: KeyboardEventInit) => new KeyboardEvent("keydown", init);
const shortcuts = {
  "quick-switcher": "cmd+p",
  "command-palette": "cmd+shift+p",
  "quick-capture": "cmd+shift+space",
  "toggle-preview": "ctrl+g",
  "run-agent": "cmd+enter",
};

describe("on Linux", () => {
  beforeAll(() => void setOs("linux"));
  afterAll(() => void setOs("mac"));

  it("Ctrl is cmd, and Super is the desktop's", () => {
    expect(shortcutOf(key({ key: "P", code: "KeyP", ctrlKey: true, shiftKey: true }))).toBe("cmd+shift+p");
    expect(shortcutOf(key({ key: "p", code: "KeyP", metaKey: true }))).toBeNull();
    expect(globalActionOf(key({ key: "p", code: "KeyP", ctrlKey: true }), shortcuts)).toBe("quick-switcher");
    expect(globalActionOf(key({ key: "Enter", code: "Enter", ctrlKey: true }), shortcuts)).toBe("run-agent");
  });

  it("one a Mac's config writes with ctrl works too", () => {
    expect(globalActionOf(key({ key: "g", code: "KeyG", ctrlKey: true }), shortcuts)).toBe("toggle-preview");
  });

  it("they show as the keyboard names them, and a click on one presses Ctrl", () => {
    expect(["cmd+shift+p", "cmd++", "cmd+\\", "cmd+enter", "cmd+shift+space", "alt+left", ""].map(showShortcut)).toEqual([
      "Ctrl+Shift+P",
      "Ctrl++",
      "Ctrl+\\",
      "Ctrl+Enter",
      "Ctrl+Shift+Space",
      "Alt+←",
      "none",
    ]);
    expect(keyEvents("⌘↵")).toEqual([{ ctrlKey: true, key: "Enter" }]);
  });
});
