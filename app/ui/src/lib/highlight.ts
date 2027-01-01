// Code highlighting with Shiki, for the preview and code reviews
// (`review/code/highlight.svelte.ts`), loaded on first use: the core, the
// JavaScript regex engine (no wasm) and each language only when there is
// code in it to show. Colours are the theme's `--code-*` variables
// (themes.ts), so switching theme needs no re-highlighting.
import type { HighlighterCore, LanguageRegistration, ThemeRegistrationRaw } from "shiki/core";

type Grammar = () => Promise<{ default: LanguageRegistration[] }>;

/** The languages offered, by Shiki id. Each loads on first use. */
const GRAMMARS: Record<string, Grammar> = {
  typescript: () => import("shiki/langs/typescript.mjs"),
  tsx: () => import("shiki/langs/tsx.mjs"),
  javascript: () => import("shiki/langs/javascript.mjs"),
  jsx: () => import("shiki/langs/jsx.mjs"),
  json: () => import("shiki/langs/json.mjs"),
  shellscript: () => import("shiki/langs/shellscript.mjs"),
  rust: () => import("shiki/langs/rust.mjs"),
  python: () => import("shiki/langs/python.mjs"),
  go: () => import("shiki/langs/go.mjs"),
  swift: () => import("shiki/langs/swift.mjs"),
  toml: () => import("shiki/langs/toml.mjs"),
  yaml: () => import("shiki/langs/yaml.mjs"),
  html: () => import("shiki/langs/html.mjs"),
  css: () => import("shiki/langs/css.mjs"),
  svelte: () => import("shiki/langs/svelte.mjs"),
  markdown: () => import("shiki/langs/markdown.mjs"),
  sql: () => import("shiki/langs/sql.mjs"),
  diff: () => import("shiki/langs/diff.mjs"),
};

const ALIASES: Record<string, string> = {
  ts: "typescript",
  mts: "typescript",
  cts: "typescript",
  js: "javascript",
  mjs: "javascript",
  cjs: "javascript",
  jsonc: "json",
  sh: "shellscript",
  bash: "shellscript",
  zsh: "shellscript",
  shell: "shellscript",
  console: "shellscript",
  rs: "rust",
  py: "python",
  golang: "go",
  yml: "yaml",
  htm: "html",
  md: "markdown",
  patch: "diff",
};

/** The Shiki id for a fence's language or a file's extension, or null if it isn't offered. */
export function languageOf(lang: string): string | null {
  const name = lang.trim().toLowerCase();
  const id = ALIASES[name] ?? name;
  return Object.hasOwn(GRAMMARS, id) ? id : null;
}

const v = (token: string) => `var(--code-${token})`;

/** A Shiki theme whose colours are the `--code-*` theme variables. */
const THEME: ThemeRegistrationRaw = {
  name: "slate",
  type: "dark",
  settings: [
    { settings: { foreground: v("fg"), background: v("bg") } },
    { scope: ["comment", "punctuation.definition.comment"], settings: { foreground: v("comment"), fontStyle: "italic" } },
    { scope: ["string", "string.quoted", "string.template", "markup.inline.raw"], settings: { foreground: v("string") } },
    { scope: ["constant.numeric"], settings: { foreground: v("number") } },
    { scope: ["constant", "constant.language", "support.constant", "variable.other.constant"], settings: { foreground: v("constant") } },
    { scope: ["keyword", "storage", "storage.type", "storage.modifier", "keyword.control"], settings: { foreground: v("keyword") } },
    { scope: ["keyword.operator", "keyword.operator.assignment"], settings: { foreground: v("operator") } },
    { scope: ["entity.name.function", "support.function", "meta.function-call"], settings: { foreground: v("function") } },
    { scope: ["variable", "variable.parameter", "meta.definition.variable"], settings: { foreground: v("variable") } },
    { scope: ["entity.name.type", "entity.name.class", "support.type", "support.class", "entity.other.inherited-class"], settings: { foreground: v("type") } },
    { scope: ["punctuation", "meta.brace", "punctuation.separator", "punctuation.terminator"], settings: { foreground: v("punctuation") } },
    { scope: ["entity.name.tag"], settings: { foreground: v("tag") } },
    { scope: ["entity.other.attribute-name"], settings: { foreground: v("attribute") } },
  ],
};

/** How long Shiki may take over a line (ms): its own half second leaves code uncoloured on a busy machine. */
const TIME_LIMIT = 5_000;

/** What highlighting goes by, whatever the language. */
export const OPTIONS = { theme: THEME.name!, tokenizeTimeLimit: TIME_LIMIT };

/** The colour of text that is nothing in particular. */
export const PLAIN = v("fg");

let highlighter: Promise<HighlighterCore> | undefined;
const loading = new Map<string, Promise<void>>();

function load(): Promise<HighlighterCore> {
  highlighter ??= (async () => {
    const [{ createHighlighterCore }, { createJavaScriptRegexEngine }] = await Promise.all([
      import("shiki/core"),
      import("shiki/engine/javascript"),
    ]);
    return createHighlighterCore({ themes: [THEME], langs: [], engine: createJavaScriptRegexEngine() });
  })();
  return highlighter;
}

/** Shiki, with the language `id` (from `languageOf`) loaded. */
export async function shikiWith(id: string): Promise<HighlighterCore> {
  const shiki = await load();
  if (!loading.has(id)) loading.set(id, GRAMMARS[id]().then((m) => shiki.loadLanguage(m.default)));
  await loading.get(id);
  return shiki;
}

/**
 * `code` highlighted as fence language `lang`: the inner HTML of a `<code>`
 * (one `<span class="line">` per line). Null when the language isn't offered.
 */
export async function highlight(code: string, lang: string): Promise<string | null> {
  const id = languageOf(lang);
  if (!id) return null;
  const shiki = await shikiWith(id);
  const html = shiki.codeToHtml(code.replace(/\n$/, ""), { lang: id, ...OPTIONS });
  const pre = document.createElement("template");
  pre.innerHTML = html;
  return pre.content.querySelector("code")?.innerHTML ?? null;
}
