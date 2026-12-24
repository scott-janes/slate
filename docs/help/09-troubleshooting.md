# Troubleshooting

## A bar says the Page changed outside slate

Claude, or another app, wrote the Page while you had unsaved edits. Autosave
waits until you choose: **Reload from disk** takes their version, **Keep my
edits** saves yours. Either way the side you drop is kept first, in
`~/Library/Caches/slate/<space>/conflicts/`.

## Where did a deleted Page go?

To `~/Library/Caches/slate/<space>/trash/`. The Space's own git history has
the rest: `git log -p -- <file>`.

## The leader does nothing

The leader works in Vim normal mode, outside text fields: press `<esc>`
first. With `[editor] vim = false` there is no leader; use `⌘P`, `⌘⇧P` and
`F1` instead.

## A key says "not yet"

which-key marks a binding **not yet** when its feature is not built; the
command palette leaves those out. REVIEW (`SPC 3`) and INSIGHTS (`SPC 4`)
show an empty state for now.

## A card is missing from the Board

- A line card needs `[status: …]` on the line itself, unless it is on the
  root `todo.md`. Lines in code blocks are never cards.
- Check the view (`v`) and the filters (`/`), Unfiled included.
- A ticked card with no Done date only shows under Done's **All** (`d`).

## Filing a plan was refused

A plan is filed into `projects/<p>/plans/<name>/`. slate refuses when a plan
of that name is already there, or when the project name is not one folder
name; nothing moves. Rename the plan (`r` in PLAN's sidebar) and file it
again.

## Claude cannot see slate

`claude mcp list` should show `slate`; after rebuilding slate, restart Claude
Code. "refuses … read-only" means that Space is read-only for Claude: change
it in **Settings → Spaces**.

## Where does config live?

| File | Holds |
|---|---|
| `~/.config/slate/config.toml` | Spaces and every setting |
| `~/.config/slate/session.toml` | open windows: each one's Space, Page and mode |
| `~/.config/slate/pins.toml` | Harpoon pins |
| `~/Library/Caches/slate/<space>/` | conflicts and trash |

`SLATE_CONFIG_DIR` and `SLATE_CACHE_DIR` move them.
