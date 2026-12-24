// The built-in themes. Each is a full set of colour tokens for every part
// of slate that draws colour: app chrome, the editor (incl. CodeMirror
// syntax), the preview, code highlighting, Mermaid and Card chips.
//
// Palettes are the official ones, copied from:
//   tokyonight.nvim  lua/tokyonight/colors/{moon,storm,night}.lua and
//                    extras/lua/tokyonight_{moon,storm,night,day}.lua
//   catppuccin       github.com/catppuccin/palette palette.json (mocha, latte)
// The token mapping follows how those projects colour the same things in
// Neovim (headings, search, cursor line, line numbers).
import type { ThemeId } from "./api";

export interface ThemeTokens {
  dark: boolean;
  chrome: {
    bg: string;
    sidebar: string;
    hover: string;
    selected: string;
    fg: string;
    muted: string;
    border: string;
    accent: string;
    accentFg: string;
    danger: string;
  };
  editor: {
    bg: string;
    fg: string;
    gutterBg: string;
    gutterFg: string;
    gutterFgActive: string;
    cursor: string;
    selection: string;
    activeLine: string;
    match: string;
    frontmatter: string;
  };
  /** Markdown in the editor. */
  syntax: {
    heading1: string;
    heading2: string;
    heading3: string;
    heading4: string;
    heading5: string;
    heading6: string;
    emphasis: string;
    strong: string;
    link: string;
    url: string;
    code: string;
    quote: string;
    list: string;
    rule: string;
    meta: string;
  };
  /** Rendered markdown (TICK-006). */
  preview: {
    bg: string;
    fg: string;
    heading: string;
    link: string;
    codeBg: string;
    codeFg: string;
    quoteBorder: string;
    quoteFg: string;
    tableBorder: string;
    tableHeaderBg: string;
    rule: string;
  };
  /** Fenced code, in the editor and the preview. */
  code: {
    bg: string;
    fg: string;
    comment: string;
    keyword: string;
    string: string;
    number: string;
    function: string;
    variable: string;
    type: string;
    constant: string;
    operator: string;
    punctuation: string;
    tag: string;
    attribute: string;
  };
  /** Mermaid `themeVariables` (TICK-006). */
  mermaid: {
    background: string;
    primaryColor: string;
    primaryTextColor: string;
    primaryBorderColor: string;
    secondaryColor: string;
    tertiaryColor: string;
    lineColor: string;
    textColor: string;
    noteBkgColor: string;
    noteTextColor: string;
  };
  /** Card attribute chips (Board, later tickets). */
  chips: {
    bg: string;
    fg: string;
    awaitingYou: string;
    inProgress: string;
    blocked: string;
    done: string;
    priority1: string;
    priority2: string;
    priority3: string;
    agent: string;
    project: string;
  };
}

/** A tokyonight.nvim palette, with the computed colours from its extras. */
interface TokyoNight {
  bg: string;
  bg_dark: string;
  bg_dark1: string;
  bg_highlight: string;
  bg_visual: string;
  bg_search: string;
  border: string;
  blue: string;
  blue1: string;
  blue5: string;
  comment: string;
  cyan: string;
  dark3: string;
  dark5: string;
  fg: string;
  fg_dark: string;
  fg_gutter: string;
  green: string;
  green1: string;
  magenta: string;
  orange: string;
  purple: string;
  red: string;
  red1: string;
  teal: string;
  yellow: string;
}

const tokyoStorm: TokyoNight = {
  bg: "#24283b",
  bg_dark: "#1f2335",
  bg_dark1: "#1b1e2d",
  bg_highlight: "#292e42",
  bg_visual: "#2e3c64",
  bg_search: "#3d59a1",
  border: "#1d202f",
  blue: "#7aa2f7",
  blue1: "#2ac3de",
  blue5: "#89ddff",
  comment: "#565f89",
  cyan: "#7dcfff",
  dark3: "#545c7e",
  dark5: "#737aa2",
  fg: "#c0caf5",
  fg_dark: "#a9b1d6",
  fg_gutter: "#3b4261",
  green: "#9ece6a",
  green1: "#73daca",
  magenta: "#bb9af7",
  orange: "#ff9e64",
  purple: "#9d7cd8",
  red: "#f7768e",
  red1: "#db4b4b",
  teal: "#1abc9c",
  yellow: "#e0af68",
};

