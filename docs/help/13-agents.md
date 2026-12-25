# Agents

slate can run Claude Code or OpenCode for you. It is another way to do the
same work, and it replaces nothing: Copy for Claude (`SPC c`), the
`SPC y` copy actions and pasting into a Claude Code session you started
yourself all work as before. Use whichever suits the moment.

## Run the next step

Open a Page and press `SPC a a` (or `⌘↵`). slate works out the Page's next
`/sw:` step, the same command Copy for Claude would copy, and runs it with
your default agent. `SPC a s` asks which agent first. Both are in the
command palette too, where the entry says the step: "Run ▸ Grill with
Claude".

### With the mouse

- **The Page header** has a split button, **Run ▸ \<next step\>**: "Grill
  with Claude", "Write spec with Claude", "Build TICK-021". The label is
  the same one the palette and Copy for Claude use. The main part runs the
  step with your default agent (`SPC a a`). The **▾** part opens a menu:
  Run with Claude Code and Run with OpenCode (each shows its key: `SPC a a`
  for your default agent, `SPC a s` for the other), Copy for Claude
  (`SPC c`) and Open in terminal. In the menu, `j` `k` and `<cr>` work too.
  The button hides on a Page with no next step, and on a grill round with
  open questions, where the header reads **Answer 2 questions** instead
  (answer them, then Send answers). While a run on the plan is working it
  reads **Running…** with **Stop**.
- **Board cards** whose next step is an agent's show it as a button at the
  card's foot, always, selected or not: **▶ Write spec**, **▶ Make
  tickets**, **▶ Build TICK-009**. A click runs the step, as **Run** (`r`)
  in the card's menu (`.` or a right-click) does; the menu also has
  **Sessions…** (`S`). Awaiting you cards keep their own action, such as
  "Answer 3 questions".
- **TODAY's Doing rows** have the same button; `R` runs the row
  under the cursor.
- **The plan tree** (PLAN's sidebar): a row's right-click menu has **Run
  next step** (`R` on the focused row), on the plan or the Page.
- With no agent set up, the run buttons are disabled and say "Set up in
  Settings → Agents". Copy for Claude still works.

| Step | Runs | Where |
|---|---|---|
| grill, spec, tickets, check | headless | the Agent panel at the bottom |
| build, pickup | interactively | a terminal: a new WezTerm tab, or a Terminal, Ghostty or iTerm window |
| every step with OpenCode | interactively | a terminal (see Permissions) |

The agent starts in the project's repo, taken from `_config.md`'s project
map. A run on a plan (or a Page in one) never starts in the Space's
folder: when the plan has no project, or its project has no repo row,
slate asks first. Pick the project (type to filter; `ctrl-n` makes a new
one from what you typed; `ctrl-j` `ctrl-k` move, `<cr>` picks, `<esc>`
cancels) and, if it has no repo yet, give the repo's folder (`~/` is your
home). slate writes `project:` on the plan and the project's row in
`_config.md`, then runs. A Page outside any plan (an Inbox Page, a
handoff) with no project runs in the Space's folder.

## Small plans skip the ceremony

