// What a step of the Tour says, in parts to show as text. An agent wrote it,
// and a synced Page can hold anything, so it is never made into HTML: only
// paragraphs, lists, `code` and fenced code are told apart, and all else, a
// link or an image too, shows as it was typed.

export interface Part {
  kind: "text" | "item" | "heading" | "code";
  text: string;
}

const FENCE = /^\s*(`{3,}|~{3,})/;
const ITEM = /^\s*([-*+]|\d+[.)])\s+/;

export function partsOf(prose: string): Part[] {
  const parts: Part[] = [];
  /** What the next line goes on with. */
  let open: Part | null = null;
  let fence: string | null = null;
  for (const line of prose.split("\n")) {
    const mark = FENCE.exec(line)?.[1];
    if (fence !== null) {
      if (mark?.startsWith(fence) && line.trim() === mark) fence = null;
      else parts.at(-1)!.text += `${parts.at(-1)!.text ? "\n" : ""}${line}`;
      continue;
    }
    if (mark || !line.trim()) {
      open = null;
      if (mark) parts.push({ kind: "code", text: "" });
      fence = mark ?? null;
    } else if (/^#+ /.test(line)) {
      parts.push({ kind: "heading", text: line.replace(/^#+ /, "") });
      open = null;
    } else if (open && !ITEM.test(line)) open.text += ` ${line.trim()}`;
    else {
      open = ITEM.test(line) ? { kind: "item", text: line.trim().replace(/^[-*+]\s+/, "• ") } : { kind: "text", text: line.trim() };
      parts.push(open);
    }
  }
  return parts;
}

/** A line of text, its `code` apart. */
export function spansOf(text: string): { code: boolean; text: string }[] {
  const spans: { code: boolean; text: string }[] = [];
  let from = 0;
  for (const m of text.matchAll(/(?<!`)(`+)(?!`)(.+?)(?<!`)\1(?!`)/g)) {
    if (m.index > from) spans.push({ code: false, text: text.slice(from, m.index) });
    spans.push({ code: true, text: m[2].trim() || m[2] });
    from = m.index + m[0].length;
  }
  if (from < text.length) spans.push({ code: false, text: text.slice(from) });
  return spans;
}
