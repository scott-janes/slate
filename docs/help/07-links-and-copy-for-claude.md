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

`SPC y y` (**Copy link**) copies the open Page's `slate://` link. It names the
Page by a `uid:` that slate adds to its frontmatter once, so the link still
works after the Page is renamed or moved, or filed to a project. Clicking one
anywhere opens it in the window that shows its Space.

## Copy for Claude

`SPC c` copies the command Claude needs for the open Page, with its absolute
path:

| The Page | Copies |
|---|---|
| a draft plan, or a grill round | `/sw:grill "<path>"` |
| a grilled plan | `/sw:build "<path>"` with `size: small` (the grill sets it), `/sw:spec "<path>"` with `size: large`; without a size, build when it has a `## Ticket` section and no spec or tickets, else spec |
| a ready plan, or a ticket | `/sw:build "<path>"` |
| a spec | `/sw:tickets "<path>"` |
| a handoff | `/sw:pickup "<path>"` |
| any other Inbox Page | `/sw:triage "<path>"` |

Paste it into Claude Code as it is.

## Copying a place or a selection for an agent

Under `SPC y` (the **Copy** group) are two more, for pointing an agent at
part of a Page:

- `SPC y f` copies the Page's absolute path and the cursor's line:
  `/Users/you/chalk/projects/slate/plans/v1/plan.md#L12`. In visual mode
  (`V`, then move) it copies the range, `…/plan.md#L12-L18`.
- `SPC y c` copies the selected lines (the cursor's line outside visual mode)
  as a fenced code block headed with the path and lines, for pasting into a
  prompt:

  ````markdown
  /Users/you/chalk/projects/slate/plans/v1/plan.md:12-18
  ```markdown
  …the lines…
  ```
  ````

Both are in the command palette too.

## Images

Paste (`⌘V`) or drop an image into a Page in the editor. slate saves it next
to the Page as `assets/<page-name>-<n>.png` (`.jpg`, `.gif`, `.webp` for
those kinds; it never replaces a file) and puts `![](assets/…)` in the Page.
In insert mode it goes at the cursor; in normal mode just after it, leaving
you in insert mode (Vim's own paste handling).
The preview shows images kept in the Space. When Claude reads the Page
through slate's MCP server, it is told where the images are, so it can open
them.

## Instructions for Claude in a Page

A line like `<!-- claude: ask for a repro first -->` is an instruction for
Claude about that Page. Templates can carry them (write them in a template
in `templates/`), and a Page made from the template keeps them. The preview
hides them and the editor shows them dimmed; Claude reads them with the rest
of the Page.

Next: [Settings](08-settings.md).