const tokyoMoon: TokyoNight = {
  bg: "#222436",
  bg_dark: "#1e2030",
  bg_dark1: "#191b29",
  bg_highlight: "#2f334d",
  bg_visual: "#2d3f76",
  bg_search: "#3e68d7",
  border: "#1b1d2b",
  blue: "#82aaff",
  blue1: "#65bcff",
  blue5: "#89ddff",
  comment: "#636da6",
  cyan: "#86e1fc",
  dark3: "#545c7e",
  dark5: "#737aa2",
  fg: "#c8d3f5",
  fg_dark: "#828bb8",
  fg_gutter: "#3b4261",
  green: "#c3e88d",
  green1: "#4fd6be",
  magenta: "#c099ff",
  orange: "#ff966c",
  purple: "#fca7ea",
  red: "#ff757f",
  red1: "#c53b53",
  teal: "#4fd6be",
  yellow: "#ffc777",
};

const tokyoNight: TokyoNight = {
  ...tokyoStorm,
  bg: "#1a1b26",
  bg_dark: "#16161e",
  bg_dark1: "#0c0e14",
  bg_visual: "#283457",
  border: "#15161e",
};

const tokyoDay: TokyoNight = {
  bg: "#e1e2e7",
  bg_dark: "#d0d5e3",
  bg_dark1: "#c1c9df",
  bg_highlight: "#c4c8da",
  bg_visual: "#b7c1e3",
  bg_search: "#7890dd",
  border: "#b4b5b9",
  blue: "#2e7de9",
  blue1: "#188092",
  blue5: "#006a83",
  comment: "#848cb5",
  cyan: "#007197",
  dark3: "#8990b3",
  dark5: "#68709a",
  fg: "#3760bf",
  fg_dark: "#6172b0",
  fg_gutter: "#a8aecb",
  green: "#587539",
  green1: "#387068",
  magenta: "#9854f1",
  orange: "#b15c00",
  purple: "#7847bd",
  red: "#f52a65",
  red1: "#c64343",
  teal: "#118c74",
  yellow: "#8c6c3e",
};

function tokyonight(c: TokyoNight, dark: boolean): ThemeTokens {
  return {
    dark,
    chrome: {
      bg: c.bg,
      sidebar: c.bg_dark,
      hover: c.bg_highlight,
      selected: c.bg_visual,
      fg: c.fg,
      muted: c.dark5,
      border: c.border,
      accent: c.blue,
      accentFg: c.bg,
      danger: c.red1,
    },
    editor: {
      bg: c.bg,
      fg: c.fg,
      gutterBg: c.bg,
      gutterFg: c.fg_gutter,
      gutterFgActive: c.orange,
      cursor: c.fg,
      selection: c.bg_visual,
      activeLine: c.bg_highlight,
      match: c.bg_search,
      frontmatter: c.comment,
    },
    syntax: {
      heading1: c.blue,
      heading2: c.yellow,
      heading3: c.green,
      heading4: c.teal,
      heading5: c.magenta,
      heading6: c.purple,
      emphasis: c.fg,
      strong: c.fg,
      link: c.teal,
      url: c.cyan,
      code: c.green1,
      quote: c.dark5,
      list: c.orange,
      rule: c.dark3,
      meta: c.comment,
    },
    preview: {
      bg: c.bg,
      fg: c.fg,
      heading: c.blue,
      link: c.blue1,
      codeBg: c.bg_dark,
      codeFg: c.green1,
      quoteBorder: c.dark3,
      quoteFg: c.fg_dark,
      tableBorder: c.fg_gutter,
      tableHeaderBg: c.bg_highlight,
      rule: c.dark3,
    },
    code: {
      bg: c.bg_dark,
      fg: c.fg,
      comment: c.comment,
      keyword: c.magenta,
      string: c.green,
      number: c.orange,
      function: c.blue,
      variable: c.fg,
      type: c.blue1,
      constant: c.orange,
      operator: c.blue5,
      punctuation: c.blue5,
      tag: c.red,
      attribute: c.green1,
    },
    mermaid: {
      background: c.bg,
      primaryColor: c.bg_highlight,
      primaryTextColor: c.fg,
      primaryBorderColor: c.blue,
      secondaryColor: c.bg_dark,
      tertiaryColor: c.bg_dark1,
      lineColor: c.dark5,
      textColor: c.fg,
      noteBkgColor: c.bg_visual,
      noteTextColor: c.fg,
    },
    chips: {
      bg: c.bg_highlight,
      fg: c.fg_dark,
      awaitingYou: c.yellow,
      inProgress: c.blue,
      blocked: c.red,
      done: c.green,
      priority1: c.red,
      priority2: c.orange,
      priority3: c.dark5,
      agent: c.magenta,
      project: c.teal,
    },
  };
}

