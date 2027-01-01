---
name: notebook
description: "Storage adapter for the sw workflow skills: the only place that knows where the notebook (a slate Space) lives, path conventions, frontmatter schemas and how the Board is driven. Other sw skills load it by path; not for direct use."
disable-model-invocation: true
---

# notebook — storage adapter

Every sw workflow skill touches storage ONLY through the ops below. Read this
file completely, then `references/layout.md` and `references/conventions.md`.

Hard rules:

1. Workflow skills never name tools, file paths outside the Space layout, or
   Board syntax directly. They say `nb.read(...)`, `nb.status(...)`, "open a
   grill round".
2. This skill holds no workflow logic (interviewing, spec writing,
   reviewing). It only stores and fetches.
3. Changing backend means editing this directory only.

## Step 1 — the Space

The notebook is a **slate Space**: a folder of markdown files, viewed and
edited in the slate app. Format contract: `docs/space-format/` in the slate
repo (start at its `index.md`).

```
SPACE = $SW_SPACE if set, else ~/chalk   (slate's default Space, `chalk`)
```

**Started by slate from another computer** (you called `start_run`): its
answer is the notebook. `SPACE` is its `folder`, its `space` goes with every
MCP op as `space:` and `path` is the Page to work on. `project`, `repo`,
`base_branch` and `flow` settle Step 3. Don't look for any of them again.

All `nb.*` paths below are relative to `SPACE`, `.md` included. If `SPACE`
does not exist, stop and tell the user; do not create it.

**Writable**: anywhere in `SPACE`. Notes live in `projects/<slug>/`,
`inbox/`, `todo.md` and `_config.md`. How to use slate and these skills is
in slate's Help (`SPC ?`), not in the Space.

## Step 2 — the ops

Two dialects. **slate MCP** when its tools (`mcp__slate__*`; some agents
write the names differently: go by the last part, `set_page`) are connected,
else **files** (your own file tools on `SPACE`). Same ops, same results on
disk. In MCP mode pass `space:` only when `SPACE` isn't slate's default
Space (`spaces` lists them).

| Op | slate MCP | files fallback |
|---|---|---|
| `nb.list(prefix)` | Glob `SPACE/<prefix>**/*.md` (no MCP tool) | same |
| `nb.read(page)` | `read` | Read |
| `nb.write(page, text)` | `write` (new pages, or after a `read`) | Write |
| `nb.edit(page, old, new)` | `edit` | Edit, exact-match replace |
| `nb.append(page, text)` | `read` → `edit` the tail (`write` if missing) | Read → Edit (Write if missing) |
| `nb.search(q)` | Grep in `SPACE` (no MCP tool) | same |
| `nb.resolve(ref)` | `resolve` (`copy_link: true` for a stable link to hand out) | see “slate links” below |
| `nb.pages(filter)` — the Board's cards (one per Page) | `cards` (status, project, kind) | Grep frontmatter `status:` (and `stage:`) of plans, specs, tickets, grill rounds, `status:` Pages; column per conventions.md |
| `nb.status(page, column, reason?)` — `awaiting-you`, `todo`, `doing`, `blocked` or `done`; `reason` (one line) only with `blocked` | `set_page(status: <column>)`, with `reason: <reason>` for blocked; `set_page(done: true)` for done (it rewrites an old `state:` line itself) | Edit the frontmatter `status:` line (an old `state:` line → `status:`/`stage:`, conventions.md); add it as the last key if missing; done → also `done: <today>`, leaving Done → remove `done:`; when the column changes, also set `since: <today>` (in place, or as the last key); blocked with a reason → `blocked_reason: <reason>`, leaving Blocked → remove `blocked_reason:`; leaving Doing → remove `building:` |
| `nb.stage(page, word)` — a plan's `draft`/`grilling`/`grilled`/`specced`, a spec's `draft`/`ready` | `edit` the frontmatter `stage:` line (add it after `status:` if missing) | same, with Edit |
| `nb.tasks(filter)` — tasks (task lines with a status) | `tasks` | Grep `^\s*[*-] \[[ x]\] .*\[status: ` in `SPACE` + every line of `todo.md` |
| `nb.tick(task)` | `set_task(done: true)` | Edit `[ ]` → `[x]`, append `[done: YYYY-MM-DD]` |
| `nb.answer(round, Qn, text?)` | `answer_grill` (no text = accept suggestion) | tick the question, fill `answer:`; all ticked → `status: answered` + `done: <today>` |
| `nb.wait_answers(round)` | `wait_for_answers(path)`: blocks until every question is answered or one asks for a rephrase, and returns the answers; on `outcome: timeout` call it again (no tokens spent while it waits) | none: end the turn and let the user say `next` |
| `nb.delete(page)` | `rm` — only inbox pointers and rounds a skill has moved, only when a skill says so | same |

