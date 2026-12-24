// Markdown to HTML for the preview (markdown-it, CommonMark + GFM tables
// and strikethrough). Every block carries `data-line`, its 1-based line in
// the Page, for scroll sync. Task lines become checkboxes carrying their
// line; Mermaid and other fenced code are marked for the diagram renderer
// and the highlighter (see Preview.svelte), which run after.
import MarkdownIt from "markdown-it";

/** A line the core reads as a task (cards.rs `Task::parse`). */
const TASK_LINE = /^[ \t]*[*+-] \[( |x|X)\](?: |$)/;
const BOX = /^\[[ xX]\] ?/;

const md = new MarkdownIt({ html: false, linkify: true });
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
    box.meta = { line: line + 1, checked: match[1] !== " ", label: inline.content.trim() };
    inline.children!.unshift(box);
    item.attrJoin("class", "task");
  }
});

md.core.ruler.push("slate_lines", (state) => {
  for (const token of state.tokens) {
    if (token.map && token.nesting === 1) token.attrSet("data-line", String(token.map[0] + 1));
  }
});

md.renderer.rules.task_box = (tokens, idx) => {
  const { line, checked, label } = tokens[idx].meta as { line: number; checked: boolean; label: string };
  return `<input type="checkbox" class="task-box" data-line="${line}"${checked ? " checked" : ""} aria-label="${escape(label)}"> `;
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

/** The Page `text` as preview HTML. */
export function renderMarkdown(text: string): string {
  const lines = withoutFrontmatter(text.split(/\r?\n/));
  sourceLines = lines;
  try {
    return md.render(lines.join("\n"));
  } finally {
    sourceLines = [];
  }
}

/** Line `line` (1-based) of `text`, without its line ending. */
export function lineOf(text: string, line: number): string {
  return text.split(/\r?\n/)[line - 1] ?? "";
}