/** A catppuccin palette (palette.json). */
interface Catppuccin {
  rosewater: string;
  flamingo: string;
  pink: string;
  mauve: string;
  red: string;
  maroon: string;
  peach: string;
  yellow: string;
  green: string;
  teal: string;
  sky: string;
  sapphire: string;
  blue: string;
  lavender: string;
  text: string;
  subtext1: string;
  subtext0: string;
  overlay2: string;
  overlay1: string;
  overlay0: string;
  surface2: string;
  surface1: string;
  surface0: string;
  base: string;
  mantle: string;
  crust: string;
}

const mocha: Catppuccin = {
  rosewater: "#f5e0dc",
  flamingo: "#f2cdcd",
  pink: "#f5c2e7",
  mauve: "#cba6f7",
  red: "#f38ba8",
  maroon: "#eba0ac",
  peach: "#fab387",
  yellow: "#f9e2af",
  green: "#a6e3a1",
  teal: "#94e2d5",
  sky: "#89dceb",
  sapphire: "#74c7ec",
  blue: "#89b4fa",
  lavender: "#b4befe",
  text: "#cdd6f4",
  subtext1: "#bac2de",
  subtext0: "#a6adc8",
  overlay2: "#9399b2",
  overlay1: "#7f849c",
  overlay0: "#6c7086",
  surface2: "#585b70",
  surface1: "#45475a",
  surface0: "#313244",
  base: "#1e1e2e",
  mantle: "#181825",
  crust: "#11111b",
};

const latte: Catppuccin = {
  rosewater: "#dc8a78",
  flamingo: "#dd7878",
  pink: "#ea76cb",
  mauve: "#8839ef",
  red: "#d20f39",
  maroon: "#e64553",
  peach: "#fe640b",
  yellow: "#df8e1d",
  green: "#40a02b",
  teal: "#179299",
  sky: "#04a5e5",
  sapphire: "#209fb5",
  blue: "#1e66f5",
  lavender: "#7287fd",
  text: "#4c4f69",
  subtext1: "#5c5f77",
  subtext0: "#6c6f85",
  overlay2: "#7c7f93",
  overlay1: "#8c8fa1",
  overlay0: "#9ca0b0",
  surface2: "#acb0be",
  surface1: "#bcc0cc",
  surface0: "#ccd0da",
  base: "#eff1f5",
  mantle: "#e6e9ef",
  crust: "#dce0e8",
};

