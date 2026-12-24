import { describe, expect, it } from "vitest";
import { globalActionOf, shortcutOf, showShortcut } from "./shortcuts";

const key = (init: KeyboardEventInit) => new KeyboardEvent("keydown", init);

describe("shortcutOf", () => {
  it("names modifiers in the order cmd, ctrl, alt, shift, then the key", () => {
    expect(shortcutOf(key({ key: "P", code: "KeyP", metaKey: true, shiftKey: true }))).toBe("cmd+shift+p");
    expect(shortcutOf(key({ key: "π", code: "KeyP", altKey: true, ctrlKey: true }))).toBe("ctrl+alt+p");
    expect(shortcutOf(key({ key: " ", code: "Space", metaKey: true, shiftKey: true }))).toBe("cmd+shift+space");
    expect(shortcutOf(key({ key: "\\", code: "Backslash", metaKey: true }))).toBe("cmd+\\");
    expect(shortcutOf(key({ key: "F5", code: "F5", altKey: true }))).toBe("alt+f5");
  });

  it("is nothing without cmd, ctrl or alt, or for a modifier alone", () => {
    expect(shortcutOf(key({ key: "p", code: "KeyP" }))).toBeNull();
    expect(shortcutOf(key({ key: "P", code: "KeyP", shiftKey: true }))).toBeNull();
    expect(shortcutOf(key({ key: "Meta", code: "MetaLeft", metaKey: true }))).toBeNull();
  });
});

describe("showShortcut", () => {
  it("shows the Mac symbols", () => {
    expect(showShortcut("cmd+shift+p")).toBe("⌘⇧P");
    expect(showShortcut("ctrl+alt+space")).toBe("⌃⌥Space");
    expect(showShortcut("cmd++")).toBe("⌘+");
    expect(showShortcut("")).toBe("none");
  });
});

describe("globalActionOf", () => {
  it("finds the action bound to a key, ignoring unbound ones", () => {
    const shortcuts = {
      "quick-switcher": "cmd+p",
      "command-palette": "cmd+shift+p",
      "quick-capture": "",
      "toggle-preview": "cmd+\\",
      "run-agent": "cmd+enter",
    } as const;
    expect(globalActionOf(key({ key: "p", code: "KeyP", metaKey: true }), shortcuts)).toBe("quick-switcher");
    expect(globalActionOf(key({ key: "P", code: "KeyP", metaKey: true, shiftKey: true }), shortcuts)).toBe("command-palette");
    expect(globalActionOf(key({ key: "k", code: "KeyK", metaKey: true }), shortcuts)).toBeNull();
  });
});
