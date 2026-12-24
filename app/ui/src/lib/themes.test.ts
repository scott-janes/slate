import { describe, expect, it } from "vitest";
import { applyTheme, cssVariables, THEMES, theme } from "./themes";

describe("themes", () => {
  it("are the six built-ins, Tokyo Night Moon first", () => {
    expect(THEMES.map((t) => t.id)).toEqual([
      "tokyo-night-moon",
      "tokyo-night-storm",
      "tokyo-night-night",
      "tokyo-night-day",
      "catppuccin-mocha",
      "catppuccin-latte",
    ]);
  });

  it("every theme sets the same tokens, each a hex colour", () => {
    const names = Object.keys(cssVariables(THEMES[0].tokens)).sort();
    for (const t of THEMES) {
      const vars = cssVariables(t.tokens);
      expect(Object.keys(vars).sort(), t.id).toEqual(names);
      for (const [name, value] of Object.entries(vars)) {
        expect(value, `${t.id} ${name}`).toMatch(/^#[0-9a-f]{6}$/);
      }
    }
    // Every part of slate that draws colour has tokens, used or not yet.
    for (const group of ["chrome", "editor", "syntax", "preview", "code", "mermaid", "chips"]) {
      expect(names.some((n) => n.startsWith(`--${group}-`)), group).toBe(true);
    }
  });

  it("use the official palettes' backgrounds and text", () => {
    const bgFg = (id: Parameters<typeof theme>[0]) => [theme(id).tokens.editor.bg, theme(id).tokens.editor.fg];
    expect(bgFg("tokyo-night-moon")).toEqual(["#222436", "#c8d3f5"]);
    expect(bgFg("tokyo-night-storm")).toEqual(["#24283b", "#c0caf5"]);
    expect(bgFg("tokyo-night-night")).toEqual(["#1a1b26", "#c0caf5"]);
    expect(bgFg("tokyo-night-day")).toEqual(["#e1e2e7", "#3760bf"]);
    expect(bgFg("catppuccin-mocha")).toEqual(["#1e1e2e", "#cdd6f4"]);
    expect(bgFg("catppuccin-latte")).toEqual(["#eff1f5", "#4c4f69"]);
  });

  it("applyTheme sets kebab-case CSS variables and the colour scheme", () => {
    const root = document.createElement("div");

    applyTheme(root, "tokyo-night-day");

    expect(root.style.getPropertyValue("--syntax-heading-1")).toBe("#2e7de9");
    expect(root.style.getPropertyValue("--mermaid-primary-border-color")).toBe("#2e7de9");
    expect(root.style.getPropertyValue("--chips-in-progress")).toBe("#2e7de9");
    expect(root.style.colorScheme).toBe("light");
  });
});