function catppuccin(c: Catppuccin, dark: boolean): ThemeTokens {
  return {
    dark,
    chrome: {
      bg: c.base,
      sidebar: c.mantle,
      hover: c.surface0,
      selected: c.surface1,
      fg: c.text,
      muted: c.subtext0,
      border: c.crust,
      accent: c.mauve,
      accentFg: c.base,
      danger: c.red,
    },
    editor: {
      bg: c.base,
      fg: c.text,
      gutterBg: c.base,
      gutterFg: c.surface1,
      gutterFgActive: c.lavender,
      cursor: c.rosewater,
      selection: c.surface1,
      activeLine: c.mantle,
      match: c.surface2,
      frontmatter: c.overlay1,
    },
    syntax: {
      heading1: c.red,
      heading2: c.peach,
      heading3: c.yellow,
      heading4: c.green,
      heading5: c.sapphire,
      heading6: c.lavender,
      emphasis: c.maroon,
      strong: c.red,
      link: c.lavender,
      url: c.rosewater,
      code: c.green,
      quote: c.subtext0,
      list: c.teal,
      rule: c.overlay0,
      meta: c.overlay2,
    },
    preview: {
      bg: c.base,
      fg: c.text,
      heading: c.mauve,
      link: c.blue,
      codeBg: c.mantle,
      codeFg: c.green,
      quoteBorder: c.surface2,
      quoteFg: c.subtext0,
      tableBorder: c.surface1,
      tableHeaderBg: c.surface0,
      rule: c.overlay0,
    },
    code: {
      bg: c.mantle,
      fg: c.text,
      comment: c.overlay2,
      keyword: c.mauve,
      string: c.green,
      number: c.peach,
      function: c.blue,
      variable: c.text,
      type: c.yellow,
      constant: c.peach,
      operator: c.sky,
      punctuation: c.overlay2,
      tag: c.blue,
      attribute: c.yellow,
    },
    mermaid: {
      background: c.base,
      primaryColor: c.surface0,
      primaryTextColor: c.text,
      primaryBorderColor: c.mauve,
      secondaryColor: c.mantle,
      tertiaryColor: c.crust,
      lineColor: c.overlay1,
      textColor: c.text,
      noteBkgColor: c.surface1,
      noteTextColor: c.text,
    },
    chips: {
      bg: c.surface0,
      fg: c.subtext1,
      awaitingYou: c.yellow,
      inProgress: c.blue,
      blocked: c.red,
      done: c.green,
      priority1: c.red,
      priority2: c.peach,
      priority3: c.overlay1,
      agent: c.mauve,
      project: c.teal,
    },
  };
}

export interface Theme {
  id: ThemeId;
  label: string;
  tokens: ThemeTokens;
}

/** Every built-in theme, the default (Tokyo Night Moon) first. */
export const THEMES: Theme[] = [
  { id: "tokyo-night-moon", label: "Tokyo Night Moon", tokens: tokyonight(tokyoMoon, true) },
  { id: "tokyo-night-storm", label: "Tokyo Night Storm", tokens: tokyonight(tokyoStorm, true) },
  { id: "tokyo-night-night", label: "Tokyo Night Night", tokens: tokyonight(tokyoNight, true) },
  { id: "tokyo-night-day", label: "Tokyo Night Day", tokens: tokyonight(tokyoDay, false) },
  { id: "catppuccin-mocha", label: "Catppuccin Mocha", tokens: catppuccin(mocha, true) },
  { id: "catppuccin-latte", label: "Catppuccin Latte", tokens: catppuccin(latte, false) },
];

export function theme(id: ThemeId): Theme {
  return THEMES.find((t) => t.id === id) ?? THEMES[0];
}

function kebab(name: string): string {
  return name.replace(/[A-Z0-9]/g, (c) => `-${c.toLowerCase()}`);
}

/**
 * The tokens as CSS custom properties: `--<group>-<token>`, e.g.
 * `--chrome-bg`, `--syntax-heading-1`, `--mermaid-primary-color`.
 */
export function cssVariables(tokens: ThemeTokens): Record<string, string> {
  const vars: Record<string, string> = {};
  for (const [group, values] of Object.entries(tokens)) {
    if (typeof values !== "object") continue;
    for (const [key, value] of Object.entries(values as Record<string, string>)) {
      vars[`--${group}-${kebab(key)}`] = value;
    }
  }
  return vars;
}

/** Sets the theme's CSS variables and colour scheme on `root`. */
export function applyTheme(root: HTMLElement, id: ThemeId): void {
  const { tokens } = theme(id);
  for (const [name, value] of Object.entries(cssVariables(tokens))) {
    root.style.setProperty(name, value);
  }
  root.style.colorScheme = tokens.dark ? "dark" : "light";
  root.dataset.theme = id;
}

/** A CSS font-family list for `font`, falling back to the system monospace. */
export function fontStack(font: string): string {
  return font === "ui-monospace" ? "ui-monospace, Menlo, monospace" : `"${font}", ui-monospace, Menlo, monospace`;
}

/** Sets the editor and chrome font on `root`. */
export function applyFont(root: HTMLElement, font: string, size: number): void {
  root.style.setProperty("--font-mono", fontStack(font));
  root.style.setProperty("--font-size", `${size}px`);
}