The grill writes `size: small` or `size: large` on a plan it finishes. A
grilled **small** plan (one PR's worth) has **▶ Build** as its next step,
straight from its Decisions: no spec, no tickets, no spec approval. A
**large** one goes to **▶ Write spec**, then tickets. A plan without a
size works as before.

## One session per plan

A plan keeps one agent session: its first run starts it and keeps its id
(`claude:<id>` or `opencode:<id>`) in slate's data folder, by the plan's
`uid:`, not in the note (see [Sessions](17-sessions.md)). Every later run for that plan, from any of its Pages,
continues the same session, so the agent remembers the grill so far.

A headless Claude session stays running between runs, so the next one
starts at once. It ends after the idle time in Settings → Agents (30
minutes by default) or when slate quits; the next run resumes it.

## The Agent panel

`SPC a p` shows it. It streams what the agent is doing: its text, the
tools it calls, and the result. On the right is the run history: the
agent, the command, start and end, exit code and the Pages each run
touched (click one to open it). The history is kept per plan and survives
a restart (see Help → Sessions). Every key below is also a
button in the panel's header.

| Key | Does |
|---|---|
| `<c-c>` | Stop: ends the agent's process. The plan's session is kept. |
| `N` | New session: drops the plan's `agent_session:`, so the next run starts fresh |
| `T` | Open in terminal: continues the plan's session interactively |
| `S` | Sessions: the shown run's plan's Sessions view |
| `j` `k` | the previous or next run |
| `q` `<esc>` | close the panel |

## The grill loop

1. `SPC a a` on a plan runs `/sw:grill`. The agent writes the round.
2. slate opens the round as soon as it is written.
3. Answer the questions. While you answer, the agent waits on slate's
   `wait_for_answers` tool, so nobody has to type `next`.
4. When every question is answered, **Send answers** (`<c-enter>`, or the
   button in the round's header, always there once every question is
   answered) tells the plan's agent to carry on. It reads your answers and writes the next
   round, or moves on when it has what it needs.

## Who is editing

When an agent writes a Page through slate's MCP server, slate shows
"Claude · editing" on that Page's Board card, its row in the file tree and
the open Page's header. TODAY lists the agent sessions at work. The marks
fade a few minutes after the agent's last write, and nothing about them is
stored in your Space.

## Permissions

slate never skips the agent's permission checks. A headless Claude run may
use slate's MCP tools and read files (`--allowedTools
mcp__slate,Read,Grep,Glob`) and is never asked for more
(`--permission-prompts none`); anything else is refused. Terminal runs ask
you as usual. OpenCode's `run` has no way to be held to slate's tools, so
its runs open in a terminal, where it asks you; a headless OpenCode run
(Send answers in an OpenCode session goes to a terminal too) would use
OpenCode's own permissions. Settings → Agents shows the exact commands and
this difference before your first run.

## Settings → Agents

- **Default agent**: what `SPC a a` and `⌘↵` run.
- **Terminal**: where terminal runs open: WezTerm, Terminal, Ghostty or
  iTerm. Left on Automatic, it is WezTerm when WezTerm is installed, else
  Terminal. WezTerm opens a new tab in the running WezTerm (`wezterm cli
  spawn --cwd <dir> -- <command>`); when WezTerm isn't running (`wezterm
  cli list` fails), slate starts it (`wezterm start --cwd <dir> --
  <command>`).
- **End idle sessions after**: minutes.
- **sw skills folder**: the sw plugin's `skills/` folder. OpenCode does not
  load Claude Code plugins, so slate tells it to read the step's
  `SKILL.md` from here.
- **Test**: runs the CLI with `--version` and nothing else.
- Each agent's headless and terminal commands live in `config.toml` under
  `[agents.claude]` and `[agents.opencode]`, with `<prompt>` where the
  prompt goes.

### Connect

For each agent, Connect checks three things and only reads to do it:

| Check | Looks at |
|---|---|
| CLI found | the PATH, `/opt/homebrew/bin`, `/usr/local/bin`, `~/.local/bin` |
| slate MCP connected | Claude: `claude mcp get slate`. OpenCode: `slate` in `~/.config/opencode/opencode.json` |
| sw skills available | Claude: `claude plugin list`. OpenCode: the sw skills folder |

A failing check has a fix. slate shows its exact command first and runs it
only when you choose **Run it**:

- Claude's MCP: `claude mcp add --scope user slate -- <slate> mcp`.
- OpenCode's MCP: slate shows the change to `opencode.json`, backs the
  file up beside it, then adds `slate`.
- The sw plugin is installed inside Claude Code, so slate shows the two
  commands to copy: `/plugin marketplace add ~/git/personal/agentic-workflow`
  and `/plugin install sw@agentic-workflow`.

**Check again** looks again after you fix something by hand.
