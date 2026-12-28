// The editor's app keys (beyond Vim's own editing): `gd` follows the link
// under the cursor, `zf` shows or hides the frontmatter; while the conflict
// banner shows, `gd` `gR` `gK` are its Compare, Reload and Keep. vimrc.ts maps them, the editor's right-click menu
// shows them, and the action registry (`lib/actions.ts`) reads them.

export type EditorAction = "follow-link" | "toggle-frontmatter";

export const EDITOR_KEYS: { keys: string; action: EditorAction; label: string }[] = [
  { keys: "gd", action: "follow-link", label: "Open link (go to definition)" },
  { keys: "zf", action: "toggle-frontmatter", label: "Show or hide frontmatter" },
];

/** The conflict banner's keys (TICK-010): they act only while it shows; otherwise `gd` follows a link and `gR` `gK` do nothing. */
export type ConflictAction = "compare" | "reload" | "keep";

export const CONFLICT_KEYS: { keys: string; action: ConflictAction; label: string }[] = [
  { keys: "gd", action: "compare", label: "Compare" },
  { keys: "gR", action: "reload", label: "Reload from disk" },
  { keys: "gK", action: "keep", label: "Keep my edits" },
];

/** The keys of `action`. */
export const editorKeysOf = (action: EditorAction) => EDITOR_KEYS.find((k) => k.action === action)!.keys;
