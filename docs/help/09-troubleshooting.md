# Troubleshooting

## A bar says the Page changed outside slate

Claude, or another app, wrote the Page while you had unsaved edits. Autosave
waits until you choose: **Reload from disk** takes their version, **Keep my
edits** saves yours. Either way the side you drop is kept first, in
`~/Library/Application Support/slate/<space>/conflicts/`.

## Where did a deleted Page go?

To `~/Library/Application Support/slate/<space>/trash/`. The Space's own
git history has the rest: `git log -p -- <file>`.

## The leader does nothing

The leader works in Vim normal mode, outside text fields: press `<esc>`
first. With `[editor] vim = false` there is no leader; use `⌘P`, `⌘⇧P` and
`F1` instead.

## A key says "not yet"

which-key marks a binding **not yet** when its feature is not built; the
command palette leaves those out.

## slate isn't committing

Auto-commit needs the Space to be a git repository (REVIEW offers `git
init`) and to be on in Settings → Spaces → History. It waits for the quiet
period after the last change, 60 seconds by default.

## A card is missing from the Board

- A task needs `[status: …]` on the line itself, unless it is on the
  root `todo.md`. Lines in code blocks are never tasks.
- Check the view (`v`) and the filters (`/`), No project included.
- A ticked card with no Done date only shows under Done's **All** (`d`).

## Moving a plan to a project was refused

A plan is moved into `projects/<p>/plans/<name>/`. slate refuses when a plan
of that name is already there, or when the project name is not one folder
name; nothing moves. Rename the plan (`r` in PLAN's sidebar) and move it
again.

## Claude cannot see slate

`claude mcp list` should show `slate`; after rebuilding slate, restart Claude
Code. "refuses … read-only" means that Space is read-only for Claude: change
it in **Settings → Spaces**.

- Not listed: add it ([Driving from Claude](10-driving-from-claude.md)).
- Listed but failing: it may point at an old build. Run
  `claude mcp remove --scope user slate`, then add it again.
- `slate: command not found`: run `make install` in the slate repo and check
  `~/.local/bin` is on your `PATH`.

## `SPC c` or `SPC y y` says there is nothing to copy

They work on the Page open in WRITE, not on the Board or TODAY: open the Page
first. `SPC c` knows plans, grill rounds, specs, tickets, handoffs and Inbox
Pages; any other Page has no `/sw:` command, and a plan that is done or moved
has nothing left to do.

## A grill round will not move

On purpose: a round moves to Done when its last question is answered. `<cr>`
on it and answer, or `o` to reopen a question.

## The /sw: skills are missing or act old

- `/sw:… not found`: in Claude Code, `/plugin`, check `sw@agentic-workflow`
  is installed and enabled, then restart.
- Old behaviour after editing the skills: Claude Code runs a copy. Run
  `/plugin marketplace update agentic-workflow`, then restart.
- A permission prompt on every write: connect slate's MCP server, or add
  `~/chalk` to `permissions.additionalDirectories` in
  `~/.claude/settings.json`.

## You are near a usage limit

Before you run out, `/sw:handoff <what's next>`. It writes the state, the
branch and the next command to `projects/<slug>/handoffs/`. In a new session,
`/sw:pickup` carries on. Hand off early rather than be cut off.

## A link does not open

- A wiki link shown dotted points at a Page that does not exist; wiki links
  are not rewritten when a Page moves. `SPC y y` gives a link that survives
  a move.
- A `slate://` link to a Space your config does not have says so: add the
  Space (`⌘⇧O`, **Add space…**).
- A `slate://` link does nothing outside slate: run `make install` once, so
  macOS knows slate opens them.

## Where does slate keep things?

| File | Holds |
|---|---|
| `~/.config/slate/config.toml` | Spaces and every setting |
| `~/.config/slate/session.toml` | open windows: each one's Space, Page and mode |
| `~/.config/slate/pins.toml` | Harpoon pins |
| `~/Library/Application Support/slate/<space>/` | trash, conflict copies and what you've reviewed |
| `~/Library/Application Support/slate/runs/` | each plan's agent runs |
| `~/Library/Caches/slate/` | search index, semantic vectors and model: safe to delete, slate rebuilds them |

`SLATE_CONFIG_DIR`, `SLATE_DATA_DIR` and `SLATE_CACHE_DIR` move them. An
older slate kept trash, conflicts, review state and runs in Caches; the
first start after updating moves them to Application Support, never
writing over a file already there.

Next: [Driving from Claude](10-driving-from-claude.md).
