# Compatibility and config

Part of [the Space format](index.md).

## Compatibility

slate must open the sw Spaces that exist today (such as the agentic-workflow
folder) as they are. Their pages carry every attribute explicitly and put
attributes on each grill question. That format is valid here:

- Explicit `[project:]`, `[agent:]`, `[kind:]` and `[id:]` on a task are read
  as written. slate never removes an attribute because it matches the
  inferred value, and never adds one it could infer.
- `[id: …]` and any other unknown attribute are kept in place and exposed
  with the task.
- Grill questions with attributes (`[status: awaiting-you] [kind: grill]
  [id: Q1]` …) still parse as questions: their attributes are left out of the
  question text, are not tasks, and don't affect the answer state (the box
  does). The round is still one task from its frontmatter.
- Opening, reading or editing a Page never rewrites it: only the line (or
  frontmatter key) being changed is written, and nothing is normalised on
  the way.
- `Projects/<slug>/…` (capitalised) gives the project exactly like
  `projects/<slug>/…`.
- The lists of [reviewed Pages](reviewed.md) (since 0.3.2) are hidden files
  without `.md`, which a slate before them, and any other tool that skips
  hidden files, leaves alone: it goes by the reviews of its own computer.
- SilverBullet query pages (`Board.md`, `Today.md`) are ordinary Pages.

#### Example: compat-full-attribute-card

Page: `Projects/slate/plans/2026-12-24-v1/spec/SPEC-001-slate-v1.md` with
frontmatter `type: spec`

Input:

```markdown
* [x] Review spec [[Projects/slate/plans/2026-12-24-v1/spec/SPEC-001-slate-v1]] [status: awaiting-you] [project: slate] [agent: claude] [kind: spec] [id: SPEC-001]
```

Reads as:

```yaml
card:
  title: Review spec [[Projects/slate/plans/2026-12-24-v1/spec/SPEC-001-slate-v1]]
  done: true
  status: awaiting-you
  project: slate
  agent: claude
  kind: spec
  priority: null
  done_date: null
  attributes: { status: awaiting-you, project: slate, agent: claude, kind: spec, id: SPEC-001 }
```

#### Example: compat-full-attribute-tick

Today: 2026-12-24

Before:

```markdown
* [ ] Build TICK-001 [[Projects/slate/plans/2026-12-24-v1/tickets/TICK-001-scaffold-format-spaces]] [status: in-progress] [project: slate] [agent: claude] [kind: ticket] [id: TICK-001]
```

After:

```markdown
* [x] Build TICK-001 [[Projects/slate/plans/2026-12-24-v1/tickets/TICK-001-scaffold-format-spaces]] [status: in-progress] [project: slate] [agent: claude] [kind: ticket] [id: TICK-001] [done: 2026-12-24]
```

#### Example: compat-grill-question-attributes

Page: `Projects/slate/plans/2026-12-24-v1/grill/round-05.md`

Input:

```markdown
---
type: grill-round
project: slate
plan: 2026-12-24-v1
round: 5
status: answered
---
# Grill — round 5 (slate v1): multiple spaces

* [x] **Q1 — Spaces in a config file?** [status: awaiting-you] [project: slate] [agent: claude] [kind: grill] [id: Q1]
  * suggestion: yes
  * answer:
* [x] **Q2 — A spaces tool?** [status: awaiting-you] [project: slate] [agent: claude] [kind: grill] [id: Q2]
  * suggestion: yes
  * answer: yes, and links carry the space
```

Reads as:

```yaml
round:
  status: answered
  questions:
    - { id: Q1, text: "**Q1 — Spaces in a config file?**", state: accepted }
    - { id: Q2, text: "**Q2 — A spaces tool?**", state: answered, answer: "yes, and links carry the space" }
card:
  title: "round 5: 0 of 2 open"
  status: answered
  done: true
  done_date: null
cards: 1
```

## Spaces config

Not part of a Space, but written down here because the skills read it too.
The Space list lives in `~/.config/slate/config.toml` (the directory can be
overridden with the `SLATE_CONFIG_DIR` environment variable):

```toml
[[space]]
name = "chalk"
path = "~/chalk"
default = true

[[space]]
name = "work"
path = "~/git/work/notes"
mcp = "read-only"
```

- `name` follows the Space name rule above; names are unique.
- `path` may start with `~/` for the home directory.
- `[space.repos]` is where projects' repos are on this computer, by slug, when
  that isn't where `_config.md` says
  ([Where an agent run starts](plans.md#where-an-agent-run-starts)).
- Exactly one Space may set `default = true`; with none set, the first is the
  default.
- With no config file, or one with no `[[space]]`, slate behaves as if it
  held only `chalk` → `~/chalk` as the default.
- `mcp` is what `slate mcp` (Claude) may do in the Space: `"read-write"`
  (the default when left out) or `"read-only"`. In a read-only Space every
  MCP tool that writes (`write`, `edit`, `set_task`, `answer_grill`,
  `create_tickets`, `create_grill_round`, `create_from_template`, and `resolve` asked to add a UID) refuses with an
  error naming the Space and this setting; tools that only read still work.
  The app itself can always write. Any other value is a config error.

## What slate keeps outside a Space

Nothing slate writes for itself goes in a Space, but for the lists of
[reviewed Pages](reviewed.md), which its computers share. It keeps two folders, so
that a Caches clean-up (macOS may empty `~/Library/Caches` when the disk is
low) only ever costs what slate can build again:

| Folder | Holds | If it's deleted |
|---|---|---|
| `<cache root>/<space>/` | the search index (`search/`) and semantic vectors (`semantic/`) | rebuilt on the next search |
| `<cache root>/.models/` | the semantic search model | downloaded again when you turn semantic search on |
| `<cache root>/.presence/` | which Pages an MCP session wrote lately | written again by the next session |
| `<data root>/<space>/` | `trash/` (deleted Pages), `conflicts/` (the side of a conflict you dropped), `review.json` (what REVIEW last saw you review, the text of each Page and what you have reviewed only part of) and `computer-id` (this computer's name in the Space's lists of [reviewed Pages](reviewed.md)) | lost: keep it |
| `<data root>/runs/` | each plan's (or lone Page's) agent run log (`<uid>.jsonl`) | lost: keep it |
| `<data root>/.plugin/` | slate's copy of the sw plugin it ships (the skills OpenCode follows) | copied again from slate.app on the next start |

The cache root is `~/Library/Caches/slate` on macOS, `~/.cache/slate` on
Linux (`$XDG_CACHE_HOME/slate` when set) and `%LOCALAPPDATA%\slate` on
Windows; the data root is `~/Library/Application Support/slate`,
`~/.local/share/slate` (`$XDG_DATA_HOME/slate`) and `%APPDATA%\slate`.
`SLATE_CACHE_DIR` moves the cache root, `SLATE_DATA_DIR` the data root; the
app and `slate mcp` read the same variables, so they share both folders.

On start, the app and `slate mcp` move what an older slate kept in Caches
(`trash/`, `conflicts/`, `review.json`, `runs/`) to Application Support. A
file Application Support already has is never written over; the Caches copy
is then left where it is. Once moved, a later start finds nothing to do.
slate 0.2.0 wrote straight into the folder `$XDG_CACHE_HOME`,
`$XDG_DATA_HOME`, `%LOCALAPPDATA%` or `%APPDATA%` names, without its own
`slate` folder: the same files (and the models) are moved from there too.
