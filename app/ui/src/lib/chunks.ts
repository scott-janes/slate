// The build's start-up vendor chunks (`vite.config.ts`). Everything a
// window loads at start-up was one 1.4 MB chunk, past Vite's 500 kB
// warning. The editor (CodeMirror and its Vim mode), Svelte and markdown-it
// are needed at start-up, so they can't be lazy: they get chunks of their
// own beside the app's. Mermaid and Shiki stay dynamic imports, loaded the
// first time a diagram or code block shows; Settings, Help, REVIEW and
// INSIGHTS load the first time they open (`views.ts`).

/** A test for files of these `node_modules` packages (regex alternatives). */
const packages = (...names: string[]) => new RegExp(`[\\\\/]node_modules[\\\\/](${names.join("|")})[\\\\/]`);

/**
 * Only packages every window loads at start-up: a lazy-only package listed
 * here would be pulled into start-up.
 */
export const STARTUP_GROUPS = [
  { name: "svelte", test: packages("svelte", "@lucide/svelte", "@tauri-apps/api") },
  {
    name: "codemirror",
    test: packages("@codemirror/(view|state|commands|language|autocomplete|search)", "@lezer/(common|lr|highlight)", "style-mod", "w3c-keyname", "crelt"),
  },
  {
    name: "codemirror-markdown",
    test: packages("@codemirror/(lang-markdown|lang-html|lang-javascript|lang-css|language-data)", "@lezer/(markdown|html|javascript|css)"),
  },
  { name: "vim", test: packages("@replit/codemirror-vim") },
  { name: "markdown-it", test: packages("markdown-it", "entities", "linkify-it", "mdurl", "uc\\.micro", "punycode\\.js") },
];

/** The start-up chunk the module at `id` goes in, or null (the bundler's choice). */
export function startupGroup(id: string): string | null {
  return STARTUP_GROUPS.find((g) => g.test.test(id))?.name ?? null;
}
