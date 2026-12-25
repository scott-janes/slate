// The editor's app keys (beyond Vim's own editing): `gd` follows the link
// under the cursor, `zf` shows or hides the frontmatter. vimrc.ts maps them, the editor's right-click menu
// shows them, and the action registry (`lib/actions.ts`) reads them.

export type EditorAction = "follow-link" | "toggle-frontmatter";

export const EDITOR_KEYS: { keys: string; action: EditorAction; label: string }[] = [
  { keys: "gd", action: "follow-link", label: "Open link (go to definition)" },
  { keys: "zf", action: "toggle-frontmatter", label: "Show or hide frontmatter" },
];

/** The keys of `action`. */
export const editorKeysOf = (action: EditorAction) => EDITOR_KEYS.find((k) => k.action === action)!.keys;
