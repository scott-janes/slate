# Troubleshooting

## The agent can't see slate

`claude mcp list` should show `slate`. Settings → Agents → **Connect**
checks it: **Fix…**, then **Run it**, fixes it.

- Listed but failing: it may point at an old build. Run
  `claude mcp remove --scope user slate`, then **Run it** in Connect again.
- After a new `make install`, restart Claude Code.
- `slate: command not found`: run `make install` and check `~/.local/bin`
  is on your `PATH`. An installed slate puts the command there itself when
  it starts (an AppImage, the Windows installer, a `.app`), unless a `slate`
  it didn't make is there; the `.deb` has it in `/usr/bin`.
- "refuses … read-only": the Space is read-only for agents; change it in
  Settings → Spaces.

## The /sw: skills are missing or act old

- `/sw:… not found`: Settings → Agents → **Connect**. If **sw skills
  available** fails, click **Fix…** → **Run it** to install them, then
  restart Claude sessions. In Claude Code, `/plugin` should list `sw@slate`
  as enabled.
- `/sw:` commands show up twice: the old sw plugin, from before slate
  shipped it, is still installed. Connect's Install removes it.
- Old behaviour after updating slate: slate's toast on start says "sw
  plugin X installed, slate carries Y". Settings → Agents → **Connect** →
  **sw skills available** → **Fix…** (Update) → **Run it**, then restart
  Claude sessions.
- Old skills although the version matches (the skills changed without a
  version bump): **sw skills available** → **Reinstall** copies slate's
  skills again and updates them in Claude Code; restart Claude sessions.
- "slate couldn't copy its sw plugin" on start: slate's data folder
  (`~/Library/Application Support/slate`) isn't writable. Fix that and
  restart slate; meanwhile OpenCode can use a sw skills folder you set.
- A permission prompt on every write: connect slate's MCP server, or add
  your Space's folder to `permissions.additionalDirectories` in
  `~/.claude/settings.json`.

## Run asks for a project and repo

On purpose: a plan's agent runs in its project's repo, never your notes
folder. Answer once; slate keeps it in `_config.md`.

## A code review shows no types

Resting the mouse on a name in the new code shows its type when the file's
language server is there:

- Settings → Agents → **Language servers** says **not found**: install it (the
  commands are in
  [Review and history](09-review-and-history.md#what-a-name-is)), then open
  the code review again. Installed but not found? Put its full path in the
  command field.
- "doesn't run, so there is no hover": the program ended twice by itself, and
  what it said last is in the brackets. For Rust that is often a missing
  component: `rustup component add rust-analyzer`. Fix it and restart slate.
- **No checkout at …: no hover**: slate couldn't make a worktree at that
  commit, and a message said why. If something else is at
  `.worktrees/review-…` in the repo, move it away. Or check out that commit in
  the repo yourself. Then open the review again.
- "Kept a review worktree with uncommitted changes": you approved, and the
  worktree slate had made for the review has changes in it. Take what you want
  from it, then `git worktree remove --force` it in the repo.

## A Page changed outside slate

An agent or another app wrote the Page while you had unsaved edits.
**Compare** (`gd`) shows the version on disk beside your edits in REVIEW.
**Reload from disk** (`gR`) takes theirs, **Keep my edits** (`gK`) saves
yours, from the banner or the comparison. The side you drop is kept first (see
[Reference: settings and files](13-reference-settings-and-files.md)).

## Where did a deleted Page go?

To slate's trash, in its data folder. The Space's git history has the rest.

## The leader does nothing

The leader (`SPC`) works in Vim's normal mode, outside text fields: press
`<esc>` first. With Vim keys off there is no leader: use `⌘P`, `⌘⇧P` and
`F1`.

## A card is missing from the Board

- A task needs `[status: …]` on its line, unless it is on `todo.md`.
- Check the view and the filters (Filters, `/`), No project included.
- A ticked card with no Done date shows only under Done **All**.

## Copy for Claude says there is nothing to copy

It works on the Page open in WRITE: open it first (on the Board, the
card's menu has it). A plan that is done or moved has nothing
left to do, and a Page that isn't a plan, spec, ticket, round, handoff or
Inbox Page has no `/sw:` command.

## A grill round won't move

On purpose: a round moves to Done when its last question is answered.

## Moving a plan to a project was refused

slate refuses when a plan of that name is already there, or the project's
name isn't one folder name; nothing moves. Rename the plan and try again.

## slate isn't committing

Auto-commit needs the Space to be a git repository and to be on in
Settings → Spaces → History.

## A link doesn't open

- A dotted wiki link points at a Page that isn't there; wiki links aren't
  rewritten when a Page moves. **Copy link** gives one that survives.
- A `slate://` link does nothing outside slate: run `make install` once.

## slate doesn't update

- **"Check for updates" can't get through:** slate needs to reach
  `github.com`. Behind a proxy it uses the system's.
- **It only links to the download:** this slate is a `.deb`, was built from
  source, or is somewhere slate may not write. On macOS move it from the
  disk image or Downloads to Applications; put an AppImage in a folder of
  your own.
- **The download "isn't signed" or its signature is wrong:** slate installed
  nothing. Try again
  later, or download it from the releases page.
- **An agent lost its slate tools (Windows):** the update closed its
  `slate mcp`. Restart the agent's session.

## You are near a usage limit

`/sw:handoff <what's next>` before you run out. In a new session,
`/sw:pickup` carries on.
