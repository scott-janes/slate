// Builds slate's website into target/site: the pages in `site/`, the in-app
// Help (`docs/help/*.md`) as web pages, the README's screenshots and a
// sitemap. Fails on a link to a page or heading that isn't there. Run by
// `make site` (and `make check`); .github/workflows/pages.yml publishes it.
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const MarkdownIt = createRequire(join(root, "app/package.json"))("markdown-it");
const URL_BASE = "https://scott-janes.github.io/slate/";
const REPO = "https://github.com/scott-janes/slate";
const out = join(root, "target/site");

const escape = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
/** A heading's anchor, as the in-app Help makes it (lib/help/topics.ts). */
const headingId = (text) => text.toLowerCase().replace(/[`*_]/g, "").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
/** `02-your-first-plan.md` → `your-first-plan.html` */
const helpPage = (file) => file.replace(/^\d+-/, "").replace(/\.md$/, ".html");

const md = new MarkdownIt({ html: false });
const inlineText = (token) => token.children.filter((t) => t.type === "text" || t.type === "code_inline" || t.type === "softbreak").map((t) => t.content || " ").join("");
md.core.ruler.push("site", (state) => {
  state.tokens.forEach((token, i) => {
    if (token.type === "heading_open") token.attrSet("id", headingId(inlineText(state.tokens[i + 1])));
    for (const child of token.children ?? []) {
      const href = child.type === "link_open" && child.attrGet("href");
      const help = href && /^(\d+-[\w-]+\.md)(#.*)?$/.exec(href);
      if (help) child.attrSet("href", helpPage(help[1]) + (help[2] ?? ""));
    }
  });
});
md.renderer.rules.table_open = () => '<div class="table"><table>\n';
md.renderer.rules.table_close = () => "</table></div>\n";

/** What every page shares. `up` is the way back to the site's root. */
const nav = (up) => `<nav class="in" aria-label="Main">
    <a class="home" href="${up || "./"}"><img src="${up}images/icon.png" width="32" height="32" alt="">slate</a>
    <a href="${up}install.html">Set up</a>
    <a href="${up}help/index.html">Help</a>
    <a href="${up}spec-driven-development.html">Guide</a>
    <a href="${REPO}">GitHub</a>
  </nav>`;
const footer = `<footer><div class="in">slate is made by <a href="https://github.com/scott-janes">Scott Janes</a> and <a href="${REPO}">open source on GitHub</a>.</div></footer>`;

/** A markdown page: its `# Title`, the first paragraph as its description, and `aside` beside it. */
function page(source, path, suffix, aside = "") {
  const up = "../".repeat(path.split("/").length - 1);
  const tokens = md.parse(source, {});
  const title = inlineText(tokens[tokens.findIndex((t) => t.type === "heading_open") + 1]);
  const first = inlineText(tokens[tokens.findIndex((t) => t.type === "paragraph_open") + 1]).replace(/\s+/g, " ");
  const description = first.length > 155 ? `${first.slice(0, 155).replace(/\s+\S*$/, "")}…` : first;
  const name = escape(`${title}${suffix}`);
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${name}</title>
<meta name="description" content="${escape(description)}">
<link rel="canonical" href="${URL_BASE}${path}">
<link rel="icon" type="image/png" href="${up}images/icon.png">
<link rel="stylesheet" href="${up}style.css">
<meta property="og:type" content="article">
<meta property="og:site_name" content="slate">
<meta property="og:url" content="${URL_BASE}${path}">
<meta property="og:title" content="${name}">
<meta property="og:description" content="${escape(description)}">
<meta property="og:image" content="${URL_BASE}images/board-dark.png">
</head>
<body>
<header>${nav(up)}</header>
<div class="${aside ? "in docs" : ""}">
${aside}<main><article><div class="in">
${md.renderer.render(tokens, md.options, {})}</div></article></main>
</div>
${footer}
</body>
</html>
`;
}

rmSync(out, { recursive: true, force: true });
mkdirSync(join(out, "help"), { recursive: true });
cpSync(join(root, "docs/images"), join(out, "images"), { recursive: true });
const written = new Map();
const put = (path, html) => {
  written.set(path, html);
  writeFileSync(join(out, path), html);
};

for (const file of readdirSync(join(root, "site"))) {
  const text = readFileSync(join(root, "site", file), "utf8");
  if (file.endsWith(".html")) put(file, text.replace("{{nav}}", nav("")).replace("{{footer}}", footer));
  else if (file.endsWith(".md")) put(file.replace(/\.md$/, ".html"), page(text, file.replace(/\.md$/, ".html"), ": install and connect your agent"));
  else writeFileSync(join(out, file), text);
}

const help = readdirSync(join(root, "docs/help")).filter((f) => f.endsWith(".md")).sort().map((file) => {
  const text = readFileSync(join(root, "docs/help", file), "utf8");
  return { path: helpPage(file), text, title: /^# (.+)$/m.exec(text)[1] };
});
const aside = (current) => `<aside><details open><summary>Help pages</summary><ul>
${help.map((h) => `<li><a href="${h.path}"${h.path === current ? ' aria-current="page"' : ""}>${escape(h.title)}</a></li>`).join("\n")}
</ul></details></aside>
`;
for (const h of help) put(`help/${h.path}`, page(h.text, `help/${h.path}`, " - slate help", aside(h.path)));
const index = `# slate help

How to use slate: your first plan, the Board, grill rounds, running agents, review and every key. The same pages are in the app.

New here? [Set up slate](../install.html) first.

${help.map((h) => `- [${h.title}](${h.path})`).join("\n")}
`;
put("help/index.html", page(index, "help/index.html", ""));

const urls = [...written.keys()].map((p) => `  <url><loc>${URL_BASE}${p === "index.html" ? "" : p}</loc></url>`);
writeFileSync(join(out, "sitemap.xml"), `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls.join("\n")}\n</urlset>\n`);

// Every link of ours lands: the file is there, and the heading in it.
const broken = [];
for (const [path, html] of written) {
  for (const [, ref] of html.matchAll(/(?:href|src|srcset)="([^"]+)"/g)) {
    if (/^[a-z]+:/.test(ref)) continue;
    const [file, hash] = ref.split("#");
    let target = file ? join(dirname(path), file) : path;
    if (target === "." || target.endsWith("/")) target = join(target, "index.html");
    if (!existsSync(join(out, target))) broken.push(`${path}: ${ref}`);
    else if (hash && !written.get(target)?.includes(`id="${hash}"`)) broken.push(`${path}: ${ref} (no such heading)`);
  }
}
if (broken.length) {
  console.error(`site: broken links:\n${broken.join("\n")}`);
  process.exit(1);
}
console.log(`site: ${written.size} pages in target/site`);
