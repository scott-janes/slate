# Agents

slate can run Claude Code or OpenCode for you. It is another way to do the
same work, and it replaces nothing: Copy for Claude (`SPC c`), the
`SPC y` copy actions and pasting into a Claude Code session you started
yourself all work as before. Use whichever suits the moment.

## Run the next step

Open a Page and press `SPC a a` (or `⌘↵`). slate works out the Page's next
`/sw:` step, the same command Copy for Claude would copy, and runs it with
your default agent. `SPC a s` asks which agent first. Both are in the
command palette too.

| Step | Runs | Where |
|---|---|---|
| grill, spec, tickets, check | headless | the Agent panel at the bottom |
| build, pickup | interactively | a new terminal window (Terminal, Ghostty or iTerm) |

The agent starts in the project's repo, taken from `_config.md`'s project
map, or in the Space's folder when the plan has no project.

## One session per plan

A plan keeps one agent session: its first run starts it and writes its id
in `plan.md`'s frontmatter as `agent_session: claude:<id>` (or
`opencode:<id>`). Every later run for that plan, from any of its Pages,
continues the same session, so the agent remembers the grill so far.

A headless Claude session stays running between runs, so the next one
starts at once. It ends after the idle time in Settings → Agents (30
minutes by default) or when slate quits; the next run resumes it.

## The Agent panel

`SPC a p` shows it. It streams what the agent is doing: its text, the
tools it calls, and the result. On the right is this session's run
history: the agent, the command, start and end, exit code and the Pages
each run touched (click one to open it).

| Key | Does |
|---|---|
| `<c-c>` | Stop: ends the agent's process. The plan's session is kept. |
| `N` | New session: drops the plan's `agent_session:`, so the next run starts fresh |
| `T` | Open in terminal: continues the plan's session interactively |
| `j` `k` | the previous or next run |
| `q` `<esc>` | close the panel |

## The grill loop

1. `SPC a a` on a plan runs `/sw:grill`. The agent writes the round.
2. slate opens the round as soon as it is written.
3. Answer the questions. While you answer, the agent waits on slate's
   `wait_for_answers` tool, so nobody has to type `next`.
4. When every question is answered, **Send answers** (`<c-enter>`) tells
   the plan's agent to carry on. It reads your answers and writes the next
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
you as usual. Settings → Agents shows the exact commands before your first
run.

## Settings → Agents

- **Default agent**: what `SPC a a` and `⌘↵` run.
- **Terminal**: where terminal runs open.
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
