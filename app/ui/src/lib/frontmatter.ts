// Frontmatter folding: hidden by default (WRITE's header shows it as
// pills, `lib/app/pills.ts`), shown with the Frontmatter pill or `zf`. The
// text stays in the document (and the file), so line numbers stay true to
// it; only the view hides it, and the cursor stays out of it (`gg` lands
// on the first body line).
import { EditorSelection, EditorState, RangeSetBuilder, StateField, type Extension, type Text } from "@codemirror/state";
import { Decoration, EditorView, WidgetType, type DecorationSet } from "@codemirror/view";

/**
 * Where the frontmatter ends: the offset just past the closing `---`
 * (before its line break), or null when the text has no frontmatter. Same
 * rule as slate-core: the first line is `---` and a later line is `---`.
 */
export function frontmatterEnd(text: string): number | null {
  const lines = text.split("\n");
  if (lines[0].replace(/\r$/, "") !== "---") return null;
  let offset = lines[0].length + 1;
  for (let i = 1; i < lines.length; i++) {
    const line = lines[i];
    if (line.replace(/\r$/, "") === "---") return offset + 3;
    offset += line.length + 1;
  }
  return null;
}

/** A frontmatter key's raw value (quotes taken off) and its 1-based line. */
export interface FrontmatterField {
  value: string;
  line: number;
}

/** The frontmatter's top-level `key: value` lines, by key (the first of a repeated key). */
export function frontmatterFields(text: string): Record<string, FrontmatterField> {
  const end = frontmatterEnd(text);
  if (end === null) return {};
  const fields: Record<string, FrontmatterField> = {};
  text
    .slice(0, end)
    .split("\n")
    .forEach((raw, i) => {
      const m = /^([A-Za-z_][\w-]*):\s*(.*?)\s*$/.exec(raw.replace(/\r$/, ""));
      if (!m || i === 0 || m[1] in fields) return;
      fields[m[1]] = { value: m[2].replace(/^(["'])(.*)\1$/, "$2"), line: i + 1 };
    });
  return fields;
}

/**
 * Where the body starts in a CodeMirror document: the line after the
 * closing `---` (the end when nothing follows), or null without
 * frontmatter. Reads only the frontmatter's lines.
 */
function bodyStartOf(doc: Text): number | null {
  if (doc.line(1).text.replace(/\r$/, "") !== "---") return null;
  for (let n = 2; n <= doc.lines; n++) {
    const line = doc.line(n);
    if (line.text.replace(/\r$/, "") === "---") return n < doc.lines ? doc.line(n + 1).from : line.to;
  }
  return null;
}

class FrontmatterMarker extends WidgetType {
  toDOM(): HTMLElement {
    const el = document.createElement("div");
    el.className = "cm-frontmatter-hidden";
    el.textContent = "frontmatter · zf";
    el.title = "Frontmatter hidden: the header's pills show it (zf, or the Frontmatter pill, shows the YAML)";
    return el;
  }
  eq(): boolean {
    return true;
  }
}

function decorations(state: EditorState): DecorationSet {
  const end = frontmatterEnd(state.doc.toString());
  const builder = new RangeSetBuilder<Decoration>();
  if (end !== null) {
    builder.add(0, end, Decoration.replace({ block: true, widget: new FrontmatterMarker() }));
  }
  return builder.finish();
}

const hidden = StateField.define<DecorationSet>({
  create: decorations,
  update: (value, tr) => (tr.docChanged ? decorations(tr.state) : value),
  provide: (field) => [
    EditorView.decorations.from(field),
    EditorView.atomicRanges.of((view) => view.state.field(field)),
  ],
});

/** Keeps every cursor out of the hidden frontmatter: one moved into it (`gg`, `k`) lands on the first body line. */
const keepOut = EditorState.transactionFilter.of((tr) => {
  if (!tr.selection) return tr;
  const start = bodyStartOf(tr.newDoc);
  if (start === null || tr.selection.ranges.every((r) => r.from >= start)) return tr;
  const out = EditorSelection.create(
    tr.selection.ranges.map((r) => EditorSelection.range(Math.max(r.anchor, start), Math.max(r.head, start))),
    tr.selection.mainIndex,
  );
  return [tr, { selection: out, sequential: true }];
});

/** Where a cursor outside the hidden frontmatter goes: `at`, or the first body line when `at` is in it. */
export function outsideFrontmatter(doc: Text, at: number): number {
  const start = bodyStartOf(doc);
  return start === null ? at : Math.max(at, start);
}

/** Hides the frontmatter behind a one-line marker and keeps the cursor out of it. */
export function hideFrontmatter(): Extension {
  return [hidden, keepOut];
}
