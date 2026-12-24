// The built-in themes. Each is a full set of colour tokens for every part
// of slate that draws colour: app chrome, the editor (incl. CodeMirror
// syntax), the preview, code highlighting, Mermaid and Card chips.
//
// Palettes are the official ones, copied from:
//   tokyonight.nvim  lua/tokyonight/colors/{moon,storm,night}.lua and
//                    extras/lua/tokyonight_{moon,storm,night,day}.lua
//   catppuccin       github.com/catppuccin/palette palette.json (mocha, latte)
// Slate Dark and Slate Light are slate's own: one stone, wet blue-grey
// roofing slate written on in chalk (dark) and the chalk-dusted board in
// charcoal (light), with mineral accents; every pair is contrast-checked
// (body >= 7:1, muted and accents >= 4.5:1, line numbers ~3:1).
// The token mapping follows how those projects colour the same things in
// Neovim (headings, search, cursor line, line numbers).
import type { ThemeId } from "./api";
import { contrast, readable } from "./contrast";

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
  /**
   * App modes: lualine's first block and the which-key mode keys. `fg` is
   * the text drawn on a mode colour (each >= 4.5:1 against it); a mode
   * colour fills a block, never small text on the editor's background.
   */
  modes: { fg: string; write: string; plan: string; review: string; insights: string; today: string };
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

/** Mode colours from a Tokyo Night palette: blue, magenta, orange, cyan, green on its background. */
const tokyoModes = (c: TokyoNight): ThemeTokens["modes"] => ({
  fg: c.bg,
  write: c.blue,
  plan: c.magenta,
  review: c.orange,
  insights: c.cyan,
  today: c.green,
});

/**
 * Day's own blue, orange and green are too light to carry either text
 * colour, so those are darkened (to >= 4.5:1 with Day's background as text).
 */
const tokyoDayModes: ThemeTokens["modes"] = {
  fg: "#e1e2e7",
  write: "#1f5fbd",
  plan: "#7847bd",
  review: "#985000",
  insights: "#006a83",
  today: "#4f6a33",
};

