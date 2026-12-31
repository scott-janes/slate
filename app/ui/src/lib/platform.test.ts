import { afterEach, describe, expect, it } from "vitest";
import { isCmd, keysHere, osOf, setOs } from "./platform";

afterEach(() => void setOs("mac"));

describe("the system", () => {
  it("is read from the webview's platform", () => {
    expect(["MacIntel", "Win32", "Linux x86_64", ""].map(osOf)).toEqual(["mac", "windows", "linux", "mac"]);
  });

  it("writes keys as its keyboard has them", () => {
    const keys = ["⌘⇧O", "⌘,", "⌘\\", "⌘↵", "⌃C", "⌘⇧Space", "`⌘`", "Settings (⌘,)", "SPC f f", "<c-y>"];
    expect(keys.map(keysHere)).toEqual(keys);
    setOs("linux");
    expect(keys.map(keysHere)).toEqual([
      "Ctrl+Shift+O",
      "Ctrl+,",
      "Ctrl+\\",
      "Ctrl+Enter",
      "Ctrl+C",
      "Ctrl+Shift+Space",
      "`Ctrl`",
      "Settings (Ctrl+,)",
      "SPC f f",
      "<c-y>",
    ]);
  });

  it("has ⌘ for a shortcut's cmd on macOS and Ctrl elsewhere", () => {
    const ctrl = new KeyboardEvent("keydown", { ctrlKey: true });
    const meta = new KeyboardEvent("keydown", { metaKey: true });
    expect([isCmd(ctrl), isCmd(meta)]).toEqual([false, true]);
    setOs("windows");
    expect([isCmd(ctrl), isCmd(meta)]).toEqual([true, false]);
  });
});
