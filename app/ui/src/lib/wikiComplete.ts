// `[[` autocomplete in the editor: after `[[`, the Space's Page names
// (without `.md`) are offered, fuzzy-matched by CodeMirror as you type;
// taking one writes the name and closes the link (`]]`, unless the pairs
// already did), leaving the cursor after it.
import { type Completion, type CompletionContext, type CompletionResult, autocompletion } from "@codemirror/autocomplete";
import type { Extension } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";

/** Writes `name` as the link's target, then `]]` (or whatever of it is missing). */
function applyLink(name: string) {
  return (view: EditorView, _completion: Completion, from: number, to: number) => {
    const after = view.state.sliceDoc(to, to + 2);
    const have = after.startsWith("]]") ? 2 : after.startsWith("]") ? 1 : 0;
    view.dispatch({
      changes: { from, to, insert: name + "]]".slice(have) },
      selection: { anchor: from + name.length + 2 },
      userEvent: "input.complete",
    });
  };
}

/** The completion source: Page names after an open `[[`. */
export function wikiLinkSource(pages: () => readonly string[]) {
  return (context: CompletionContext): CompletionResult | null => {
    const open = context.matchBefore(/\[\[[^\]|#\n]*/);
    if (!open) return null;
    return {
      from: open.from + 2,
      options: pages().map((path) => {
        const name = path.replace(/\.md$/, "");
        return { label: name, type: "text", apply: applyLink(name) };
      }),
      validFor: /^[^\]|#\n]*$/,
    };
  };
}

/** Autocomplete with only the wiki-link source. */
export function wikiLinkCompletion(pages: () => readonly string[]): Extension {
  return autocompletion({ override: [wikiLinkSource(pages)], icons: false });
}
