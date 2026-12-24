# Links and Copy for Claude

## Links between Pages

- `[[wiki links]]` name a Page by its path: `[[projects/slate/GLOSSARY]]`.
  Type `[[` for suggestions. A link to a Page that does not exist yet shows
  dotted and faded.
- Relative links work too: `[the plan](../plan.md)`.
- `gd` in the editor, or a click in the preview, follows a link; `<C-o>`
  comes back.
- The **Backlinks** list in WRITE's sidebar shows every Page linking here.

## slate:// links

`SPC y` (**Copy link**) copies the open Page's `slate://` link. It names the
Page by a `uid:` that slate adds to its frontmatter once, so the link still
works after the Page is renamed or moved, or filed to a project. Clicking one
anywhere opens it in the window that shows its Space.

## Copy for Claude

`SPC c` copies the command Claude needs for the open Page, with its absolute
path:

| The Page | Copies |
|---|---|
| a draft plan, or a grill round | `/sw:grill "<path>"` |
| a grilled plan | `/sw:build "<path>"` when it has no spec or tickets, else `/sw:spec "<path>"` |
| a ready plan, or a ticket | `/sw:build "<path>"` |
| a spec | `/sw:tickets "<path>"` |
| a handoff | `/sw:pickup "<path>"` |
| any other Inbox Page | `/sw:triage "<path>"` |

Paste it into Claude Code as it is.

Next: [Settings](08-settings.md).
