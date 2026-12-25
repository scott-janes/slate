# Sessions

Every plan keeps a record of the agent sessions that worked on it, so you
can see what ran, pick an older session up again, or read what was said.

## The chip and the Sessions view

A plan's header in WRITE shows a chip such as **Claude · 3 runs · 12m
ago** once an agent has run on it. Click it to open the plan's **Sessions**
view. You can also open it from:

- the plan's Board card menu (`.` or a right-click, then **Sessions…** or
  `S`), on the plan or any of its tickets, specs and rounds;
- the Agent panel (**Sessions** or `S`);
- the PLAN sidebar's **Agents** tab;
- the command palette: **Sessions of this plan**.

The view lists every session tied to the plan, newest first: the plan's
current one (marked **current**) and the earlier ones.
Each shows the agent, the session id, when it started and was last active,
whether it is **live** or **ended**, how many runs it had and the Pages
they touched. Expand one (the ▸, or `l`) to see its runs: the step, the
command, start and end, exit code and the Pages each run wrote (click one
to open it).

| Button | Key | Does |
|---|---|---|
| Resume here | `r` | makes the session current and runs the plan's next step in it, in slate |
| Open in terminal | `t` | continues the session in your terminal: `claude --resume <id>` (or OpenCode's `--session <id>`) |
| Make current | `c` | makes it the plan's current session, so the next run continues it |
| Forget | `d`, then `y` | drops its runs from the plan's history (and stops it being current) |
| View conversation | `v` | the agent's own transcript, read-only |
| | `j` `k` | the next or previous session |
| | `l` `h` | show or hide its runs |
| ×  | `q` `<esc>` | close (from a conversation: back to the list) |

## View conversation

Claude Code keeps each session's conversation on your Mac, in
`~/.claude/projects/<the folder it ran in>/<session id>.jsonl`. When that
file is there, **View conversation** shows it: what you asked, what Claude
said and the tools it called. slate only reads it. OpenCode keeps no such
file slate can read, so its sessions have no View conversation.

## Where the history lives

Each plan's runs are kept in one small file in slate's data folder,
`~/Library/Application Support/slate/runs/<plan uid>.jsonl`, never in your
Space (and not in Caches, which macOS may empty). The
plan gets a `uid:` in its frontmatter on its first run, so the history
follows the plan if you move or file it. Delete the file to forget a
plan's history. The plan's current session sits beside it, in
`<plan uid>.session`, so the plan's note holds no bookkeeping.

An older plan with an `agent_session:` line in its frontmatter still
works: slate moves the line into the data folder the next time it runs an
agent on the plan. To move every plan in a Space at once, run
`slate migrate-sessions <space>` (`--dry-run` lists them first).

## Agents at work

The PLAN sidebar's **Agents** tab (`<` `>` to reach it) lists the agent
sessions working in this Space now: runs slate started and Claude sessions
writing through slate's MCP server. Each row names the agent and its plan;
click it (or `<cr>`) to open that plan's Sessions view.
