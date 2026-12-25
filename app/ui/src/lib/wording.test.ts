// TICK-036: four nouns that don't overlap (Space, Page, card, task). The
// words they replaced ("Page card", "Unfiled", "file to project") appear
// nowhere the user reads: the UI's sources (comments aside) and Help.
import { describe, expect, it } from "vitest";

const ui = import.meta.glob<string>("../**/*.{svelte,ts}", { query: "?raw", import: "default", eager: true });
const help = import.meta.glob<string>("../../../../docs/help/*.md", { query: "?raw", import: "default", eager: true });

/** UI files the user reads from: not tests, the fake backend or test fixtures. */
const shown = Object.entries(ui).filter(([file]) => !/\.test\.ts$|test-fakes|fixture/.test(file));

/** A source without its comments (`/* … *\/`, `<!-- … -->`, and `//` to the line's end outside a string). */
function withoutComments(text: string): string {
  return text
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/(^|[\s;{}(),])\/\/.*$/gm, "$1");
}

const OLD = [/\bpage cards?\b/i, /\bUnfiled\b/, /\bfile to project\b/i];

/** Each `file:line: text` where an old word is left. */
function leftovers(files: [string, string][]): string[] {
  return files.flatMap(([file, text]) =>
    text.split("\n").flatMap((line, i) => (OLD.some((re) => re.test(line)) ? [`${file}:${i + 1}: ${line.trim()}`] : [])),
  );
}

describe("the UI's words", () => {
  it("reads the UI's sources and Help", () => {
    expect(shown.length).toBeGreaterThan(50);
    expect(Object.keys(help).length).toBeGreaterThan(10);
  });

  it("drops comments, not code or text", () => {
    expect(withoutComments('a // Page card\nb /* Unfiled */ c <!-- x -->"https://x"')).toBe('a \nb  c "https://x"');
  });

  it('says card, task, No project and Move to project: never "Page card", "Unfiled" or "file to project"', () => {
    const files: [string, string][] = [...shown.map(([f, t]): [string, string] => [f, withoutComments(t)]), ...Object.entries(help)];
    expect(leftovers(files)).toEqual([]);
  });

  it("catches each old word", () => {
    expect(leftovers([["x", "New Page card\nOnly Unfiled\nFile to project…\nNo project"]])).toEqual([
      "x:1: New Page card",
      "x:2: Only Unfiled",
      "x:3: File to project…",
    ]);
  });
});
