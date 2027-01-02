# Reference: settings and files

## Settings

`SPC ,`, `⌘,` or the gear opens Settings over the whole window. Every
change saves at once to `~/.config/slate/config.toml`; there is no Save.
**Reset to defaults** puts the section you are on back. Type in **Search**
to find a setting by what it does.

| Section | Holds |
|---|---|
| Appearance | theme, font and size (eight themes, each at 4.5:1 contrast or more) |
| Editor | Vim keys, wrapping, line numbers, Show frontmatter |
| Preview | where the preview sits; scroll sync |
| Search | semantic search on or off, and its model |
| Keybindings | the leader, its bindings and the global shortcuts; slate refuses a clash |
| Spaces | what agents may do in each Space; History: the auto-commit quiet period (5 seconds or more) and auto-commit per Space; Sync: each Space's remote URL with Test, Set, Sync now and My server…, Clone a Space from a remote, and Auto-sync per Space, off by default (after slate commits, at start, every 5 minutes); Private projects: the projects kept on this computer, out of what the Space syncs |
| Agents | the default agent, each step's agent and model, the default models, T3 Code's output and poll interval, the terminal, this computer's name, idle sessions, the exact commands, sw skills folder, Code review: what reviews open in and the language servers they ask (their command, on or off), Connect |
| Notifications | on or off, finished runs, priority 1 only, quiet hours, which Spaces notify |
| Insights | open INSIGHTS, write the weekly review |
| Startup | the Space a new window opens, the mode it starts in, reopening the last session |
| Updates | the slate you run, **Check for updates**, and whether slate looks by itself |
| Help | these pages (`SPC ?`, `F1`, or `?` outside a text field) |

## Agents and Connect

- **Default agent**: what `SPC a a` and **Run** use.
- **Claude Code opens in**, **OpenCode opens in**: a terminal, or the
  agent's own app ([Running agents](08-running-agents.md)). T3 Code always
  opens in T3 Code.
- **Terminal**: the ones your system has: WezTerm, Ghostty, iTerm or the
  system's own. Automatic is WezTerm when it is installed (a new tab in the
  running WezTerm), else the system's: Terminal, your desktop's, or Windows
  Terminal (PowerShell without it).
- **End idle sessions after**: minutes (30). Also for the language servers of
  an open code review, which start again when you next hover.
- **This computer's name**: what a ticket built here says on your other
  computers ([Running agents](08-running-agents.md)); empty is the system's
  name for it. Letters, digits, dots, hyphens and spaces, up to 40. Kept in
  this computer's `config.toml` (`computer` in `[agents]`), never synced.
- **Steps**: each sw step (Grill, Write spec, Build, Tickets, Pickup,
  Triage) runs with the agent and model set on its row, else the default
  agent and that agent's default model. Each agent's **Model** picker
  lists what slate found (Claude's aliases, `opencode models`, T3 Code's
  providers with their models) with **Refresh**; **Custom…** types any
  other id. T3 Code's list has every provider turned on there, as
  "Claude → Opus 5.6", without the models hidden there; for a provider
  slate finds no models for, pick it and type the id. A step keeps its own
  provider with its model. A model typed without one (`provider: model`)
  runs on T3 Code's **Provider** setting, and is refused when that is
  empty; with no model, the project's default runs, and a project with
  none refuses the run.
  A note under each row says what kind of model suits the step:
  a strong **reasoning** model for Grill and Write spec, a strong **coding**
  model for Build (its review runs on it too), a **mid-range** one for
  Tickets and Triage, a **fast, cheap** one for Pickup. It is advice only:
  slate never picks a model for you.
- **T3 Code**: **Output** — Live polling (the Agent panel follows the
  thread while it runs) or Final reply only; **Poll every** seconds
  (1–60) in Live mode. T3 Code runs every step in the background: its
  approvals and its threads live in the T3 Code app.