function tokyonight(c: TokyoNight, dark: boolean, modes = tokyoModes(c)): ThemeTokens {
  return {
    dark,
    modes,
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

/**
 * Mode colours from a catppuccin palette: blue, mauve, peach, sky, green on
 * its base. Latte's own text is under 3:1 on every accent, so Latte passes
 * a darker `fg` (mocha's crust) and its stronger lavender and pink.
 */
const catppuccinModes = (c: Catppuccin): ThemeTokens["modes"] => ({
  fg: c.base,
  write: c.blue,
  plan: c.mauve,
  review: c.peach,
  insights: c.sky,
  today: c.green,
});

function catppuccin(c: Catppuccin, dark: boolean, modes = catppuccinModes(c)): ThemeTokens {
  return {
    dark,
    modes,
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

/** Slate Dark: blue-grey charcoal slate (#22272e) with dusty chalk ink (#e6e3da); accents are chalk-softened mineral tints. */
const slateDark: ThemeTokens = {
  dark: true,
  chrome: {
    bg: "#22272e",
    sidebar: "#1c2026",
    hover: "#2b323a",
    selected: "#34424f",
    fg: "#e6e3da",
    muted: "#9ea7b0",
    border: "#363e47",
    accent: "#7ca9cd",
    accentFg: "#22272e",
    danger: "#e17c83",
  },
  editor: {
    bg: "#22272e",
    fg: "#e6e3da",
    gutterBg: "#22272e",
    gutterFg: "#68727c",
    gutterFgActive: "#d8b877",
    cursor: "#e6e3da",
    selection: "#34424f",
    activeLine: "#1c2026",
    match: "#47432f",
    frontmatter: "#8a949e",
  },
  syntax: {
    heading1: "#7ca9cd",
    heading2: "#d8b877",
    heading3: "#8cba83",
    heading4: "#83bcb2",
    heading5: "#bc9ac3",
    heading6: "#9ea7b0",
    emphasis: "#e6e3da",
    strong: "#e6e3da",
    link: "#83bcb2",
    url: "#9ea7b0",
    code: "#8cba83",
    quote: "#9ea7b0",
    list: "#e39f62",
    rule: "#8a949e",
    meta: "#8a949e",
  },
  preview: {
    bg: "#22272e",
    fg: "#e6e3da",
    heading: "#a9c3d6",
    link: "#7ca9cd",
    codeBg: "#1c2026",
    codeFg: "#c9cbc8",
    quoteBorder: "#5d6872",
    quoteFg: "#9ea7b0",
    tableBorder: "#363e47",
    tableHeaderBg: "#2b323a",
    rule: "#5d6872",
  },
  code: {
    bg: "#1c2026",
    fg: "#e6e3da",
    comment: "#8a949e",
    keyword: "#bc9ac3",
    string: "#8cba83",
    number: "#e39f62",
    function: "#7ca9cd",
    variable: "#e6e3da",
    type: "#83bcb2",
    constant: "#e39f62",
    operator: "#9ea7b0",
    punctuation: "#9ea7b0",
    tag: "#e17c83",
    attribute: "#d8b877",
  },
  mermaid: {
    background: "#22272e",
    primaryColor: "#2b323a",
    primaryTextColor: "#e6e3da",
    primaryBorderColor: "#7ca9cd",
    secondaryColor: "#1c2026",
    tertiaryColor: "#171a1f",
    lineColor: "#9ea7b0",
    textColor: "#e6e3da",
    noteBkgColor: "#34424f",
    noteTextColor: "#e6e3da",
  },
  chips: {
    bg: "#2b323a",
    fg: "#c9cbc8",
    awaitingYou: "#d8b877",
    inProgress: "#7ca9cd",
    blocked: "#e17c83",
    done: "#8cba83",
    priority1: "#e17c83",
    priority2: "#e39f62",
    priority3: "#9ea7b0",
    agent: "#bc9ac3",
    project: "#83bcb2",
  },
  modes: {
    fg: "#22272e",
    write: "#7ca9cd",
    plan: "#bc9ac3",
    review: "#e39f62",
    insights: "#83bcb2",
    today: "#8cba83",
  },
};

/** Slate Light: chalk-paper ground (#eeede8) with pale slate sidebar and charcoal ink (#262b31); the same mineral accents, deepened for paper. */
const slateLight: ThemeTokens = {
  dark: false,
  chrome: {
    bg: "#eeede8",
    sidebar: "#dfe3e5",
    hover: "#d6dcdf",
    selected: "#c3d1db",
    fg: "#262b31",
    muted: "#545f69",
    border: "#c3c9ce",
    accent: "#285276",
    accentFg: "#eeede8",
    danger: "#9a2a24",
  },
  editor: {
    bg: "#eeede8",
    fg: "#262b31",
    gutterBg: "#eeede8",
    gutterFg: "#7f8993",
    gutterFgActive: "#6a510f",
    cursor: "#262b31",
    selection: "#c3d1db",
    activeLine: "#e6e6e1",
    match: "#e6d7a8",
    frontmatter: "#57626c",
  },
  syntax: {
    heading1: "#285276",
    heading2: "#6a510f",
    heading3: "#385c31",
    heading4: "#2f5c55",
    heading5: "#643d6c",
    heading6: "#545f69",
    emphasis: "#262b31",
    strong: "#262b31",
    link: "#2f5c55",
    url: "#545f69",
    code: "#385c31",
    quote: "#545f69",
    list: "#9b450d",
    rule: "#57626c",
    meta: "#57626c",
  },
  preview: {
    bg: "#eeede8",
    fg: "#262b31",
    heading: "#262b31",
    link: "#285276",
    codeBg: "#dfe3e5",
    codeFg: "#3d444c",
    quoteBorder: "#9aa3ab",
    quoteFg: "#545f69",
    tableBorder: "#c3c9ce",
    tableHeaderBg: "#d6dcdf",
    rule: "#9aa3ab",
  },
  code: {
    bg: "#dfe3e5",
    fg: "#262b31",
    comment: "#57626c",
    keyword: "#643d6c",
    string: "#385c31",
    number: "#9b450d",
    function: "#285276",
    variable: "#262b31",
    type: "#2f5c55",
    constant: "#9b450d",
    operator: "#545f69",
    punctuation: "#545f69",
    tag: "#9a2a24",
    attribute: "#6a510f",
  },
  mermaid: {
    background: "#eeede8",
    primaryColor: "#d6dcdf",
    primaryTextColor: "#262b31",
    primaryBorderColor: "#285276",
    secondaryColor: "#dfe3e5",
    tertiaryColor: "#d0d6da",
    lineColor: "#545f69",
    textColor: "#262b31",
    noteBkgColor: "#c3d1db",
    noteTextColor: "#262b31",
  },
  chips: {
    bg: "#d6dcdf",
    fg: "#3d444c",
    awaitingYou: "#6a510f",
    inProgress: "#285276",
    blocked: "#9a2a24",
    done: "#385c31",
    priority1: "#9a2a24",
    priority2: "#9b450d",
    priority3: "#545f69",
    agent: "#643d6c",
    project: "#2f5c55",
  },
  modes: {
    fg: "#eeede8",
    write: "#285276",
    plan: "#643d6c",
    review: "#9b450d",
    insights: "#2f5c55",
    today: "#385c31",
  },
};

/**
 * The theme with every text token reaching 4.5:1 on what slate draws it on
 * (the contrast test's pairs): a text colour that falls short moves toward
 * white (dark themes) or black (light ones) just far enough; a fill that
 * text sits on (selection, table header) moves the other way. Official
 * palettes keep their colours wherever they pass already. Line numbers
 * are left at the palette's quieter ~3:1.
 */
function legible(t: ThemeTokens): ThemeTokens {
  const ink = t.dark ? "#ffffff" : "#000000";
  const paper = t.dark ? "#000000" : "#ffffff";
  const c = { ...t.chrome };
  c.fg = readable(c.fg, [c.bg, c.sidebar, c.selected, c.hover], ink);
  c.muted = readable(c.muted, [c.bg, c.sidebar, c.hover], ink);
  c.accent = readable(c.accent, [c.bg, c.sidebar], ink);
  if (contrast(c.accentFg, c.accent) < 4.5) c.accentFg = readable(c.accentFg, [c.accent], paper);
  c.danger = readable(c.danger, [c.bg, c.sidebar], ink);
  const e = { ...t.editor };
  e.fg = readable(e.fg, [e.bg], ink);
  e.selection = readable(e.selection, [e.fg], paper);
  const p = { ...t.preview };
  p.fg = readable(p.fg, [p.bg], ink);
  p.tableHeaderBg = readable(p.tableHeaderBg, [p.fg], paper);
  for (const k of ["heading", "link", "quoteFg"] as const) p[k] = readable(p[k], [p.bg], ink);
  p.codeFg = readable(p.codeFg, [p.codeBg], ink);
  const code = { ...t.code, fg: readable(t.code.fg, [t.code.bg], ink) };
  const chips = { ...t.chips };
  for (const k of ["fg", "awaitingYou", "inProgress", "blocked", "done", "priority1", "priority2", "priority3", "agent", "project"] as const)
    chips[k] = readable(chips[k], [chips.bg, e.bg], ink);
  return { ...t, chrome: c, editor: e, preview: p, code, chips };
}

export interface Theme {
  id: ThemeId;
  label: string;
  tokens: ThemeTokens;
}

/** Every built-in theme, the default (Tokyo Night Moon) first. */
export const THEMES: Theme[] = [
  { id: "tokyo-night-moon", label: "Tokyo Night Moon", tokens: legible(tokyonight(tokyoMoon, true)) },
  { id: "tokyo-night-storm", label: "Tokyo Night Storm", tokens: legible(tokyonight(tokyoStorm, true)) },
  { id: "tokyo-night-night", label: "Tokyo Night Night", tokens: legible(tokyonight(tokyoNight, true)) },
  { id: "tokyo-night-day", label: "Tokyo Night Day", tokens: legible(tokyonight(tokyoDay, false, tokyoDayModes)) },
  { id: "catppuccin-mocha", label: "Catppuccin Mocha", tokens: legible(catppuccin(mocha, true)) },
  {
    id: "catppuccin-latte",
    label: "Catppuccin Latte",
    tokens: legible(catppuccin(latte, false, {
      fg: mocha.crust,
      write: latte.lavender,
      plan: latte.pink,
      review: latte.peach,
      insights: latte.sky,
      today: latte.green,
    })),
  },
  { id: "slate-dark", label: "Slate Dark", tokens: legible(slateDark) },
  { id: "slate-light", label: "Slate Light", tokens: legible(slateLight) },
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
  root.dataset.scheme = tokens.dark ? "dark" : "light";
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
