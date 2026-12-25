// Card attributes (`[status: …]`, `[priority: …]`, …) as small coloured
// chips, in the editor (editor.ts) and the preview (markdown.ts). Colours
// are the theme's chip tokens (themes.ts, `--chips-*`).

/** A line the core reads as a task (cards.rs `Task::parse`). */
export const TASK_LINE = /^([ \t]*)[*+-] \[( |x|X)\](?: |$)/;

export interface Attribute {
  key: string;
  value: string;
  /** Offsets in the line: `from` is the `[`, `to` is just after the `]`. */
  from: number;
  to: number;
}

const KEY = /^[a-z0-9_]+$/;

/**
 * The `[key: value]` attributes of a task line, as the core reads them
 * (cards.rs `attributes`): after the box, skipping `[[wiki links]]`. Not a
 * task line: none.
 */
export function attributesOf(line: string): Attribute[] {
  const task = TASK_LINE.exec(line);
  return task ? attributesIn(line, Math.min(task[1].length + 6, line.length)) : [];
}

/** The `[key: value]` attributes in `line` from offset `start` on. */
export function attributesIn(line: string, start = 0): Attribute[] {
  const out: Attribute[] = [];
  let i = start;
  while (i < line.length) {
    if (line[i] !== "[") {
      i++;
      continue;
    }
    if (line[i + 1] === "[") {
      const end = line.indexOf("]]", i);
      i = end < 0 ? line.length : end + 2;
      continue;
    }
    const close = line.indexOf("]", i);
    if (close < 0) break;
    const inner = line.slice(i + 1, close);
    const colon = inner.indexOf(":");
    const key = colon < 0 ? "" : inner.slice(0, colon);
    if (KEY.test(key)) {
      out.push({ key, value: inner.slice(colon + 1).trim(), from: i, to: close + 1 });
      i = close + 1;
    } else {
      i++;
    }
  }
  return out;
}

const STATUS_TOKEN: Record<string, string> = {
  "awaiting-you": "awaiting-you",
  "in-progress": "in-progress",
  blocked: "blocked",
};

const token = (name: string) => `var(--chips-${name})`;

/**
 * How a chip is drawn, so meaning never rests on colour alone: `tinted`
 * (coloured text on the chip background, the usual), `filled` (P1: the
 * colour as the background), `outlined` (P2), `plain` (P3: muted text, no
 * chip) and `kind` (a Card's kind: a quieter muted outline, set apart from
 * its status). The class `chip-<shape>` in styles/preview.css.
 */
export type ChipShape = "tinted" | "filled" | "outlined" | "plain" | "kind";

const PRIORITY_SHAPE: Record<string, ChipShape> = { "1": "filled", "2": "outlined", "3": "plain" };

export interface Chip {
  label: string;
  color: string;
  shape: ChipShape;
}

/**
 * How a Card attribute (status, priority, done, project, agent, kind, id)
 * shows as a chip; `null` for any other attribute.
 */
export function chip(key: string, value: string): Chip | null {
  const tinted = (label: string, name: string): Chip => ({ label, color: token(name), shape: "tinted" });
  switch (key) {
    case "status":
      return tinted(value, STATUS_TOKEN[value] ?? "fg");
    case "priority":
      return /^[123]$/.test(value)
        ? { label: `P${value}`, color: token(`priority-${value}`), shape: PRIORITY_SHAPE[value] }
        : tinted(value, "fg");
    case "done":
      return tinted(`done ${value}`, "done");
    case "project":
    case "agent":
      return tinted(value, key);
    case "kind":
      return { label: value, color: token("fg"), shape: "kind" };
    case "id":
      return tinted(value, "fg");
    default:
      return null;
  }
}

/** The chip for an attribute as an element (the editor's widget). */
export function chipElement(key: string, value: string): HTMLElement | null {
  const c = chip(key, value);
  if (!c) return null;
  const el = document.createElement("span");
  el.className = `chip chip-${c.shape}`;
  el.dataset.key = key;
  el.style.setProperty("--chip-color", c.color);
  el.title = `${key}: ${value}`;
  el.setAttribute("aria-label", `${key}: ${value}`);
  el.textContent = c.label;
  return el;
}

const escapeHtml = (s: string) =>
  s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);

/** The chip for an attribute as HTML (the preview). */
/** A task's text without its attributes, spaces collapsed (the Card title). */
export function titleOf(text: string): string {
  let out = "";
  let at = 0;
  for (const a of attributesIn(text)) {
    out += `${text.slice(at, a.from)} `;
    at = a.to;
  }
  return (out + text.slice(at)).split(/\s+/).filter(Boolean).join(" ");
}

export function chipHtml(key: string, value: string): string | null {
  const c = chip(key, value);
  if (!c) return null;
  const label = escapeHtml(`${key}: ${value}`);
  return `<span class="chip chip-${c.shape}" data-key="${escapeHtml(key)}" style="--chip-color: ${c.color}" title="${label}" aria-label="${label}">${escapeHtml(c.label)}</span>`;
}