- **sw skills folder**: optional. OpenCode and T3 Code can't load Claude
  Code plugins (T3 Code passes `/sw:` to its provider as plain text),
  so their prompt names a skill's `SKILL.md`: empty uses the skills slate
  ships (its copy in slate's data folder, `.plugin/skills`); set it to a
  working copy's `skills/` to try changes.
- **Steps** → **Tour**: who writes the tour of a code review. With nothing set it
  is the agent that built the change, not the default agent. Claude Code with a
  model (none: its default one) writes it after the build instead, and is sent
  the change's code, its ticket and the builder's notes. In `[agents.steps.tour]`
  as `agent` and `model`. OpenCode and T3 Code aren't offered, and do nothing
  there: slate can't be sure they run without tools.
- **Open reviews in**: Hunks (one change at a time), Diff, Tour, or the last
  one you used. In `[code_review]` as `open_in` (`hunks`, `diff`, `tour`,
  `last`), with `last_style`, the one you last switched to.
- **Open in Tour when a change is big**: over how many lines, added and removed
  together (`large`, 300), and whether it does (`large_in_tour`).
- **Build writes the tour**: in projects with Code review on, a build explains
  its change step by step (`tour`), or leaves notes for the model set in
  **Steps** → **Tour**. Off, nobody writes one.
- A language server's own command is in `[code_review.servers.<name>]`
  (`command`, `off`). This file never syncs, so no Space or repo can say what
  slate starts.
- Each agent's commands are in `config.toml` under `[agents.claude]`,
  `[agents.opencode]` and `[agents.t3]`, with `<prompt>` where the prompt
  goes; its default model is in `[agents]` beside them (`claude_model`,
  `opencode_model`, `t3_provider` + `t3_model`), the per-step rows in
  `[agents.steps]`.

**Connect** checks each agent, reading only. A check that fails has
**Fix…** (slate shows the command, and runs it only when you click **Run
it**) or **How to fix** (commands to copy):

| Check | Looks at | Fix |
|---|---|---|
| CLI found | the `PATH`, then where installers put CLIs (Homebrew, npm, WinGet, Scoop, `~/.local/bin`) | install it (**How to fix** has your system's command) |
| T3 Code server running | `t3 thread show` against T3 Code's server | start T3 Code (or `t3 service install` for the background service), then Check again |
| slate MCP connected | `claude mcp get slate`; OpenCode: `~/.config/opencode/opencode.json`; T3 Code: `~/.t3/userdata/settings.json` under `mcpServers` | `claude mcp add --scope user slate -- slate mcp`; OpenCode and T3 Code: slate adds it, backing the file up first |
| sw skills available | `claude plugin list --json` (`sw@slate`, loading from slate's copy); OpenCode: the sw skills folder, else the skills slate ships; T3 Code: Claude Code's plugins (its Claude provider loads them) | **Install**: slate refreshes its copy, removes the old sw plugin from before slate shipped it, then runs `claude plugin marketplace add <slate's copy>` and `claude plugin install sw@slate`. **Update**, when `sw@slate` is at another version than slate carries ("sw X installed, slate carries Y"): slate refreshes its copy, then runs `claude plugin marketplace update slate` and `claude plugin update sw@slate`. **Reinstall**, on an installed row: slate copies its skills again whatever the version, then runs Update's commands. Restart Claude sessions after any of them. OpenCode: none needed; T3 Code: the same fixes as Claude Code (its skills come through Claude Code's plugins) |

On start, slate checks Claude Code's sw plugin once: at another version,
a toast points at **Update** here. Nothing updates until you click it.

## Permissions

A background Claude run gets `--allowedTools mcp__slate,Read,Grep,Glob`
and `--permission-prompts none`: anything else is refused, never asked.
Terminal runs ask you as usual. OpenCode can't be held to slate's tools,
so its runs open in a terminal. To let the skills write your notes from
any repo without asking, add your Space's folder to
`permissions.additionalDirectories` in `~/.claude/settings.json`.

## Notifications and toasts

A notification from the system comes when a card or task lands in Awaiting you in
any Space, from an agent, git or another editor (not you), and when an agent
run slate started finishes. A click opens its Page. Quiet hours (22:00 to
08:00 unless you change them) send nothing, and nothing is sent later.

Messages inside slate are toasts at the bottom right: errors stay ten
seconds, notices five, and × dismisses one.

## Updates

slate looks for a new version when it opens and once a day (Settings →
Updates turns that off), and shows a notice when there is one. It never
installs or restarts by itself.

- **Restart to update** saves your Pages, commits what is waiting, installs
  the new version and opens slate again with the same windows. If an agent
  run is under way, slate says that restarting stops it and asks first.
- **On Windows** the installer closes every slate, also the `slate mcp` that
  agent sessions use. slate says so first; restart those sessions after.
- **On macOS and Linux** agent sessions keep the slate they started with
  until they end. macOS may ask again whether slate may open your folders.
- **A `.deb`, or a slate built from source,** isn't replaced: the notice
  links to the download.
- slate asks GitHub which version is the newest and sends nothing about you.
  It installs only what is signed with slate's own key.

A server's slate: `slate update`
([History and undo](09-review-and-history.md)).

## Files

| File | Holds |
|---|---|
| `~/.config/slate/config.toml` | the Spaces and every setting |
| `~/.config/slate/session.toml` | open windows: each one's Space, Page and mode |
| `~/.config/slate/pins.toml` | pins |
| `<data root>/<space>/` | trash, conflict copies, what you've reviewed (`review.json`) and this computer's name in the lists of reviewed Pages (`computer-id`, random) |
| `<data root>/runs/` | each plan's agent runs and its current session |
| `<cache root>/<space>/` | the search index and semantic vectors |
| `<cache root>/.models` | the semantic search model |

The data root is `~/Library/Application Support/slate` on macOS,
`~/.local/share/slate` on Linux and `%APPDATA%\slate` on Windows; the cache
root is `~/Library/Caches/slate`, `~/.cache/slate` and `%LOCALAPPDATA%\slate`.

Caches are safe to delete: slate rebuilds them. A plan's runs are in
`<data root>/runs/<plan uid>.jsonl`
(`~/Library/Application Support/slate/runs/<plan uid>.jsonl` on macOS), by the `uid:`
slate gives the plan, so they follow it when it moves; its session is in
`<plan uid>.session` beside it. Delete the file to forget the history.
`SLATE_CONFIG_DIR`, `SLATE_DATA_DIR` and `SLATE_CACHE_DIR` move these.

A Space's own files:

| File | Holds |
|---|---|
| `todo.md` | your todos |
| `inbox/` | new plans and captured notes |
| `projects/<project>/` | a project's plans, `TESTING.md`, handoffs, retros |
| `_config.md` | the project map: `Repo path`, `Slug`, `Base branch`, `Flow`, `Review gate`, `Code review` |
| `templates/` | your templates |
| `reviews/weekly/` | the weekly reviews |
| `.slate/reviewed/`, also in each project's folder | hidden, slate's own: the Pages reviewed, a file for each computer, in a Space with a remote |

A project map row:

```markdown
| Repo path | Slug | Base branch | Flow | Review gate | Code review |
|---|---|---|---|---|---|
| ~/code/my-app | my-app | main | stacked | on | off |
```

`Review gate` is on unless it says **off**; `Code review` is off unless it
says **on** ([REVIEW](09-review-and-history.md)).

## A Space's MCP access

To let agents read a Space but never write to it, set its access to
read-only in Settings → Spaces, or in `config.toml`:

```toml
[[space]]
name = "work"
path = "~/work/notes"
mcp = "read-only"
```
