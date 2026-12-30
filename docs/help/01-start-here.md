# Start here

slate turns your ideas into code with an agent (Claude Code, OpenCode or
T3 Code). Your notes are plain markdown files in one folder, a **Space**:
`~/chalk` to begin with.

## Install (once)

1. In your copy of the slate repo, run `make install`. It puts slate in
   `/Applications` and `slate` in `~/.local/bin`, which must be on your `PATH`.
2. Open slate. It offers to make `~/chalk`: click **Create it (git init)**.

## Connect an agent (once)

1. Settings (`⌘,`) → **Agents** → **Connect**. Pick the agent (Claude Code,
   OpenCode or T3 Code). On **slate MCP connected**, click **Fix…**, then
   **Run it**.
2. On **sw skills available**, click **Fix…**, then **Run it**: slate
   installs the sw skills it ships (the commands show first). Restart any
   open agent sessions to get the `/sw:` commands.
3. Nothing else: your first run asks which repo the code is in.

## Your first build

1. TODAY opens first. Click **Add todo** (`a`), type the idea, press `<cr>`.
2. **Plan** it (`P`). Open the plan (`⌘P`, its name) and write what and why.
3. **Run ▸ Grill with Claude** (`⌘↩`; the label names the default agent).
   Name the project (**New project…**), then give its repo's folder.
4. The questions open in slate. **Accept suggestion** or type your own:
   the agent carries on by itself once the last one is answered.
5. Click **▶ Build** on the plan's card. The agent builds it test-first in a
   terminal, then reviews its own work. A bigger plan offers **▶ Write
   spec** first.
6. Anything waiting on you shows in TODAY.

## Stuck?

- Every button shows its key; a right-click shows a menu. Keys are Vim's:
  read [NORMAL and INSERT](15-words.md#normal-and-insert), or turn **Vim keybindings** off in Settings.
- `⌘P` finds a Page, `⌘⇧P` runs any command, `?` lists every key.
- Rather stay in the terminal? `SPC c` copies the next `/sw:` command.
- Each step in full: [Your first plan](02-your-first-plan.md).
