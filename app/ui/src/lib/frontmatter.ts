// Frontmatter folding: hidden by default, shown with a toggle. The text
// stays in the document (and the file); only the view hides it.
import { RangeSetBuilder, StateField, type EditorState, type Extension } from "@codemirror/state";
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

class FrontmatterMarker extends WidgetType {
  toDOM(): HTMLElement {
    const el = document.createElement("div");
    el.className = "cm-frontmatter-hidden";
    el.textContent = "--- frontmatter ---";
    el.title = "Frontmatter hidden (toggle in the toolbar)";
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

/** Hides the frontmatter behind a one-line marker. */
export function hideFrontmatter(): Extension {
  return hidden;
}
