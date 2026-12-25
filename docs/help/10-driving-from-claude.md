# Driving from Claude

Claude reaches your Spaces in two ways, and they mix freely:

1. **The `/sw:` skills** (`/sw:grill`, `/sw:build`, …), a Claude Code
   plugin. They write plans, rounds, specs, tickets and reviews into
   `chalk`, through slate's MCP server when it is connected and with plain
   file writes otherwise. See [The sw skills](11-the-sw-skills.md).
2. **`slate mcp`**, slate's own MCP server. With it you ask Claude in plain
   words to read, move, answer or create things in any Space.

Whichever side writes, the change is the same small edit to the file, so
slate shows Claude's work as it lands and Claude reads yours from disk.

slate can also run Claude Code or OpenCode itself (`SPC a a`): see
[Agents](13-agents.md). Settings → Agents → Connect checks and makes the
connection below for you.

## Connect slate to Claude (once)

`make install` in the slate repo puts `slate` in `~/.local/bin`. Then:

```bash
claude mcp add --scope user slate -- slate mcp
```

- `--scope user` makes it work from every repo.
- Restart Claude Code and check `/mcp`: `slate` should be connected. Ask
  "list my slate Spaces" to try it.
- It is the same binary as the app: without `mcp` it opens a window.
- After a new `make install`, restart Claude Code to pick up the new
  server. A Space you add in the app shows up for Claude straight away.

## The tools

Every tool takes an optional `space`; left out, it is the default Space
(`chalk`), and the listing tools look across every Space. A Page can be
given as a Space-relative path (with or without `.md`), a Page UID or a
`slate://` link.

| Tool | Does | Ask it like this |
|---|---|---|
| `spaces` | the Spaces, their folders, the default, and which are read-only | "which slate Spaces do I have?" |
| `read` | a whole Page, and the absolute paths of its images | "read the CSV import plan" |
| `write` | writes a whole Page, new or replacing one | "write a note inbox/ideas.md with …" |
| `edit` | replaces one exact piece of text that appears once | "in todo.md change 'Book dentist' to 'Book dentist Friday'" |
| `cards` | the Board: its cards, with column, kind, project, priority and progress | "what's on my Board awaiting me?" |
| `set_page` | moves a Board card to a column, sets its priority, or ticks it Done | "move the auth ticket to Doing" |
| `tasks` | your todos and other tasks (task lines with a status) | "my todos" · "what did I finish this week?" |
| `set_task` | ticks one, or sets its priority | "tick 'Book dentist'" |
| `answer_grill` | accepts a suggestion, or writes your answer and ticks it | "accept Q1 in round 2" · "answer Q2 with: server-side" |
| `wait_for_answers` | waits until the user answers a grill round in slate (or the timeout passes; call it again) | used by `/sw:grill`, so you don't type `next` |
| `search` | full-text search of a Space (`mode: text`): the best Pages, each with its title and matching line | "search slate for tantivy" · "find my notes that mention the auth flow" |
| `resolve` | finds a Page from a path, UID or link; `copy_link` gives its stable `slate://` link | "give me a link to the spec" |
| `templates` | the built-in and Space templates | "what templates does chalk have?" |
| `create_from_template` | makes a Page from a template, in the Inbox by default | "make a Plan called 'Word count'" |

- `set_page` writes `status:` with the column's word, the same for every
  type (`doing` for Doing); an old `state:` line is rewritten to
  `status:`/`stage:` first. Done adds today's `done:`; leaving Done removes
  it.
- A grill round cannot be moved: answer it (`answer_grill`) and it moves to
  Done by itself.
- `set_task` fails with "has changed since it was read" when the line
  moved on; Claude lists them again and retries.
- `page_cards` and `set_card`, the names before `cards` and `set_task`,
  still work until the next release, marked deprecated. So does `cards`
  called the old way, with a task filter (`agent`, `priority`, `done`,
  `personal` or status `in-progress`): it lists tasks, as `tasks` does.
- Edits change only their own lines. What you typed elsewhere in the Page
  is safe, and rewriting a Page keeps its `uid:`.

`search` takes words, `"a phrase"`, `-word` to leave Pages out, and
`title:` / `path:`, as `SPC f g` does (see [Search](14-search.md)).
`mode: semantic` finds Pages by meaning once you have turned semantic
search on in Settings → Search; while it is off, Claude is told so.

## Read-only Spaces

To let Claude read a Space but never write to it, set its MCP access in
**Settings → Spaces**, or in `config.toml`:

```toml
[[space]]
name = "work"
path = "~/git/work/notes"
mcp = "read-only"
```

Every tool that writes is then refused with an error naming the Space.
Reading still works, and the app can always write.

## Skills and MCP together

- `/sw:grill` writes a round; you say "accept Q1 and Q3, answer Q2 with …"
  and Claude uses `answer_grill`; then `next`.
- "What's waiting on me across everything?" reads the Board's Awaiting you
  with `cards`.
- The skills move cards as they work (a ticket to Doing, then Done),
  and you watch the Board follow.
- In slate, `SPC c` copies the next `/sw:` command for the open Page and
  `SPC y y` its `slate://` link; every skill takes either. `SPC y f` and
  `SPC y c` point Claude at lines of a Page (see
  [Links and Copy for Claude](07-links-and-copy-for-claude.md)).

Next: [The sw skills](11-the-sw-skills.md).
