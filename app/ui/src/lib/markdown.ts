// Markdown to HTML for the preview (markdown-it, CommonMark + GFM tables
// and strikethrough). Every block carries `data-line`, its 1-based line in
// the Page, for scroll sync. Task lines become checkboxes carrying their
// line; Mermaid and other fenced code are marked for the diagram renderer
// and the highlighter (see Preview.svelte), which run after. `[[wiki
// links]]` become links carrying the Page they name (`data-page`), marked
// missing when the Space has no such Page. `<!-- claude: … -->` agent
// instructions are left out.
import MarkdownIt from "markdown-it";
import { attributesIn, chip, chipHtml, titleOf } from "./chips";
import { isLocalImage } from "./images";
import { wikiPath } from "./links";

/** A line the core reads as a task (cards.rs `Task::parse`). */
const TASK_LINE = /^[ \t]*[*+-] \[( |x|X)\](?: |$)/;
const BOX = /^\[[ xX]\] ?/;

const md = new MarkdownIt({ html: false, linkify: true });
// Bare `slate://` links are links too: up to whitespace or a bracket,
// without trailing punctuation.
md.linkify.add("slate:", {
  validate: (text: string, pos: number) => {
    const link = /^\/\/[a-z0-9][a-z0-9-]*\/[^\s<>()[\]"'`]+/.exec(text.slice(pos))?.[0] ?? "";
    return link.replace(/[.,;:!?]+$/, "").length;
  },
});
type Token = ReturnType<typeof md.parse>[number];
type TokenClass = new (type: string, tag: string, nesting: -1 | 0 | 1) => Token;
const escape = md.utils.escapeHtml;

/** The task lines of the Page being rendered (set per render). */
let sourceLines: string[] = [];

md.core.ruler.push("slate_tasks", (state) => {
  const tokens = state.tokens;
  for (let i = 0; i < tokens.length; i++) {
    const item = tokens[i];
    if (item.type !== "list_item_open" || !item.map) continue;
    const line = item.map[0];
    const match = TASK_LINE.exec(sourceLines[line] ?? "");
    const inline = tokens[i + 2];
    if (!match || tokens[i + 1]?.type !== "paragraph_open" || inline?.type !== "inline") continue;
    const first = inline.children?.[0];
    if (!first || first.type !== "text" || !BOX.test(first.content)) continue;
    first.content = first.content.replace(BOX, "");
    inline.content = inline.content.replace(BOX, "");
    const box = new state.Token("task_box", "input", 0);
    box.meta = { line: line + 1, checked: match[1] !== " ", label: titleOf(inline.content) };
    inline.children = [box, ...inline.children!.flatMap((t) => withChips(t, state.Token))];
    item.attrJoin("class", "task");
  }
});

/** A text token split so its Card attributes become chip tokens. */
function withChips(text: Token, Tok: TokenClass): Token[] {
  if (text.type !== "text") return [text];
  const out: Token[] = [];
  let at = 0;
  const piece = (content: string) => {
    if (!content) return;
    const t = new Tok("text", "", 0);
    t.content = content;
    out.push(t);
  };
  for (const a of attributesIn(text.content)) {
    if (!chip(a.key, a.value)) continue;
    piece(text.content.slice(at, a.from));
    const c = new Tok("chip", "span", 0);
    c.meta = { key: a.key, value: a.value };
    out.push(c);
    at = a.to;
  }
  if (at === 0) return [text];
  piece(text.content.slice(at));
  return out;
}

md.core.ruler.push("slate_lines", (state) => {
  for (const token of state.tokens) {
    if (token.map && token.nesting === 1) token.attrSet("data-line", String(token.map[0] + 1));
  }
});

md.inline.ruler.before("link", "wiki_link", (state, silent) => {
  const { src, pos } = state;
  if (src.charCodeAt(pos) !== 0x5b || src.charCodeAt(pos + 1) !== 0x5b) return false;
  const end = src.indexOf("]]", pos + 2);
  if (end < 0) return false;
  const inner = src.slice(pos + 2, end);
  const path = /[[\]\n]/.test(inner) ? null : wikiPath(inner);
  if (!path) return false;
  if (!silent) {
    const token = state.push("wiki_link", "a", 0);
    const [target, label] = inner.split("|");
    token.meta = { path, text: (label ?? target).trim() };
  }
  state.pos = end + 2;
  return true;
});

// `<!-- claude: … -->` comments are instructions for an agent (see "Agent
// instructions in templates" in the format doc): the preview leaves them
// out, a whole block of them or one inside a paragraph. In code they stay.
const CLAUDE_COMMENT = /^<!--\s*claude:[\s\S]*?-->/;

md.block.ruler.before(
  "blockquote",
  "claude_comment",
  (state, startLine, endLine, silent) => {
    if (state.sCount[startLine] - state.blkIndent >= 4) return false;
    const text = (line: number) => state.src.slice(state.bMarks[line] + state.tShift[line], state.eMarks[line]);
    if (!/^<!--\s*claude:/.test(text(startLine))) return false;
    let line = startLine;
    let close = text(line).indexOf("-->");
    while (close < 0) {
      line++;
      if (line >= endLine) return false;
      close = text(line).indexOf("-->");
    }
    // Text after it on its last line makes it part of a paragraph (the inline rule).
    if (text(line).slice(close + 3).trim()) return false;
    if (!silent) state.line = line + 1;
    return true;
  },
  { alt: ["paragraph", "reference", "blockquote", "list"] },
);

md.inline.ruler.before("autolink", "claude_comment", (state, silent) => {
  if (state.src.charCodeAt(state.pos) !== 0x3c) return false;
  const match = CLAUDE_COMMENT.exec(state.src.slice(state.pos));
  if (!match) return false;
  if (!silent) state.push("claude_comment", "", 0);
  state.pos += match[0].length;
  return true;
});

md.renderer.rules.claude_comment = () => "";

// Local images (a path relative to the Page) carry their link in
// `data-image` and no `src`: the preview fills it with a `data:` URL read
// through the core. Others keep their `src` (the CSP decides).
const defaultImage = md.renderer.rules.image!;
md.renderer.rules.image = (tokens, idx, options, env, self) => {
  const token = tokens[idx];
  const src = String(token.attrGet("src") ?? "");
  if (isLocalImage(src)) {
    token.attrSet("data-image", src);
    token.attrs = (token.attrs ?? []).filter(([name]) => name !== "src");
  }
  return defaultImage(tokens, idx, options, env, self);
};

md.renderer.rules.wiki_link = (tokens, idx, _options, env) => {
  const { path, text } = tokens[idx].meta as { path: string; text: string };
  const pages = (env as { pages?: Set<string> } | undefined)?.pages;
  const missing = pages && !pages.has(path);
  return `<a href="#" class="wiki-link${missing ? " missing" : ""}" data-page="${escape(path)}"${missing ? ' title="No such Page yet"' : ""}>${escape(text)}</a>`;
};

md.renderer.rules.task_box = (tokens, idx) => {
  const { line, checked, label } = tokens[idx].meta as { line: number; checked: boolean; label: string };
  return `<input type="checkbox" class="task-box" data-line="${line}"${checked ? " checked" : ""} aria-label="${escape(label)}"> `;
};

md.renderer.rules.chip = (tokens, idx) => {
  const { key, value } = tokens[idx].meta as { key: string; value: string };
  return chipHtml(key, value) ?? "";
};

md.renderer.rules.fence = (tokens, idx) => {
  const token = tokens[idx];
  const lang = token.info.trim().split(/\s+/)[0] ?? "";
  const line = token.map ? token.map[0] + 1 : 0;
  const code = escape(token.content);
  if (lang.toLowerCase() === "mermaid") {
    return `<div class="mermaid-block" data-line="${line}" data-source="${code}"><pre><code>${code}</code></pre></div>\n`;
  }
  return `<pre class="code-block" data-line="${line}" data-lang="${escape(lang)}"><code>${code}</code></pre>\n`;
};

/** The Page's lines with the frontmatter blanked, so line numbers still match. */
function withoutFrontmatter(lines: string[]): string[] {
  if (lines[0]?.trimEnd() !== "---") return lines;
  const close = lines.findIndex((l, i) => i > 0 && l.trimEnd() === "---");
  if (close < 0) return lines;
  return lines.map((l, i) => (i <= close ? "" : l));
}

/** The Page `text` as preview HTML; with the Space's `pages`, wiki links to other names are marked missing. */
export function renderMarkdown(text: string, pages?: readonly string[]): string {
  const lines = withoutFrontmatter(text.split(/\r?\n/));
  sourceLines = lines;
  try {
    return md.render(lines.join("\n"), pages ? { pages: new Set(pages) } : {});
  } finally {
    sourceLines = [];
  }
}

/** Line `line` (1-based) of `text`, without its line ending. */
export function lineOf(text: string, line: number): string {
  return text.split(/\r?\n/)[line - 1] ?? "";
}