Safety rules:

- **Edit, don't rewrite, existing pages.** The user ticks boxes and types
  answers in slate while you work. Whole-page writes overwrite their
  changes, so change existing pages only with `nb.edit` (or `nb.status`, `nb.stage`,
  `nb.answer`) and re-read the page right before editing.
- Space-relative paths only: no `..`, no leading `/`, `.md` pages only.
- Never put secrets in the Space; it is a git repo.
- An MCP error naming a read-only Space → tell the user; don't fall back to
  files to get around it.

### slate links

Wherever a skill takes a plan, page or ticket it also accepts a Space path
(`projects/x/plans/y/plan`, `.md` optional), a bare Page UID, or a link:

| Link | Page |
|---|---|
| `slate://<space>/page/<uid>` | the Page with frontmatter `uid: <uid>` in that Space |
| `slate://page/<uid>` | that `uid` in any Space, default first |
| `slate://<space>/open/<path>` | the Page at that path (`%20` = space) |

MCP: `nb.resolve` = `resolve` → `{space, path}`; then use that `space:`.
Files: `uid` → Grep `^uid: <uid>$` in the Space's frontmatter; a Space other
than `chalk` → its folder from `~/.config/slate/config.toml` (`[[space]]`
`name`/`path`). Several matches → ask.

## slate panel runs

A prompt carrying `[slate panel run]` comes from slate's Agent panel:
nobody can reply in chat there, and only slate's MCP tools, Read, Grep and
Glob work. Every skill follows this in such a run:

- **Ask through a question round, never in chat.** Write the questions as
  a grill round (`conventions.md` → “Grill rounds”, with `page:` and
  `skill:`), then `nb.wait_answers(round)` until it's answered and carry on
  in the same session. A recommendation to confirm is a question with
  your recommendation as its `suggestion:`.
- **No shell**: no `ls`, `git` or scripts. List with Glob, search with
  Grep. Work that needs a shell (building, running tests) → say so and
  stop; it runs in a terminal.
- Started again by **Send answers**: re-read the newest round and go on.

## Step 3 — resolve the project

Every project write goes under `projects/<slug>/`. `start_run` gave a
`project` → that is the slug, with its `base_branch` and `flow` (one that is
`null`: the rule for an empty cell in `references/layout.md`), and `repo` is
its folder on this computer; skip the rest, and never change `_config.md` for
it: its paths may be another computer's. Else, resolution (full rules in
`references/layout.md`):

1. `_config.md`: match the current repo root (`git rev-parse
   --show-toplevel`, `~` expanded) against the table → slug, base branch,
   flow.
2. Else slug = repo directory basename, lowercased, non-alphanumerics → `-`.
3. Not in a repo, or ambiguous → ask once, append the row to `_config.md`.

Plan slug derivation: `references/layout.md` → “Plan slug rules”; confirm it
with the user once before creating anything. Folders are created lazily by
writing a page inside them.

## Step 4 — conventions you must load

- `references/layout.md` — Space tree, frontmatter, plan slugs, IDs,
  project resolution, inbox promotion, Ticket snapshot, the hard rule.
- `references/conventions.md` — Board signal (`status:` and `stage:`), tasks,
  grill round format and answer parsing, activity feed, `<!-- claude: … -->`
  Page instructions and `assets/` images.

## Board touchpoint (every workflow skill ends with this)

slate's Board shows **one card per Page**: plans, specs, tickets, grill
rounds and any Page with a frontmatter `status:`. Its column is the Page's
`status:`, so a skill moves work on the Board with `nb.status` on
the artifact itself, never by adding card lines. Task lines inside a Page
are plain checklists (they show as the card's progress).
