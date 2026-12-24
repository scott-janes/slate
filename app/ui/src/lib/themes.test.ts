import { describe, expect, it } from "vitest";
import { applyTheme, cssVariables, THEMES, theme } from "./themes";

describe("themes", () => {
  it("are the eight built-ins, Tokyo Night Moon (the default) first, then the slate pair", () => {
    expect(THEMES.map((t) => t.id)).toEqual([
      "tokyo-night-moon",
      "tokyo-night-storm",
      "tokyo-night-night",
      "tokyo-night-day",
      "catppuccin-mocha",
      "catppuccin-latte",
      "slate-dark",
      "slate-light",
    ]);
    expect(theme("slate-dark").label).toBe("Slate Dark");
    expect(theme("slate-light").label).toBe("Slate Light");
  });

  it("every theme colours the five app modes, with the text drawn on them", () => {
    const modes = (id: Parameters<typeof theme>[0]) => theme(id).tokens.modes;
    expect(modes("tokyo-night-moon")).toEqual({
      fg: "#222436",
      write: "#82aaff",
      plan: "#c099ff",
      review: "#ff966c",
      insights: "#86e1fc",
      today: "#c3e88d",
    });
    expect(modes("tokyo-night-storm")).toEqual({
      fg: "#24283b",
      write: "#7aa2f7",
      plan: "#bb9af7",
      review: "#ff9e64",
      insights: "#7dcfff",
      today: "#9ece6a",
    });
    expect(modes("tokyo-night-night").fg).toBe("#1a1b26");
    expect(modes("tokyo-night-day")).toEqual({
      fg: "#e1e2e7",
      write: "#1f5fbd",
      plan: "#7847bd",
      review: "#985000",
      insights: "#006a83",
      today: "#4f6a33",
    });
    expect(modes("catppuccin-mocha")).toEqual({
      fg: "#1e1e2e",
      write: "#89b4fa",
      plan: "#cba6f7",
      review: "#fab387",
      insights: "#89dceb",
      today: "#a6e3a1",
    });
    expect(modes("catppuccin-latte")).toEqual({
      fg: "#11111b",
      write: "#7287fd",
      plan: "#ea76cb",
      review: "#fe640b",
      insights: "#04a5e5",
      today: "#40a02b",
    });
    expect(modes("slate-dark")).toEqual({
      fg: "#22272e",
      write: "#7ca9cd",
      plan: "#bc9ac3",
      review: "#e39f62",
      insights: "#83bcb2",
      today: "#8cba83",
    });
    expect(modes("slate-light")).toEqual({
      fg: "#eeede8",
      write: "#285276",
      plan: "#643d6c",
      review: "#9b450d",
      insights: "#2f5c55",
      today: "#385c31",
    });
  });

  it("the slate themes' line numbers are the ~3:1 greys, the current line in ochre", () => {
    const gutter = (id: Parameters<typeof theme>[0]) => [
      theme(id).tokens.editor.gutterFg,
      theme(id).tokens.editor.gutterFgActive,
    ];
    expect(gutter("slate-dark")).toEqual(["#68727c", "#d8b877"]);
    expect(gutter("slate-light")).toEqual(["#7f8993", "#6a510f"]);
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
    for (const group of ["chrome", "editor", "syntax", "preview", "code", "mermaid", "chips", "modes"]) {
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
    expect(bgFg("slate-dark")).toEqual(["#22272e", "#e6e3da"]);
    expect(bgFg("slate-light")).toEqual(["#eeede8", "#262b31"]);
  });

  it("applyTheme sets kebab-case CSS variables and the colour scheme", () => {
    const root = document.createElement("div");

    applyTheme(root, "tokyo-night-day");

    expect(root.style.getPropertyValue("--syntax-heading-1")).toBe("#2e7de9");
    expect(root.style.getPropertyValue("--mermaid-primary-border-color")).toBe("#2e7de9");
    // Chip text darkened to reach 4.5:1 on the chips and the editor (see `legible`).
    expect(root.style.getPropertyValue("--chips-in-progress")).toBe("#1e539a");
    expect(root.style.colorScheme).toBe("light");
  });
});
