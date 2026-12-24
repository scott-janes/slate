import { describe, expect, it } from "vitest";
import { contrast } from "./contrast";
import { THEMES, type ThemeTokens } from "./themes";

/** Text drawn on a background, as slate draws it: [text, background]. */
const TEXT_PAIRS: [string, (t: ThemeTokens) => [string, string]][] = [
  ["chrome.fg on chrome.bg", (t) => [t.chrome.fg, t.chrome.bg]],
  ["chrome.fg on chrome.sidebar", (t) => [t.chrome.fg, t.chrome.sidebar]],
  ["chrome.fg on chrome.selected", (t) => [t.chrome.fg, t.chrome.selected]],
  ["chrome.fg on chrome.hover", (t) => [t.chrome.fg, t.chrome.hover]],
  ["chrome.muted on chrome.bg", (t) => [t.chrome.muted, t.chrome.bg]],
  ["chrome.muted on chrome.sidebar", (t) => [t.chrome.muted, t.chrome.sidebar]],
  ["chrome.muted on chrome.hover", (t) => [t.chrome.muted, t.chrome.hover]],
  ["chrome.accent on chrome.bg", (t) => [t.chrome.accent, t.chrome.bg]],
  ["chrome.accent on chrome.sidebar", (t) => [t.chrome.accent, t.chrome.sidebar]],
  ["chrome.accentFg on chrome.accent", (t) => [t.chrome.accentFg, t.chrome.accent]],
  ["chrome.danger on chrome.bg", (t) => [t.chrome.danger, t.chrome.bg]],
  ["editor.fg on editor.bg", (t) => [t.editor.fg, t.editor.bg]],
  ["editor.fg on editor.selection", (t) => [t.editor.fg, t.editor.selection]],
  ["preview.fg on preview.bg", (t) => [t.preview.fg, t.preview.bg]],
  ["preview.heading on preview.bg", (t) => [t.preview.heading, t.preview.bg]],
  ["preview.link on preview.bg", (t) => [t.preview.link, t.preview.bg]],
  ["preview.quoteFg on preview.bg", (t) => [t.preview.quoteFg, t.preview.bg]],
  ["preview.codeFg on preview.codeBg", (t) => [t.preview.codeFg, t.preview.codeBg]],
  ["preview.fg on preview.tableHeaderBg", (t) => [t.preview.fg, t.preview.tableHeaderBg]],
  ["code.fg on code.bg", (t) => [t.code.fg, t.code.bg]],
  ["chips.fg on chips.bg", (t) => [t.chips.fg, t.chips.bg]],
  ...(["awaitingYou", "inProgress", "blocked", "done", "priority1", "priority2", "priority3", "agent", "project"] as const).map(
    (k): [string, (t: ThemeTokens) => [string, string]] => [`chips.${k} on chips.bg`, (t) => [t.chips[k], t.chips.bg]],
  ),
  ...(["write", "plan", "review", "insights", "today"] as const).map(
    (k): [string, (t: ThemeTokens) => [string, string]] => [`modes.fg on modes.${k}`, (t) => [t.modes.fg, t.modes[k]]],
  ),
];

describe("contrast", () => {
  it("is the WCAG ratio of two colours", () => {
    expect(contrast("#000000", "#ffffff")).toBeCloseTo(21, 1);
    expect(contrast("#ffffff", "#ffffff")).toBeCloseTo(1, 5);
    expect(contrast("#e6e3da", "#22272e")).toBeCloseTo(11.71, 1);
  });

  it("every theme's text reaches 4.5:1 on what it is drawn on", () => {
    const failures: string[] = [];
    for (const t of THEMES) {
      for (const [name, pair] of TEXT_PAIRS) {
        const [fg, bg] = pair(t.tokens);
        const ratio = contrast(fg, bg);
        if (ratio < 4.5) failures.push(`${t.id}: ${name} ${fg} on ${bg} is ${ratio.toFixed(2)}`);
      }
    }
    expect(failures).toEqual([]);
  });
});
