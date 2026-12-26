# The Space format

This document is the contract for the files in a slate **Space**. slate's
parser and writer (`slate-core`), the `slate mcp` tools and the sw skills'
file fallback all follow it. When they disagree, this document wins and the
code is fixed.

Vocabulary: **Space** (a folder of markdown files), **Page** (one `.md` file,
named by its Space-relative path without `.md`), **Page UID** (frontmatter
`uid:`), **task** (a task line with `[status: …]`, or any task line in a
Space's `todo.md`: see [Tasks](#tasks)), **card** (a whole Page on
the agent Board, its column from its frontmatter: see
[Cards](#cards)), **No project** (an Inbox Page no project holds yet), **todo** (a personal task: see [Todos](#todos-todomd)),
**Done date** (`[done: YYYY-MM-DD]`), **due date** (`[due: YYYY-MM-DD]`).

The format is a superset of the sw format the skills write today (full
explicit attributes on every task, attributes on every grill question).
Pages in that format parse and edit without being rewritten; see
[Compatibility](#compatibility).

## How examples are written

Every rule has at least one example under a heading of the form
`#### Example: <id>`. The id is stable: tests refer to it, so never rename one
(add a new example instead). Inside an example, each fenced block is labelled
by the line just before it:

- `Page:` (inline, not a block): the Page's Space-relative path, when the
  rule depends on it.
- `Today:` (inline): the date slate uses for the example, when it matters.
- `Input:` a whole Page, or the lines of one.
- `Reads as:` what slate reads from the input, as YAML. Only the fields the
  rule is about are listed.
- `Before:` / `After:` a Page before and after an edit. Lines not shown in
  `After:` as changed are byte-identical.

Tests use these blocks verbatim as fixtures and expected values.

## Pages and paths

- A Page is a UTF-8 markdown file ending in `.md` anywhere inside the Space
  folder. Its name is its path relative to the Space root, with `/`
  separators and without `.md`: `projects/aeris/plans/2026-01-14-auth/plan`.
- Paths never contain `..` and never leave the Space, not even through a
  symlink: slate neither reads nor writes a Page whose file (or, for a new
  Page, the folder it goes in) resolves outside the Space folder, and
  doesn't list such Pages. Symlinked folders aren't walked into.
- Hidden files and folders (names starting with `.`, such as `.git/`) are not
  Pages.
- slate keeps a file's line endings (`\n` or `\r\n`) and its trailing newline
  as it found them when it edits a line.

#### Example: page-name

Page: `projects/aeris/plans/2026-01-14-auth/spec/SPEC-001-auth.md`

Reads as:

```yaml
name: projects/aeris/plans/2026-01-14-auth/spec/SPEC-001-auth
```

## Frontmatter

A Page may start with YAML frontmatter: a first line of exactly `---`, YAML
lines, and a closing line of exactly `---`. Anything else at the top of the
file means the Page has no frontmatter.

slate reads every key and keeps every key. When slate changes a key it
rewrites only that key's line, keeps the other keys in their order, and adds
a new key as the last line of the frontmatter. It never reformats the
frontmatter as a whole.

#### Example: frontmatter-basic

Input:

```markdown
---
type: spec
project: aeris
plan: 2026-01-14-auth
id: SPEC-001
stage: draft
created: 2026-01-14
---
# SPEC-001 — Auth flow
```

Reads as:

```yaml
frontmatter:
  type: spec
  project: aeris
  plan: 2026-01-14-auth
  id: SPEC-001
  stage: draft
  created: 2026-01-14
```

#### Example: frontmatter-none

Input:

```markdown
# Scratch

No frontmatter here.
```

Reads as:

```yaml
frontmatter: {}
```

#### Example: frontmatter-not-at-top

The `---` block is not on the first line, so it is a thematic break and a
paragraph, not frontmatter.

Input:

```markdown

---
type: note
---
```

Reads as:

```yaml
frontmatter: {}
```

### Keys

| Key | On | Meaning |
|---|---|---|
| `type` | every artifact | what the Page is: `plan`, `grill-round`, `spec`, `ticket`, `review`, `retro`, `handoff`, `adr`, `note`, `testing`, `template`. Drives a task's inferred `kind`. |
| `project` | most | the project slug. Used for a task's project when the path doesn't give one. |
| `uid` | any Page | the **Page UID** (see [Page UIDs](#page-uids)). Added by slate. |
| `id` | spec, ticket | the artifact ID, e.g. `SPEC-001`, `TICK-003`. **Not** a Page UID. |
| `status` | grill-round, any card | its Board column, the same words on every Page type: `awaiting-you\|todo\|doing\|blocked\|done` (a grill round's `answered` reads as `done`). See [Status and stage](#status-and-stage). |
| `stage` | plan, spec, adr, inbox page | where it is in its lifecycle, shown as a pill and never its column: plan `draft\|grilling\|grilled\|specced\|moved`; spec `draft\|ready`; adr `proposed\|accepted\|superseded`; inbox `inbox\|needs-triage\|needs-info\|ready-for-plan\|ready-for-spec\|wontfix\|moved`. |
| `state` | older Pages | read for one release through [the old `state:` table](#old-state) and rewritten by `slate migrate-status`; slate never writes it. |
| `done` | grill-round, any card | the Done date, `YYYY-MM-DD`: set by slate with a round's `status: answered`, or when a card moves to Done. |
| `priority` | any card | `1`, `2` or `3`: the card's priority. |
| `round` | grill-round | the round number. |
| `plan` | grill-round, spec, ticket | the plan folder's slug. |
| `spec` | ticket | the parent spec's `id`. |
| `blocked_by` | ticket | list of ticket `id`s in the same plan, `[]` if none. |
| `branch` | ticket | the ticket's branch (`main` on trunk projects). |
| `jira` | ticket | a Jira subtask key. |
| `ticket`, `ticket_type`, `ticket_updated` | plan | Jira key, issue type and last pull time. |
| `source` | plan | absolute path of an external plan file. |
| `size` | plan | `small\|large`, set by the grill: a grilled `small` plan (one PR) goes straight to Build from its `## Decisions`, a `large` one to Write spec. Without it, a grilled plan is specced unless it has a `## Ticket` section. Either way the plan folder comes first: with tickets a grilled plan's next step is Build, with a spec and no tickets Make tickets; a spec whose plan has tickets has none. |
| `category` | inbox page | `bug\|enhancement\|note\|plan`. |
| `created`, `updated` | any | dates, `YYYY-MM-DD`. |
| `page_type` | template | the `type` of Pages made from this template. |

Any other key is allowed and kept.

#### Example: frontmatter-ticket

Input:

```markdown
---
type: ticket
project: slate
plan: 2026-12-24-v1
id: TICK-002
spec: SPEC-001
blocked_by: [TICK-001]
branch: main
status: todo
created: 2026-12-24
---
# TICK-002: Pages
```

Reads as:

```yaml
frontmatter:
  type: ticket
  project: slate
  plan: 2026-12-24-v1
  id: TICK-002
  spec: SPEC-001
  blocked_by: [TICK-001]
  branch: main
  status: todo
  created: 2026-12-24
```

#### Example: frontmatter-set-key

Changing one key rewrites that line only; a new key goes last.

Before:

```markdown
---
type: grill-round
project: aeris
round: 1
status: awaiting-you
---
# Grill — round 1
```

After (set `status: answered`, add `done: 2026-01-15`):

```markdown
---
type: grill-round
project: aeris
round: 1
status: answered
done: 2026-01-15
---
# Grill — round 1
```

## Page UIDs

A Page UID is a short random ID in frontmatter `uid:` that `slate://` links
resolve to, so a link keeps working when the Page is renamed or moved.

- It is 8 characters from `0-9a-z`, unique within the Space.
- slate adds it the **first time a link to the Page is copied** (in the app or
  through MCP), never before, so Pages nobody links stay untouched. If the
  Page has no frontmatter, slate adds a frontmatter block holding only `uid:`.
- Once set it never changes. Moving or renaming the Page keeps it.
  Rewriting a whole Page (MCP `write`) keeps it too: if the new text has no
  `uid:`, slate adds the Page's uid back (as the last frontmatter key, or in
  a new frontmatter block); new text with a different `uid:` is refused. An
  exact-replace edit (MCP `edit`) that changes or removes the `uid:` line is
  refused.
- `uid:` and `id:` are different things: `id: SPEC-001` names the artifact
  and is only unique inside a plan; `uid:` names the file across the Space.
  Never use one for the other.
- If two Pages share a `uid` (a copied file), links to it are ambiguous and
  resolving one is an error that names both Pages. slate does not fix it by
  itself.

#### Example: uid-added-to-frontmatter

Before:

```markdown
---
type: spec
project: aeris
id: SPEC-001
---
# SPEC-001 — Auth flow
```

After (first "Copy link"; the uid is random):

```markdown
---
type: spec
project: aeris
id: SPEC-001
uid: k3f9x2qa
---
# SPEC-001 — Auth flow
```

#### Example: uid-added-without-frontmatter

Before:

```markdown
# Scratch
```

After:

```markdown
---
uid: 7m2p0zcd
---
# Scratch
```

## Tasks

A **task** is a task line that carries a `[status: …]` attribute, or any
task line in a Space's `todo.md` (see [Todos](#todos-todomd)). It is what
Today, the Board's Personal view and the `tasks` tool show; the Board's
Agent view shows whole Pages instead, as cards (see [Cards](#cards)). In
the file a task keeps its `[status: …]` words (`in-progress`, …); slate
shows them with the Board's words (Doing).

### Task lines

A task line is a list item whose text starts with a checkbox: a bullet `*`,
`-` or `+`, a space, `[ ]` (open) or `[x]`/`[X]` (ticked), a space, then the
text. It may be indented. Task lines inside fenced code blocks are not tasks.

### Attributes

An attribute is `[key: value]` anywhere in the task text: `key` is lowercase
letters, digits and `_`; `value` is everything up to the next `]`, trimmed.
`[[wiki links]]` are not attributes. The task's **title** is the task text
with its attributes removed and runs of spaces collapsed.

A task line without `status` is a plain checklist line, not a task (except
in the Space's `todo.md`).

#### Example: card-minimal

Page: `projects/aeris/plans/2026-01-14-auth/spec/SPEC-001-auth.md` with
frontmatter `type: spec`

Input:

```markdown
* [ ] Review spec [status: awaiting-you]
```

Reads as:

```yaml
card:
  title: Review spec
  done: false
  status: awaiting-you
  project: aeris   # from the path
  kind: spec       # from type: spec
  agent: claude    # default
  priority: null
  done_date: null
```

#### Example: card-not-a-card

No `status`, so it is a plain checklist line and no task.

Input:

```markdown
* [ ] Buy milk
- [x] Call the bank [project: home]
```

Reads as:

```yaml
cards: []
```

#### Example: card-title-and-links

Page: `Inbox/auth flow.md` with frontmatter `type: plan`

Input:

```markdown
- [ ] Approve [[projects/aeris/plans/2026-01-14-auth/plan]] before Friday [status: awaiting-you] [project: aeris]
```

Reads as:

```yaml
card:
  title: Approve [[projects/aeris/plans/2026-01-14-auth/plan]] before Friday
  status: awaiting-you
  project: aeris
  kind: plan
  agent: claude
```

#### Example: card-indented-and-in-code

Only the indented task outside the code block is a task.

Page: `projects/aeris/notes/today.md` with no frontmatter

Input:

````markdown
* Errands
  * [ ] Renew the cert [status: blocked]

```markdown
* [ ] Example card in a code block [status: awaiting-you]
```
````

Reads as:

```yaml
cards:
  - title: Renew the cert
    status: blocked
    project: aeris
    kind: null
    agent: claude
```

### status

`status` is one of:

- `awaiting-you`: the user must act.
- `in-progress`: an agent is working on it (the Board's Doing column; a card says `doing`).
- `blocked`: waiting on something outside.
- `todo`: a personal todo, the user's own task rather than an agent's (see
  [Todos](#todos-todomd)).

A task is **done** when its box is ticked. Ticking keeps `status` as it was;
the box, not the status, says whether a task is done. Any other `status`
value is kept in the file and the task is shown with that value as written.

#### Example: card-status-values

Page: `projects/aeris/plans/2026-01-14-auth/tickets/TICK-001-schema.md` with
frontmatter `type: ticket`

Input:

```markdown
* [ ] Answer the open question [status: awaiting-you]
* [ ] Build TICK-001 [status: in-progress]
* [ ] Wait for the API key [status: blocked]
* [x] Review TICK-001 [status: awaiting-you] [done: 2026-01-16]
```

Reads as:

```yaml
cards:
  - { title: Answer the open question, status: awaiting-you, done: false }
  - { title: Build TICK-001, status: in-progress, done: false }
  - { title: Wait for the API key, status: blocked, done: false }
  - { title: Review TICK-001, status: awaiting-you, done: true, done_date: 2026-01-16 }
```

### project (inferred from the path)

When the task has no `[project: …]`, its project is `<slug>` if the Page's
path starts with `projects/<slug>/` or `Projects/<slug>/`. Otherwise it is
the Page's frontmatter `project:`, and otherwise there is none.

#### Example: card-project-from-lowercase-path

Page: `projects/aeris/plans/2026-01-14-auth/plan.md` with frontmatter
`type: plan`

Input:

```markdown
* [ ] Grill the auth flow [status: awaiting-you]
```

Reads as:

```yaml
card: { project: aeris }
```

#### Example: card-project-from-capitalised-path

Page: `Projects/slate/plans/2026-12-24-v1/plan.md` with frontmatter
`type: plan`

Input:

```markdown
* [ ] Grill slate v1 [status: awaiting-you]
```

Reads as:

```yaml
card: { project: slate }
```

#### Example: card-project-from-frontmatter

Page: `Inbox/slate insights.md` with frontmatter `type: note`,
`project: slate`

Input:

```markdown
* [ ] Triage slate insights [status: awaiting-you]
```

Reads as:

```yaml
card: { project: slate }
```

#### Example: card-project-none

Page: `Inbox/groceries.md` with no frontmatter

Input:

```markdown
* [ ] Decide on a shop [status: awaiting-you]
```

Reads as:

```yaml
card: { project: null }
```

### kind (inferred from the Page's type)

When the task has no `[kind: …]`, its kind comes from the Page's frontmatter
`type:`: `grill-round` → `grill`; any other type is used as the kind as it is
(`plan` → `plan`, `spec` → `spec`, `ticket` → `ticket`, `review`, `retro`,
`handoff`, `note`, …). A Page without `type:` gives no kind.

#### Example: card-kind-from-type

Page: `projects/aeris/plans/2026-01-14-auth/reviews/2026-01-20-schema.md`
with frontmatter `type: review`

Input:

```markdown
* [ ] Read the review [status: awaiting-you]
```

Reads as:

```yaml
card: { kind: review }
```

#### Example: card-kind-from-grill-round-type

The round task (see [Grill rounds](#grill-rounds)) and any other task on a
grill round Page get `kind: grill`.

Page: `projects/aeris/plans/2026-01-14-auth/grill/round-01.md` with
frontmatter `type: grill-round`

Reads as:

```yaml
kind: grill
```

### agent

When the task has no `[agent: …]`, its agent is `claude`.

#### Example: card-agent-default

Page: `projects/aeris/plans/2026-01-14-auth/plan.md` with frontmatter
`type: plan`

Input:

```markdown
* [ ] Draft the spec [status: in-progress]
* [ ] Pair on the migration [status: in-progress] [agent: scott]
```

Reads as:

```yaml
cards:
  - { title: Draft the spec, agent: claude }
  - { title: Pair on the migration, agent: scott }
```

### Explicit attributes win

An explicit `[project: …]`, `[kind: …]` or `[agent: …]` always wins over the
inferred value, even when they differ.

#### Example: card-explicit-wins

Page: `projects/aeris/plans/2026-01-14-auth/plan.md` with frontmatter
`type: plan`

Input:

```markdown
* [ ] Ask infra about the jump host [status: blocked] [project: infra] [kind: jira] [agent: scott]
```

Reads as:

```yaml
card:
  project: infra
  kind: jira
  agent: scott
```

### priority

`[priority: 1|2|3]` is optional: `1` = top, `2` = normal, `3` = low. A task
without one has no priority and sorts after every task that has one. Any
other value is kept in the file and read as no priority.

#### Example: card-priority

Page: `projects/aeris/plans/2026-01-14-auth/plan.md` with frontmatter
`type: plan`

Input:

```markdown
* [ ] Fix the login loop [status: awaiting-you] [priority: 1]
* [ ] Rename the env vars [status: awaiting-you] [priority: 3]
* [ ] Write the changelog [status: awaiting-you]
* [ ] Tidy the README [status: awaiting-you] [priority: high]
```

Reads as (Awaiting-you order):

```yaml
cards:
  - { title: Fix the login loop, priority: 1 }
  - { title: Rename the env vars, priority: 3 }
  - { title: Write the changelog, priority: null }
  - { title: Tidy the README, priority: null }
```

### Todos (`todo.md`)

A Space's **todo list** is the Page `todo.md` at its root. Every task line
in it (outside code blocks, at any indent) is a task, with `[status: …]` or
without:

- With no `status`, it reads as `todo`.
- Its **group** is the text of the nearest heading above it (any level,
  `#` marks and spaces trimmed), or none before the first heading.
- Explicit attributes still win: `[status: in-progress]` on a todo is a
  todo being done; project, kind and agent are inferred as for any task.
- A `todo.md` in a folder is an ordinary Page.

A task is **personal** (a todo) when it is on `todo.md` or has
`status: todo`, wherever it is; every other task is an **agent** task. The
Board's Personal view shows personal tasks, one per line (To do, Doing,
Done); its Agent view shows cards (see [Cards](#cards)), and
its All view both.

#### Example: todo-list

Page: `todo.md` with no frontmatter

Input:

```markdown
# Todo

* [ ] Book dentist

## Home
- [ ] Fix the gate [priority: 1]
  - [x] Buy milk [done: 2026-01-15]
- [ ] Paint the shed [status: in-progress]

## Work
* [ ] Draft slate modes plan [project: slate]
```

Reads as:

```yaml
cards:
  - { title: Book dentist, status: todo, group: Todo, personal: true }
  - { title: Fix the gate, status: todo, group: Home, priority: 1, personal: true }
  - { title: Buy milk, status: todo, group: Home, done: true, done_date: 2026-01-15, personal: true }
  - { title: Paint the shed, status: in-progress, group: Home, personal: true }
  - { title: Draft slate modes plan, status: todo, group: Work, project: slate, personal: true }
```

#### Example: todo-status-elsewhere

`status: todo` makes a task personal on any Page.

Page: `projects/aeris/plans/2026-01-14-auth/plan.md` with frontmatter
`type: plan`

Input:

```markdown
* [ ] Ask Sam about the jump host [status: todo]
* [ ] Grill the auth flow [status: awaiting-you]
```

Reads as:

```yaml
cards:
  - { title: Ask Sam about the jump host, status: todo, group: null, personal: true }
  - { title: Grill the auth flow, status: awaiting-you, group: null, personal: false }
```

#### Example: todo-list-only-at-root

Page: `notes/todo.md` with no frontmatter

Input:

```markdown
* [ ] Buy milk
```

Reads as:

```yaml
cards: []
```

#### Example: todo-today

A todo with no due date, or one due today or earlier, is on **today's**
list; one due later is **upcoming** (soonest first). **Done today** is the
todos ticked with today's Done date.

Page: `todo.md`, Today: 2026-01-16

Input:

```markdown
* [ ] Book dentist
* [ ] Renew passport [due: 2026-01-16]
* [ ] Plan the trip [due: 2026-01-20]
* [ ] Call the bank [due: 2026-01-14]
* [ ] Water the plants [due: 2026-01-17]
* [x] Buy milk [done: 2026-01-16]
* [x] Old thing [done: 2026-01-15]
```

Reads as:

```yaml
todos:
  today: [Book dentist, Renew passport, Call the bank]
  upcoming: [Water the plants, Plan the trip]
  done_today: [Buy milk]
```

### Done dates

Ticking a task (in slate, through MCP or by a skill) adds `[done: YYYY-MM-DD]`
with today's date at the end of the line. Unticking removes it. Ticking a
task that is already ticked changes nothing (it keeps its Done date, or
lack of one). A ticked task
without a Done date (ticked before Done dates existed) still counts as done
but only shows under the Done column's **All** filter; **This week** means
since Monday of the current week, **Last week** the seven days before that.

#### Example: done-tick-adds-date

Today: 2026-01-16

Before:

```markdown
* [ ] Review TICK-001 [status: awaiting-you] [priority: 2]
```

After:

```markdown
* [x] Review TICK-001 [status: awaiting-you] [priority: 2] [done: 2026-01-16]
```

#### Example: done-untick-removes-date

Before:

```markdown
* [x] Review TICK-001 [status: awaiting-you] [done: 2026-01-16]
```

After:

```markdown
* [ ] Review TICK-001 [status: awaiting-you]
```

#### Example: done-undated

Today: 2026-01-16 (a Friday; this week starts Monday 2026-01-12)

Input:

```markdown
* [x] Old card [status: awaiting-you]
* [x] Done this week [status: in-progress] [done: 2026-01-12]
* [x] Done last week [status: in-progress] [done: 2026-01-09]
```

Reads as:

```yaml
done_filters:
  this_week: [Done this week]
  last_week: [Done last week]
  all: [Old card, Done this week, Done last week]
```

### Due dates

`[due: YYYY-MM-DD]` is the day a task is for. Pushing a todo to tomorrow
(`>` in TODAY) sets `due` to the day after today: the value is replaced in
place, or the attribute appended, as any task edit. A `due` that isn't a
date is kept in the file and read as none.

#### Example: due-push-adds

Today: 2026-01-16

Before:

```markdown
* [ ] Book dentist
```

After:

```markdown
* [ ] Book dentist [due: 2026-01-17]
```

#### Example: due-push-replaces

Today: 2026-01-16

Before:

```markdown
* [ ] Call the bank [due: 2026-01-14] [priority: 2]
```

After:

```markdown
* [ ] Call the bank [due: 2026-01-17] [priority: 2]
```

### Editing a task

slate changes a task by rewriting **only that line**. Setting an attribute
that exists replaces its value in place; setting one that doesn't appends it
at the end of the line; attribute order and every other byte of the line
stay as they were. The rest of the Page is byte-identical. An edit fails
(and changes nothing) if the line is no longer what slate read.

#### Example: card-edit-status

Before:

```markdown
# Ticket

* [ ] Build TICK-003 [[projects/aeris/plans/x/tickets/TICK-003]] [status: in-progress] [project: aeris] [id: TICK-003]
* [ ] Another card [status: awaiting-you]
```

After (set status of the first task to `blocked`):

```markdown
# Ticket

* [ ] Build TICK-003 [[projects/aeris/plans/x/tickets/TICK-003]] [status: blocked] [project: aeris] [id: TICK-003]
* [ ] Another card [status: awaiting-you]
```

#### Example: card-edit-priority-added

Before:

```markdown
* [ ] Fix the login loop [status: awaiting-you]
```

After (set priority `1`):

```markdown
* [ ] Fix the login loop [status: awaiting-you] [priority: 1]
```

### Adding a todo

Adding a todo appends `* [ ] <title>` (no attributes) as the last line of
the Space's `todo.md`, making the Page if it isn't there. The title is one
line of text.

#### Example: todo-add

Before:

```markdown
# Todo

* [ ] Book dentist
```

After (add `Call the bank`):

```markdown
# Todo

* [ ] Book dentist
* [ ] Call the bank
```

### Deleting a todo

Deleting a todo (`d` in TODAY's sidebar) removes **only its line** from its
Page, with the line's ending; the rest of the Page is byte-identical. It
fails, changing nothing, if the line changed since it was read. Only todos
(personal tasks) are deleted this way.

#### Example: todo-delete

Before:

```markdown
# Todo

* [ ] Book dentist
* [ ] Call the bank
```

After (delete `Book dentist`):

```markdown
# Todo

* [ ] Call the bank
```

### Making a plan from a todo

**Make plan** on a todo creates a Page from the Plan template (see
[Templates](#templates)) in the Inbox, titled with the todo's title and
given its project. Then it rewrites only the todo's line: the task text
becomes a wiki link to the new plan, the attributes stay as they were, and
the todo is ticked with today's Done date. It fails, changing nothing, if
the line changed since it was read or the plan's Page already exists.

#### Example: todo-make-plan

Page: `todo.md`, Today: 2026-01-16, in a Space with no `Inbox/` folder

Before:

```markdown
# Todo

* [ ] Draft slate modes plan [project: slate]
* [ ] Book dentist
```

After:

```markdown
# Todo

* [x] [[inbox/Draft slate modes plan]] [project: slate] [done: 2026-01-16]
* [ ] Book dentist
```

The plan is `inbox/Draft slate modes plan.md`, the built-in Plan with
title `Draft slate modes plan` and project `slate`.

### Quick capture

Quick capture (⌘⇧Space) takes one line of text into the default Space as
a **todo** or a **note**:

- A todo is [added](#adding-a-todo) to `todo.md`, as the Board's `a` adds one.
- A note is a new Page in the Inbox (`inbox/`, or `Inbox/` when only that
  exists): frontmatter `type: note`, `stage: needs-triage`,
  `category: note` and `created: <today>`, then the text as its `# `
  heading. Its name is the text as a slug (lower case, runs of anything
  but `a`-`z` and `0`-`9` one `-`), cut at a `-` to at most 48
  characters; `note` when nothing is left. A Page already there is never
  written over: the name takes `-2`, `-3`, … instead.

#### Example: capture-note

Page: `inbox/plan-a-csv-import-for-the-budget-app.md`, Today: 2026-12-24, in a Space with no Inbox folder yet

After (capture `Plan a CSV import for the budget app`):

```markdown
---
type: note
stage: needs-triage
category: note
created: 2026-12-24
---
# Plan a CSV import for the budget app
```

#### Example: capture-note-name-taken

Page: `Inbox/book-dentist-2.md`, in a Space with an `Inbox/` folder that
holds `book-dentist.md`

After (capture `Book dentist!`):

```markdown
---
type: note
stage: needs-triage
category: note
created: 2026-12-24
---
# Book dentist!
```

## Grill rounds

A grill round is a Page with frontmatter `type: grill-round`, one file per
set of questions, at `…/plans/<plan-slug>/grill/round-NN.md`. A skill's
questions about a Page outside any plan (triage on an Inbox item) go next
to that Page, at `<folder>/grill/<page name>/round-NN.md`: the questions
about `inbox/2026-12-25-idea.md` are
`inbox/grill/2026-12-25-idea/round-01.md`. Triage skips `inbox/grill/`.

- Frontmatter: `type: grill-round`, `project`, `plan`, `round`, and `status:
  awaiting-you|answered`. `done:` is added by slate with `status: answered`.
- A round asked by a skill other than grill, or outside a plan, also says
  `page: <Space path>` (the Page the skill works on) and `skill: <sw
  command>` (`triage`, `spec`, `build`, …). **Send answers** runs `/sw:<skill>
  "<page>"` in that Page's agent session (see [A plan's agent
  session](#a-plans-agent-session)), from where that Page runs. Without
  them it runs the grill on the round's plan; a round with neither a plan
  nor `page:` has nothing to continue.
- **Questions** are the top-level task lines (no indentation). They carry
  **no attributes**. The question text is the task text, usually
  `**Qn — …?**`.
- Under each question, nested bullets: `suggestion: …` and `answer: …`. Other
  nested bullets (`options:`, `why:`, `example uses:`, `resolved:`, …) are
  notes shown with the question and kept as they are.
- The answer is the text after `answer:` on that line, plus any lines
  indented deeper than the `answer:` bullet that follow it.
- A nested `rephrase: please` bullet asks Claude to reword the question
  (see [Asking for a rephrase](#asking-for-a-rephrase)). It isn't a note.

### The round is one task

A grill round shows as **one task**, not one per question:

- status: frontmatter `status:`; `answered` means the task is done, with
  frontmatter `done:` as its Done date (none → All only). A round without
  `status:` reads as `answered` when it has questions and every one is
  ticked, otherwise `awaiting-you` (a round with no questions yet included). The status is taken as written even when it disagrees
  with the boxes.
- title: the round's number and its open count, `round <N>: <open> of
  <total> open`, with `N` from the file name `round-NN.md` (leading zeros
  dropped). A round whose file isn't named `round-<digits>.md` uses its
  first `# ` heading instead of `round <N>`, or without one the Page's name.
- project, kind, agent: as for any task (path or frontmatter `project:`,
  `kind: grill`, `agent: claude`).

Question lines are never tasks themselves, even if they carry `[status: …]`
(see [Compatibility](#compatibility)).

### Answer protocol

| Box | `answer:` | Means |
|---|---|---|
| unchecked | anything | open |
| checked | empty | the suggestion is accepted |
| checked | filled | the user's own answer |

When every question is ticked, the round's frontmatter becomes `status:
answered` (and slate adds `done:`). Accepting ticks the question; answering
fills the `answer:` line, then ticks it. A question without an `answer:`
bullet gets one, added as the last nested bullet, when an answer is written.
A written answer replaces any earlier `answer:` text and its continuation
lines; further lines of a multi-line answer are indented two spaces deeper
than the `answer:` bullet. Only open questions can be answered, and a
question without a `suggestion:`, or with a blank one, can't be accepted,
only answered.

#### Example: grill-round

Page: `projects/aeris/plans/2026-01-14-auth/grill/round-01.md`

Input:

```markdown
---
type: grill-round
project: aeris
plan: 2026-01-14-auth
round: 1
status: awaiting-you
---
# Grill — round 1 (auth flow)

Answer here: tick to accept the suggestion, or type your own on the
`answer:` line first, then tick.

* [x] **Q1 — Which database?**
  * suggestion: SQLite — zero ops, fits the single-node scope
  * answer:
* [x] **Q2 — Sessions: stateless JWT or server-side?**
  * options: JWT · server-side
  * suggestion: server-side sessions — revocation is a requirement
  * answer: server-side, but keep a JWT for the mobile app
* [ ] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer:
```

Reads as:

```yaml
round:
  status: awaiting-you
  questions:
    - { id: Q1, text: "**Q1 — Which database?**", state: accepted, suggestion: "SQLite — zero ops, fits the single-node scope", answer: "" }
    - { id: Q2, text: "**Q2 — Sessions: stateless JWT or server-side?**", state: answered, suggestion: "server-side sessions — revocation is a requirement", answer: "server-side, but keep a JWT for the mobile app", notes: ["options: JWT · server-side"] }
    - { id: Q3, text: "**Q3 — Password rules?**", state: open, suggestion: "NIST 800-63B: length over complexity", answer: "" }
card:
  title: "round 1: 1 of 3 open"
  status: awaiting-you
  done: false
  project: aeris
  kind: grill
  agent: claude
cards: 1   # the round only; questions are not Cards
```

The question `id` is the `Qn` at the start of the bold text when there is
one, otherwise the question's 1-based position (`Q1`, `Q2`, …).

#### Example: grill-round-title-from-heading

A round whose file isn't named `round-NN.md` is titled by its heading.

Page: `projects/aeris/plans/2026-01-14-auth/grill/schema-questions.md`

Input:

```markdown
---
type: grill-round
status: awaiting-you
---
# Schema questions

* [ ] **Q1 — Which database?**
  * suggestion: SQLite
  * answer:
```

Reads as:

```yaml
card:
  title: "Schema questions: 1 of 1 open"
```

#### Example: grill-accept

Before:

```markdown
* [ ] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer:
```

After (accept):

```markdown
* [x] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer:
```

#### Example: grill-answer

Before:

```markdown
* [ ] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer:
```

After (answer "12 characters minimum, no other rules"):

```markdown
* [x] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer: 12 characters minimum, no other rules
```

#### Example: grill-round-answered

Today: 2026-01-15

When the last open question is ticked, the frontmatter changes too.

Before:

```markdown
---
type: grill-round
project: aeris
plan: 2026-01-14-auth
round: 1
status: awaiting-you
---
# Grill — round 1 (auth flow)

* [x] **Q1 — Which database?**
  * suggestion: SQLite
  * answer:
* [ ] **Q2 — Password rules?**
  * suggestion: NIST 800-63B
  * answer:
```

After (accept Q2):

```markdown
---
type: grill-round
project: aeris
plan: 2026-01-14-auth
round: 1
status: answered
done: 2026-01-15
---
# Grill — round 1 (auth flow)

* [x] **Q1 — Which database?**
  * suggestion: SQLite
  * answer:
* [x] **Q2 — Password rules?**
  * suggestion: NIST 800-63B
  * answer:
```

#### Example: grill-multiline-answer

Input:

```markdown
* [x] **Q1 — Which database?**
  * suggestion: SQLite
  * answer: Postgres, because:
    the reporting team already runs it
    and backups are solved
```

Reads as:

```yaml
question:
  state: answered
  answer: "Postgres, because:\nthe reporting team already runs it\nand backups are solved"
```

### Reopening a question

A ticked question can be reopened: its box is unticked and its `answer:`
text is cleared (the bullet stays, empty, and continuation lines go), so an
Accept after a reopen records the suggestion, never the old answer. slate's
UI keeps the cleared text as the question's draft, to edit and answer
again. Only the box and the `answer:` line change, plus the frontmatter when
the round was answered: `status:` goes back to `awaiting-you` and `done:` is
removed. Only ticked questions can be reopened.

#### Example: grill-reopen

Before:

```markdown
---
type: grill-round
project: aeris
plan: 2026-01-14-auth
round: 1
status: answered
done: 2026-01-15
---
# Grill — round 1 (auth flow)

* [x] **Q1 — Which database?**
  * suggestion: SQLite
  * answer:
* [x] **Q2 — Password rules?**
  * suggestion: NIST 800-63B
  * answer: 12 characters minimum
```

After (reopen Q2):

```markdown
---
type: grill-round
project: aeris
plan: 2026-01-14-auth
round: 1
status: awaiting-you
---
# Grill — round 1 (auth flow)

* [x] **Q1 — Which database?**
  * suggestion: SQLite
  * answer:
* [ ] **Q2 — Password rules?**
  * suggestion: NIST 800-63B
  * answer:
```

### Asking for a rephrase

The user can ask Claude to reword an open question: slate adds a nested
`rephrase: please` bullet (with the same bullet and indentation as the
question's other nested bullets) as its last nested line. The box is never
ticked, so the question stays open. When Claude next reads the round it
rewrites the question (its text, suggestion or notes) and removes the
`rephrase:` line; until then the question reads as `rephrase: true`. Asking
again while the line is there changes nothing. Only open questions can ask
for a rephrase.

#### Example: grill-rephrase

Before:

```markdown
* [ ] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer:
```

After (rephrase Q3):

```markdown
* [ ] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer:
  * rephrase: please
```

Reads as:

```yaml
question:
  state: open
  rephrase: true
  notes: []
```

## Plans

A **plan** is a folder holding a `plan.md`, anywhere in the Space (the
Space's root too). PLAN mode's sidebar lists them; the Board adds Page
cards to the Inbox.

- The plan's **title** is `plan.md`'s first `# ` heading, else the folder's
  name; its **state** (the word shown beside it) is `plan.md`'s stage,
  else its `status:` (see [Status and stage](#status-and-stage)), else none.
- A Page belongs to the deepest plan folder above it (a plan inside another
  plan's folder takes its own Pages). Inside a plan:
  - a **grill round** is a Page with `type: grill-round` (see
    [Grill rounds](#grill-rounds)), with its open and total questions;
  - a **ticket** is a Page with `type: ticket`, or with no `type` in a
    `tickets/` folder. Its **id** is its frontmatter `id:`, else the
    `TICK-<digits>` its file name starts with, else its file name; its
    state is its stage, else its `status:`;
  - a **spec** is a Page with `type: spec`, or with no `type` in a `spec/`
    folder;
  - other Pages are none of these and aren't listed.
- Rounds, tickets and specs are in path order. Plans are sorted by the
  folder they are in, then newest first by their own folder's name (which
  usually starts with a date).

#### Example: plans-discovery

Page `Projects/slate/plans/2026-12-24-v1/plan.md`:

```markdown
---
type: plan
status: doing
---
# slate v1
```

Page `Projects/slate/plans/2026-12-24-v1/tickets/TICK-002-pages.md`:

```markdown
---
type: ticket
status: todo
---
# TICK-002: Pages
```

Page `Projects/slate/plans/2026-12-24-v1/tickets/notes.md`:

```markdown
# Ticket notes
```

Page `Projects/slate/plans/2026-12-24-v1/spec/SPEC-001.md`:

```markdown
# SPEC-001 — slate v1
```

Page `Projects/slate/plans/2026-12-24-v1/grill/round-01.md`:

```markdown
---
type: grill-round
status: awaiting-you
---
# Grill — round 1

* [x] **Q1 — A?**
  * answer:
* [ ] **Q2 — B?**
  * answer:
```

Page `Projects/slate/plans/2026-12-10-sw-plugin/plan.md`:

```markdown
---
type: plan
---
```

Page `notes/plan-ideas.md`:

```markdown
# Not a plan: its folder holds no plan.md
```

Reads as:

```yaml
plans:
  - folder: Projects/slate/plans/2026-12-24-v1
    title: slate v1
    state: doing
    specs: [SPEC-001 — slate v1]
    rounds: [{ path: Projects/slate/plans/2026-12-24-v1/grill/round-01.md, open: 1, total: 2 }]
    tickets:
      - { id: TICK-002, title: "TICK-002: Pages", state: todo }
      - { id: notes, title: Ticket notes, state: null }
  - folder: Projects/slate/plans/2026-12-10-sw-plugin
    title: 2026-12-10-sw-plugin
    state: null
```

### Pages with no project and moving a plan

A Page under the Inbox (`inbox/` or `Inbox/`) has **No project**: an Inbox
plan or note no project holds yet (PLAN's sidebar lists them above the
projects; the Inbox's `cards.md` isn't one). A plan folder in the Inbox (a
folder holding a `plan.md`) is its `plan.md` alone. Its kind is `plan` for
a `plan.md` or `type: plan`, else `note`.

A **project** is a folder directly in `projects/` (or `Projects/` when only
that exists). Moving a plan to project `<p>` (slate's `f`) moves it to
`projects/<p>/plans/<name>/`, making the project's folder if it is new:

- a plan folder moves whole (every Page in it, at the same place inside,
  its `assets/` and any other file too); a one-Page plan becomes that
  folder's `plan.md`, taking the images it links in its folder's `assets/`;
- `<name>` is the folder's (or Page's) name as a slug (lower case, runs of
  anything but `a`-`z` and `0`-`9` one `-`), led by the Page's `created:`
  date (else today) unless it starts with a `YYYY-MM-DD-` date;
- `plan.md` gets frontmatter `project: <p>`;
- Pages keep their text, so their `uid:`s, `slate://` links and the plan's
  relative links still work, and pins follow; a target that is there
  already, or a project name that isn't one folder name (not starting with
  a dot), is refused and nothing moves; a move that fails part-way is
  undone.

`inbox/csv-import.md` (with `created: 2026-12-20`) filed to `budget-app`
is `projects/budget-app/plans/2026-12-20-csv-import/plan.md`.

### Adding a task from the Board

Adding a task to the Inbox (slate's `add_task`) appends `* [ ]
<title> [status: awaiting-you]` (the title one line of text) as the last
line of the Page `cards.md` in the Space's Inbox (`inbox/`, or `Inbox/`
when only that exists: see [Templates](#templates)), made if it isn't
there. Its line endings are kept, and a Page without a final newline gets
one before the task. (The Board's `a` adds a card in the Agent view,
see [Adding a card from the Board](#adding-a-card-from-the-board),
and a todo in the Personal view, see [Adding a todo](#adding-a-todo).)

#### Example: board-add-card

Page: `Inbox/cards.md`, in a Space with an `Inbox/` folder and no `inbox/`

Before:

```markdown
# Cards

* [ ] Pick a Card id format [status: awaiting-you]
```

After (add `Review TICK-008`):

```markdown
# Cards

* [ ] Pick a Card id format [status: awaiting-you]
* [ ] Review TICK-008 [status: awaiting-you]
```

#### Example: board-add-card-new-page

Page: `inbox/cards.md`, in a Space with no Inbox folder yet

After (add `Review TICK-008`):

```markdown
* [ ] Review TICK-008 [status: awaiting-you]
```

### Adding a ticket to a plan

`a` in PLAN's sidebar adds a ticket to the plan of the row it is on: a Page
from the Ticket template (see [Templates](#templates)) at
`<plan>/tickets/TICK-<NNN>-<slug>.md`.

- `NNN` is one more than the highest `TICK-<digits>` id among the plan's
  tickets (`001` when it has none), at least three digits.
- `<slug>` is the title in lower case, every run of characters other than
  `a`-`z` and `0`-`9` turned into one `-`, with no `-` at either end.
- The template gets `{{id}}` (`TICK-NNN`), `{{plan}}` (the plan folder's
  name) and the plan's frontmatter `project:` as `{{project}}`.

#### Example: plan-add-ticket

Today: 2026-01-16

Page `plans/2026-01-14-auth/plan.md`:

```markdown
---
type: plan
project: aeris
---
# Auth
```

Page `plans/2026-01-14-auth/tickets/TICK-007-schema.md`:

```markdown
---
type: ticket
status: done
---
# TICK-007: Schema
```

After (add `Login form & errors`), `plans/2026-01-14-auth/tickets/TICK-008-login-form-errors.md`:

```markdown
---
type: ticket
project: aeris
plan: 2026-01-14-auth
id: TICK-008
spec: {{spec}}
blocked_by: []
branch: {{branch}}
status: todo
created: 2026-01-16
---
# TICK-008: Login form & errors

* [ ] Build TICK-008 [status: awaiting-you]

**What to build:**

**Blocked by:** none

**Branch:** `{{branch}}`

## Acceptance criteria
```

### Adding a grill round to a plan

`g` in PLAN's sidebar adds the plan's next grill round: a Page from the
Grill round template at `<plan>/grill/round-<NN>.md`, `NN` one more than the
highest `round-<digits>.md` in the plan's `grill/` folder (`01` when there
is none), at least two digits. It is titled with the plan's title and gets
`{{round}}` (the number, without leading zeros), `{{plan}}` and
`{{project}}` as a ticket does.

#### Example: plan-add-grill-round

Page `plans/2026-01-14-auth/plan.md`:

```markdown
---
type: plan
project: aeris
---
# Auth
```

Page `plans/2026-01-14-auth/grill/round-01.md`:

```markdown
---
type: grill-round
status: answered
---
```

After (add a round), `plans/2026-01-14-auth/grill/round-02.md`:

```markdown
---
type: grill-round
project: aeris
plan: 2026-01-14-auth
round: 2
status: awaiting-you
---
# Grill — round 2 (Auth)

Answer here: tick to accept the suggestion, or type your own on the
`answer:` line first, then tick.

* [ ] **Q1 — ?**
  * suggestion:
  * answer:
```

### Plan and ticket states

`s` in PLAN's sidebar sets the next `status:` of a plan (its `plan.md`) or
a ticket (added as the last key when missing; only that line changes, and
an old `state:` line is rewritten as [Migrating `state:`](#migrating-state)
says first):

- a plan: `awaiting-you` → `doing` → `blocked` → `done` → `awaiting-you`;
- a ticket: `todo` → `doing` → `awaiting-you` → `done` → `todo`.

A status that isn't in the cycle (or none) goes to the cycle's first. Other
Pages have no status to cycle.

#### Example: plan-state-cycle

Page: `plans/2026-01-14-auth/tickets/TICK-008-login.md`

Before:

```markdown
---
type: ticket
id: TICK-008
status: doing
---
# TICK-008: Login
```

After:

```markdown
---
type: ticket
id: TICK-008
status: awaiting-you
---
# TICK-008: Login
```

#### Example: plan-state-added

Page: `plans/2026-01-14-auth/plan.md`

Before:

```markdown
---
type: plan
---
# Auth
```

After:

```markdown
---
type: plan
status: awaiting-you
---
# Auth
```

#### Example: plan-state-old

An old `state:` is rewritten in place, then cycled.

Page: `plans/2026-01-14-auth/tickets/TICK-009-logout.md`

Before:

```markdown
---
type: ticket
id: TICK-009
state: in-progress
priority: 2
---
# TICK-009: Logout
```

After:

```markdown
---
type: ticket
id: TICK-009
status: awaiting-you
priority: 2
---
# TICK-009: Logout
```

### A plan's agent session

When slate runs an agent on a plan (or on a Page inside one: a grill
round, spec or ticket), every run for that plan continues **one agent
session**, `<agent>:<id>`: `claude:<uuid>` for Claude Code,
`opencode:<id>` for OpenCode. It is bookkeeping, so it is kept out of the
Space: in the plan's run store in slate's data folder,
`<data root>/runs/<plan uid>.session` beside the plan's run log, keyed by
the plan's `uid:` (slate gives the plan a `uid:` on its first run when it
has none; links need it too, so it stays in the note). slate sets it on
the plan's first run and drops it on "New session". A Page belongs to the
deepest plan folder above it. A value whose agent isn't `claude` or
`opencode`, or with no id, reads as no session. A Page outside any plan
(an Inbox item) keeps its own session the same way, keyed by its own
`uid:`, so a skill's question round about it (its `page:`) continues that
session on Send answers. Which agent session is writing which Page right now
(presence) is never stored in a Space: see the Help's Agents topic.

Older plans keep it in their frontmatter as `agent_session:
<agent>:<id>`. slate still reads that line while the store has none for
the plan, and moves it: the next time slate sets or reads the plan's
session for a run, or every plan at once with `slate migrate-sessions
<space> [--dry-run]`. The move writes the value to the store (unless the
store has one already) and removes only that line.

#### Example: plan-agent-session

Page: `plans/2026-01-14-auth/plan.md`

Before:

```markdown
---
type: plan
stage: draft
uid: k3f9x2qa
agent_session: claude:0f8e2c1a-5b7d-4e3f-9a6b-2c4d8e1f3a5b
---
# Auth
```

After (moved to the store):

```markdown
---
type: plan
stage: draft
uid: k3f9x2qa
---
# Auth
```

Reads as (`<data root>/runs/k3f9x2qa.session`):

```text
claude:0f8e2c1a-5b7d-4e3f-9a6b-2c4d8e1f3a5b
```

### Where an agent run starts

An agent run on a Page starts in its project's repo: the Page's project
(its `projects/<slug>/` folder, else frontmatter `project:`) is looked up
in the Space's `_config.md` project map, the first markdown table with a
`Slug` column and a column whose header contains `Repo` (`Repo path`);
that row's repo (`~/` is the home folder) is the folder, if it passes the
repo rules below.
A Page inside a plan whose own project isn't known takes its plan's
(`plan.md`'s). A Page outside any plan (an Inbox Page, a handoff) with no
repo runs in the Space's folder; a Page in a plan never does: when the plan
has no project, or its project has no row or the row's repo isn't a folder,
slate asks for them first, then writes `project: <slug>` on the plan's
`plan.md` (unless it is filed in `projects/<slug>/`) and the project's row:
its `Repo path` cell replaced when it has a row, else a row added at the end
of the table (the other cells empty), else a project map made. The repo
rules, for a repo given and a hand-written row alike: one line with no `|`,
an absolute path (or `~/…`) to an existing folder, neither inside the
Space's folder nor holding it. A row that breaks them is asked for again.

#### Example: agent-run-folder

Page: `_config.md`

Input:

```markdown
---
type: config
---
# Project map

| Repo path | Slug | Base branch | Flow | Notes |
|---|---|---|---|---|
| ~/git/personal/slate | slate | main | trunk | local only |
```

Reads as:

```yaml
slate: ~/git/personal/slate
aeris: none
```

#### Example: agent-run-project

Page: `_config.md`

Before:

```markdown
---
type: config
---
# Project map

| Repo path | Slug | Base branch | Flow | Notes |
|---|---|---|---|---|
| ~/git/personal/slate | slate | main | trunk | local only |
```

After (`budget` at `~/git/budget` for `plans/csv/plan.md`, which gets `project: budget`):

```markdown
---
type: config
---
# Project map

| Repo path | Slug | Base branch | Flow | Notes |
|---|---|---|---|---|
| ~/git/personal/slate | slate | main | trunk | local only |
| ~/git/budget | budget |  |  |  |
```

## Cards

The Board's Agent view shows **cards**: one card per Page, not one per
task line. Tasks are unchanged and still what `tasks`, `set_task`,
Today and the Personal view's todos read; a card is another way to
look at a whole Page.

A Page is a card when it is a plan (`type: plan`, or a `plan.md` with
no `type`), a spec (`type: spec`), a ticket (`type: ticket`), a grill round
(`type: grill-round`), or any other Page with a frontmatter `status:`. The
Space's `todo.md` never is.

### Status and stage

A card's column is its frontmatter `status:`, one field with one set
of words for every Page type:

| `status:` | Column |
|---|---|
| `awaiting-you` | Awaiting you |
| `todo` | To do |
| `doing` | Doing |
| `blocked` | Blocked |
| `done` | Done |

A grill round's `answered` reads as `done` (and a grill round without
`status:` reads its status from its boxes: see
[The round is one task](#the-round-is-one-task)). An older word in
`status:` (`in-progress`, `review`, …) reads as the table below says. No
`status:`, or a word nobody knows: To do.

`stage:` is where a plan or spec is in its lifecycle: a plan's `draft`,
`grilling`, `grilled`, `specced` (or `moved`, an Inbox pointer), a spec's
`draft` and `ready`. Other Pages may keep their own word there (an ADR's
`proposed`, an Inbox page's `needs-triage`). The Board shows it as a pill
on the card; it never decides the column. It does pick the card's action
in Awaiting you (see [The Board rule](#the-board-rule)) and the next
`/sw:` step (Help, "The sw skills").

### Old `state:`

Pages written before `stage:` carry `state:` instead. For one release
slate still reads it, through one table: a card without `status:`
takes its column from it, and one without `stage:` its stage. slate never
writes `state:`: any change slate makes to such a Page's column (a move,
Approve, `s`) rewrites the `state:` line as `slate migrate-status` would
first.

On a card (a plan, spec, ticket or grill round, a `plan.md`, or any
Page with `status:`):

#### Example: state-table

```yaml
- { state: draft, status: awaiting-you, stage: draft }
- { state: review, status: awaiting-you, stage: null }
- { state: grilling, status: doing, stage: grilling }
- { state: grilled, status: todo, stage: grilled }
- { state: specced, status: todo, stage: specced }
- { state: ready, type: plan, status: todo, stage: specced }
- { state: ready, type: spec, status: todo, stage: ready }
- { state: todo, status: todo, stage: null }
- { state: doing, status: doing, stage: null }
- { state: in-progress, status: doing, stage: null }
- { state: active, status: doing, stage: null }
- { state: blocked, status: blocked, stage: null }
- { state: paused, status: blocked, stage: null }
- { state: done, status: done, stage: null }
- { state: moved, status: done, stage: moved }
- { state: inbox, type: plan, status: todo, stage: inbox }
- { state: proposed, type: adr, status: null, stage: proposed }
- { state: needs-triage, type: note, status: null, stage: needs-triage }
```

Any other word on a card is To do, the word kept as its stage. A Page
that isn't a card (an ADR, an Inbox note, a handoff) only moves its
word to `stage:`: adding `status:` would put it on the Board.

### Migrating `state:`

`slate migrate-status <space> [--dry-run]` rewrites every Page in the
Space by the table above, in place:

- the `state:` line becomes `status:` and `stage:` lines where it stood
  (`status:` first; either left out when the table gives none, or when the
  Page already has that key, whose line is kept);
- an older word in `status:` becomes its column word (`in-progress` →
  `doing`), with a `stage:` line after it when the table gives one and the
  Page has none (`status: draft` → `status: awaiting-you`, `stage:
  draft`); a grill round's `answered` and a word nobody knows are kept;
- nothing else changes, byte for byte (line endings included).

It prints each Page it changes, then, when the Space is in git, commits
them as `slate: migrate status`. `--dry-run` prints the same list and
writes nothing. Running it again changes nothing. In git, a Page it would
change that has uncommitted edits stops it before it writes anything,
naming the Pages: commit or stash them first. A run that fails partway
commits the Pages it had already rewritten. `slate migrate-sessions`
does the same.

#### Example: status-migrate

Before `plans/auth/plan.md`:

```markdown
---
type: plan
project: auth
state: grilled
size: small
---
# Auth
```

After `plans/auth/plan.md`:

```markdown
---
type: plan
project: auth
status: todo
stage: grilled
size: small
---
# Auth
```

Before `plans/auth/spec/SPEC-001.md`:

```markdown
---
type: spec
state: draft
status: blocked
---
# SPEC-001 — Auth
```

After `plans/auth/spec/SPEC-001.md`:

```markdown
---
type: spec
stage: draft
status: blocked
---
# SPEC-001 — Auth
```

Before `plans/auth/tickets/TICK-001-schema.md`:

```markdown
---
type: ticket
id: TICK-001
state: review
---
# TICK-001: Schema

state: in the body is left alone
```

After `plans/auth/tickets/TICK-001-schema.md`:

```markdown
---
type: ticket
id: TICK-001
status: awaiting-you
---
# TICK-001: Schema

state: in the body is left alone
```

Before `inbox/csv-import.md`:

```markdown
---
type: note
state: needs-triage
category: note
---
# Plan a CSV import
```

After `inbox/csv-import.md`:

```markdown
---
type: note
stage: needs-triage
category: note
---
# Plan a CSV import
```

Before `notes/release.md`:

```markdown
---
status: in-progress
---
# Release notes
```

After `notes/release.md`:

```markdown
---
status: doing
---
# Release notes
```

Unchanged `plans/auth/grill/round-01.md`:

```markdown
---
type: grill-round
status: answered
---
# Grill — round 1
```

The columns, left to right: Awaiting you, To do, Doing, Blocked, Done,
and Recently modified (open cards, the most recently modified Page
first; hidden until `r`). Each column but Done lists priorities first (1,
2, 3, then none), then path order; Done lists the newest Done date first.
Which cards the Board shows at all is [the Board rule](#the-board-rule).

### What a card shows

- **title**: the Page's first `# ` heading, else its file name without `.md`.
- **kind**: its `type:` (`grill-round` reads as `grill`), `plan` for a
  `plan.md` without one.
- **project** and **agent**: as for a task (the path or `project:`;
  `agent:`, else `claude`).
- **stage**: its stage (see [Status and stage](#status-and-stage)), a pill.
- **priority**: frontmatter `priority:` (`1`, `2` or `3`; anything else is none).
- **progress**: the open and total task lines outside code blocks; for a
  grill round, its open and total questions instead.
- **Done date**: frontmatter `done:`.

#### Example: page-cards

Page `plans/auth/plan.md`:

```markdown
---
type: plan
status: todo
stage: grilled
priority: 2
---
# Auth

* [x] Grill it
* [ ] Spec it
* [ ] Build it
```

Page `plans/auth/tickets/TICK-001-schema.md`:

```markdown
---
type: ticket
id: TICK-001
status: doing
---
# TICK-001: Schema

* [ ] Users table [status: in-progress]
* [x] Sessions table
```

Page `plans/auth/spec/SPEC-001.md`:

```markdown
---
type: spec
stage: draft
status: blocked
---
# SPEC-001 — Auth
```

Page `plans/auth/grill/round-01.md`:

```markdown
---
type: grill-round
status: awaiting-you
---
# Grill — round 1

* [x] **Q1 — Tokens?**
  * answer:
* [ ] **Q2 — Expiry?**
  * answer:
```

Page `notes/release.md`:

```markdown
---
status: done
done: 2026-01-15
---
# Release notes
```

Page `notes/scratch.md`:

```markdown
* [ ] Not a Page card: no type, no status [status: awaiting-you]
```

Reads as:

```yaml
page_cards:
  - { path: notes/release.md, title: Release notes, kind: null, column: done, done_date: 2026-01-15, progress: 0/0 }
  - { path: plans/auth/grill/round-01.md, title: Grill — round 1, kind: grill, column: awaiting-you, questions: 1/2 }
  - { path: plans/auth/plan.md, title: Auth, kind: plan, column: todo, stage: grilled, priority: 2, progress: 2/3 }
  - { path: plans/auth/spec/SPEC-001.md, title: SPEC-001 — Auth, kind: spec, column: blocked, stage: draft, progress: 0/0 }
  - { path: plans/auth/tickets/TICK-001-schema.md, title: "TICK-001: Schema", kind: ticket, column: doing, progress: 1/2 }
```

### The Board rule

The Board shows work that needs the user or is moving, not every Page:

> A Page is a card if it has frontmatter `status:`, or its `type` is
> `plan`, `spec`, `grill-round` or `ticket`. A ticket is shown as its own
> card only when its column is Awaiting you, Doing or Blocked;
> otherwise it is counted on its plan's card and listed when the plan card
> is expanded. A card in Done is shown while its `done:` date is this
> week (since Monday, as todos are); a plan's tickets and grill rounds
> leave Done with the plan. No other Page appears on the Board.

- **A ticket's or grill round's plan** is the plan whose folder is named by
  its frontmatter `plan:` (`plan: 2026-01-14-auth` is the plan in a folder
  `2026-01-14-auth`), else the plan folder it is in (the deepest folder
  above it holding a `plan.md`, as in `plans/<slug>/tickets/`). One with no
  plan is always its own card, in its own column.
- **A plan card rolls up its tickets**: it counts them (open is every
  ticket not in Done, of all of them) and lists them open work first, in
  groups: `doing` (in Doing), `awaiting-you`, `next` (in To do and waiting
  on nothing open), `blocked` (in Blocked, or in To do with a `blocked_by`
  ticket not yet in Done), then `done`; by `priority:` (none last), then
  id, inside each. Each listed ticket carries its stage, column, group,
  priority and `blocked_by`, kept to the plan's tickets not yet in Done.
  A plan with no tickets counts its own task lines instead.
- **Done** is the frontmatter `done:` only (never when a file was
  modified): a card without one isn't shown in Done. A plan's tickets
  and grill rounds in Done aren't shown while the plan is in Done: they are
  under the plan's card. (The Board's other Done windows, Last week and
  All, place cards by the same `done:` date and leave the same ones out.)
- **A grill round with a plan is titled after it**: `Grill: <plan title>
  #<n>`, `<n>` being its frontmatter `round:`, else the number its file
  name ends in (`round-02.md`), else its place among the plan's rounds.
- **Awaiting you means Claude is stopped until the user acts**:
  `status: awaiting-you` (a spec in `stage: draft` waiting for approval, a
  ticket to review, a plan in `stage: draft`), or a grill round with open
  questions. Each card there has one **action**, from its type and stage,
  the same wherever it is shown (the Board, TODAY, MCP `cards`):

  | Card | Action | Label |
  |---|---|---|
  | grill round | `answer` | `Answer 3 questions` (`Answer 1 question`) |
  | spec (any stage but `ready`) | `approve` | `Approve spec` |
  | ticket | `review` | `Review <id>` (its `id:`, else the `TICK-NNN` its file name starts with, else its title) |
  | plan | `open` (opens it in WRITE) | `Review plan` |
  | any other (a spec already `ready` too) | `open` | `Open page` |

#### Example: board-rule

Today: `2026-01-16`

Page `plans/auth/plan.md`:

```markdown
---
type: plan
status: doing
---
# Auth
```

Page `plans/auth/tickets/TICK-001-schema.md`:

```markdown
---
type: ticket
id: TICK-001
status: doing
---
# TICK-001: Schema
```

Page `plans/auth/tickets/TICK-002-login.md`:

```markdown
---
type: ticket
status: awaiting-you
---
# TICK-002: Login
```

Page `plans/auth/tickets/TICK-003-logout.md`:

```markdown
---
type: ticket
status: todo
---
# TICK-003: Logout
```

Page `plans/auth/tickets/TICK-004-tokens.md`:

```markdown
---
type: ticket
status: done
done: 2026-01-14
---
# TICK-004: Tokens
```

Page `plans/auth/grill/round-02.md`:

```markdown
---
type: grill-round
status: awaiting-you
---
# Grill — round 2

* [ ] **Q1 — Expiry?**
  * answer:
* [ ] **Q2 — Refresh?**
  * answer:
```

Page `plans/auth/spec/SPEC-001.md`:

```markdown
---
type: spec
status: awaiting-you
stage: draft
---
# SPEC-001 — Auth
```

Page `inbox/stray-ticket.md`:

```markdown
---
type: ticket
plan: 2026-01-01-gone
state: todo
---
# Stray ticket
```

Page `notes/release.md`:

```markdown
---
status: done
done: 2026-01-12
---
# Release notes
```

Page `notes/old.md`:

```markdown
---
status: done
done: 2026-01-08
---
# Old notes
```

Page `notes/scratch.md`:

```markdown
# Not on the Board: no type, no status
```

Board:

```yaml
awaiting-you:
  - { path: plans/auth/grill/round-02.md, title: "Grill: Auth #2", action: "Answer 2 questions" }
  - { path: plans/auth/spec/SPEC-001.md, title: SPEC-001 — Auth, action: "Approve spec" }
  - { path: plans/auth/tickets/TICK-002-login.md, title: "TICK-002: Login", action: "Review TICK-002" }
todo:
  - { path: inbox/stray-ticket.md }   # its plan isn't in the Space: its own card (an old state: todo)
doing:
  - { path: plans/auth/plan.md, tickets: "1/4 done" }
  - { path: plans/auth/tickets/TICK-001-schema.md }
done:
  - { path: notes/release.md }        # done Monday 2026-01-12: this week
# Not shown: TICK-003 (To do) and TICK-004 (Done) are counted on the plan;
# notes/old.md was done last week; notes/scratch.md is no Page card.
```

#### Example: board-rule-plan-done

A plan in Done takes its tickets and grill rounds with it.

Today: `2026-01-16`

Page `plans/billing/plan.md`:

```markdown
---
type: plan
status: done
done: 2026-01-15
---
# Billing
```

Page `plans/billing/tickets/TICK-010-invoices.md`:

```markdown
---
type: ticket
status: done
done: 2026-01-14
---
# TICK-010: Invoices
```

Page `plans/billing/grill/round-01.md`:

```markdown
---
type: grill-round
status: answered
done: 2026-01-13
---
# Grill — round 1

* [x] **Q1 — Currency?**
  * answer: GBP
```

Board:

```yaml
done:
  - { path: plans/billing/plan.md, tickets: "1/1 done" }
```

### Approving a spec

Approve (Enter on a spec in Awaiting you, then Approve) sets the spec's
`status: todo` and `stage: ready`, which moves it to To do (an old `state:`
line is rewritten as [Migrating `state:`](#migrating-state) says first).
Only a `type: spec` Page can be approved.

#### Example: approve-spec

Page: `plans/auth/spec/SPEC-001.md`

Before:

```markdown
---
type: spec
status: awaiting-you
stage: draft
---
# SPEC-001 — Auth
```

After:

```markdown
---
type: spec
status: todo
stage: ready
---
# SPEC-001 — Auth
```

#### Example: approve-spec-old

Page: `plans/auth/spec/SPEC-001.md`

Before:

```markdown
---
type: spec
state: draft
---
# SPEC-001 — Auth
```

After:

```markdown
---
type: spec
status: todo
stage: ready
---
# SPEC-001 — Auth
```

### Moving a card

Moving a card to another column (drag, `m`, `>`, its menu) sets its
`status: <column>` (`awaiting-you`, `todo`, `doing`, `blocked`, `done`),
the same word for every type, in place, or adds it as the last key. Its
`stage:` doesn't change. A Page with an old `state:` has that line
rewritten as [Migrating `state:`](#migrating-state) says first; slate
never writes `state:`.

Moving to Done also sets `done: <today>`; moving out of Done removes
`done:`. Ticking a card moves it to Done and unticking it moves it to
To do. Setting its priority sets `priority:`. A grill round isn't moved by
hand: it is answered when its questions are (see
[Answer protocol](#answer-protocol)), so moving one is refused.

#### Example: page-card-move-state

An old `state:` is rewritten where it stood, then moved.

Page: `plans/auth/tickets/TICK-001-schema.md`

Before:

```markdown
---
type: ticket
id: TICK-001
state: doing
---
# TICK-001: Schema
```

After (move to Blocked):

```markdown
---
type: ticket
id: TICK-001
status: blocked
---
# TICK-001: Schema
```

#### Example: page-card-move-done

Page: `plans/auth/plan.md`

Today: `2026-01-16`

Before:

```markdown
---
type: plan
status: todo
stage: specced
---
# Auth
```

After (move to Done):

```markdown
---
type: plan
status: done
stage: specced
done: 2026-01-16
---
# Auth
```

#### Example: page-card-move-no-state-word

A Page with neither gets `status:` added.

Page: `plans/auth/spec/SPEC-001.md`

Before:

```markdown
---
type: spec
stage: draft
---
# SPEC-001 — Auth
```

After (move to Blocked):

```markdown
---
type: spec
stage: draft
status: blocked
---
# SPEC-001 — Auth
```

#### Example: page-card-move-out-of-done

Page: `notes/release.md`

Before:

```markdown
---
status: done
done: 2026-01-15
---
# Release notes
```

After (move to To do):

```markdown
---
status: todo
---
# Release notes
```

### Adding a card from the Board

`a` on the Board's Agent view adds a card: a new Page in the Space's
Inbox named after its title (as the Plan template names one: see
[Templates](#templates)), with `status: awaiting-you` and the day it was
made, and the title as its heading. An existing Page of that name is never
replaced.

#### Example: board-add-page-card

Page: `inbox/Review TICK-008.md`

Today: `2026-01-16`

After (add `Review TICK-008`):

```markdown
---
status: awaiting-you
created: 2026-01-16
---
# Review TICK-008
```

## Pipeline, stack and repo status

PLAN shows a plan as a **pipeline** (`i` on a plan card, or on any Page
card of the plan) and its tickets as a **stack** (`s`). Both are read from
the plan's folder; the stack and the ticket cards on the Board also show
each ticket's **repo status** from the project's repository.

### A plan's pipeline

A plan's Pages fall into seven stages, in this order:

| Stage | Holds |
|---|---|
| `idea` | the plan itself (`plan.md`), with its stage (else its status) |
| `grill` | its grill rounds, each with its open questions |
| `spec` | its specs, with their stage (else status) |
| `tickets` | tickets not started: in To do or Blocked (or with no `status:`) |
| `build` | tickets being built or reviewed: in Doing or Awaiting you |
| `check` | its reviews (`type: review`, or no `type` in a `reviews/` folder), each with its open task lines (the fixes still to do) |
| `done` | tickets in `done` |

A stage's **state** is one of:

- `active`: work is in it now. Idea, while no later stage holds anything;
  grill, while a round has an open question; spec, while a spec is in
  Awaiting you or has no `status:`; tickets and build, while they hold a
  ticket; check, while a review has an open fix; done, while it holds
  some but not all of the plan's tickets.
- `done`: it is finished. Idea, once any later stage holds something;
  grill, every round answered; spec, every spec approved (out of Awaiting
  you); tickets
  and build, empty while the plan has tickets and a later stage holds some;
  check, every review's fixes ticked; done, every ticket done or the plan
  in Done.
- `skipped`: it holds nothing, but a later stage does (a plan built on the
  fast path has no spec).
- `waiting`: it holds nothing and nothing after it does yet.

#### Example: plan-pipeline

Page `plans/auth/plan.md`:

```markdown
---
type: plan
status: todo
stage: grilled
---
# Auth
```

Page `plans/auth/grill/round-01.md`:

```markdown
---
type: grill-round
status: answered
---
# Grill — round 1

* [x] **Q1 — A?**
  * answer: yes
```

Page `plans/auth/tickets/TICK-001-schema.md`:

```markdown
---
type: ticket
id: TICK-001
status: done
---
# TICK-001: Schema
```

Page `plans/auth/tickets/TICK-002-login.md`:

```markdown
---
type: ticket
id: TICK-002
status: doing
---
# TICK-002: Login
```

Page `plans/auth/tickets/TICK-003-logout.md`:

```markdown
---
type: ticket
id: TICK-003
state: todo
---
# TICK-003: Logout
```

Page `plans/auth/reviews/2026-01-15-milestone-1.md`:

```markdown
---
type: review
---
# Review — milestone 1

* [x] Fix: a
* [ ] Fix: b
```

Reads as (each item: its label (a ticket's id, else the file name; the
plan's title), its stage, else its status, and open count):

```yaml
pipeline:
  - { stage: idea, state: done, items: [Auth (grilled)] }
  - { stage: grill, state: done, items: [round-01 (0 open)] }
  - { stage: spec, state: skipped, items: [] }
  - { stage: tickets, state: active, items: [TICK-003 (todo)] }
  - { stage: build, state: active, items: [TICK-002 (doing)] }
  - { stage: check, state: active, items: [2026-01-15-milestone-1 (1 open)] }
  - { stage: done, state: active, items: [TICK-001 (done)] }
```

### A plan's stack

The stack is the plan's tickets in the order they build: each ticket after
the tickets in its `blocked_by` (ids of tickets in the same plan), and
otherwise in path order. A ticket's **depth** is how many tickets stand
below it: 0 with no blockers, else one more than its deepest blocker. On
stacked projects that is the order of the branches and their PRs. An id in
`blocked_by` that no ticket of the plan has is listed as `missing` and
otherwise ignored; a loop of blockers is broken where it is found.

#### Example: plan-stack

Page `plans/auth/plan.md`:

```markdown
---
type: plan
---
# Auth
```

Page `plans/auth/tickets/TICK-001-ui.md`:

```markdown
---
type: ticket
id: TICK-001
blocked_by: [TICK-003]
branch: auth/ui
---
# TICK-001: UI
```

Page `plans/auth/tickets/TICK-002-docs.md`:

```markdown
---
type: ticket
id: TICK-002
blocked_by: []
branch: auth/docs
---
# TICK-002: Docs
```

Page `plans/auth/tickets/TICK-003-schema.md`:

```markdown
---
type: ticket
id: TICK-003
blocked_by: [TICK-009]
branch: auth/schema
---
# TICK-003: Schema
```

Reads as:

```yaml
stack:
  - { id: TICK-003, depth: 0, branch: auth/schema, missing: [TICK-009] }
  - { id: TICK-001, depth: 1, branch: auth/ui, blocked_by: [TICK-003] }
  - { id: TICK-002, depth: 0, branch: auth/docs }
```

### Jira badge

A plan with a frontmatter `ticket:` (a Jira key) shows a Jira badge: the
key, `ticket_type:` and the link to the issue, which is the first link in
the plan's `## Ticket` section whose text is the key, else its first
`http(s)` link. slate never calls Jira: the `jira` skill writes all three.

#### Example: plan-jira

Page `plans/auth/plan.md`:

```markdown
---
type: plan
ticket: ENG-142
ticket_type: Story
---
# Auth

## Ticket

[ENG-142](https://acme.atlassian.net/browse/ENG-142) · Story · In Progress · parent ENG-100
**Sign in with SSO**
```

Reads as:

```yaml
jira: { key: ENG-142, type: Story, url: https://acme.atlassian.net/browse/ENG-142 }
```

### A ticket's repo status

A ticket's repo status comes from its project's repository: the project
(the `projects/<slug>/` folder, else `project:`) is looked up in the
Space's `_config.md` project map (see
[Where an agent run starts](#where-an-agent-run-starts)) for its repo,
`Base branch` and `Flow`. An empty base branch is `develop` when
`origin/develop` exists, else the remote's default branch, else `main`.
An empty flow is `stacked`. No row, or a repo folder that isn't there,
means no repo status.

- **stacked**: the ticket's `branch:`, how many commits it is ahead of and
  behind the base branch, its last commit, and (only while it is checked
  out) how many files are uncommitted. When the branch has a pull request,
  `gh pr view` gives its number, state (open, draft, merged, closed), link
  and CI (passing, failing, pending, or none).
- **trunk** (or a ticket whose branch is the base branch, or has none):
  the commits on the base branch whose subject starts with the ticket's id
  and a colon (`TICK-017: …`), newest first, and the uncommitted files
  while the base branch is checked out.

slate runs `git` and `gh` itself, in the background, and keeps the answer
a short while: the Board never waits for them.

#### Example: project-map-flow

Page: `_config.md`

Input:

```markdown
| Repo path | Slug | Base branch | Flow | Notes |
|---|---|---|---|---|
| ~/git/slate | slate | main | trunk | local only |
| ~/git/aeris | aeris |  |  | |
```

Reads as:

```yaml
slate: { repo: ~/git/slate, base: main, flow: trunk }
aeris: { repo: ~/git/aeris, base: null, flow: stacked }
```

## Insights and the weekly review

INSIGHTS reads its numbers from the Space as it is and from its git
History; it writes nothing except the weekly review page.

- **Work** is the agent's: every card and every task that isn't
  a todo (a grill round's task is its card). Grill rounds have
  their own numbers, so they aren't counted as work done, in cycle time
  or per project.
- **Done in a range**: in Done with a `done:` (or `[done: …]`) date in it.
- **Cycle time**: from the first commit that wrote a Doing `status:` (or
  an old `state:` that reads as Doing) to the last that wrote a Done one
  (cards only). The `slate: migrate status` commit is left out: it
  changes words, not columns.
- **Claude vs you**: lines added plus removed in `slate (claude): ` and
  `slate: ` commits; outside commits count for nobody.
- **Stale**: an open card or task whose Page hasn't changed (uncommitted changes,
  else its last commit, else its file's time) for 7 days or more.

### The weekly review page

`SPC t w` (or Weekly review in INSIGHTS) writes
`reviews/weekly/<YYYY>-W<NN>.md`, the ISO week holding today, with
`type: review` and `review: weekly`: the week's cards and tasks done, grill rounds
answered, Pages created (commits that added them) and Claude's and your
changed lines, then `## Notes` for you. It is written once and never
written over: a second run opens the page as it is.

#### Example: weekly-review-empty

Page: `reviews/weekly/2026-W53.md` (an empty Space, today 2027-01-01)

Output:

```markdown
---
type: review
review: weekly
week: 2026-W53
created: 2027-01-01
---
# Weekly review: 2026-W53

Mon Dec 28 – Sun Jan 3, 2027 in `notes`. slate wrote this from Done dates, grill rounds and History; edit it as you like. `/sw:retro` reads it.

## Done (0)

- None.

## Grill rounds answered (0)

- None.

## Pages created (0)

- None.

## Claude vs you

- Claude: 0 lines in 0 commits
- You: 0 lines in 0 commits

## Notes

- 
```

## Wiki links

`[[<page name>]]` links to a Page by its Space-relative name without `.md`.
`[[<page name>|<text>]]` shows `<text>`. A link to a Page that doesn't exist
is allowed (it is shown as missing). Wiki links are never rewritten when a
Page moves; `slate://` page links are the stable kind.

#### Example: wiki-links

Input:

```markdown
See [[Projects/slate/GLOSSARY]] and [[projects/aeris/plans/2026-01-14-auth/plan|the auth plan]].
```

Reads as:

```yaml
links:
  - { target: Projects/slate/GLOSSARY, text: null }
  - { target: projects/aeris/plans/2026-01-14-auth/plan, text: the auth plan }
```

A wiki link's target may end in `#<heading>`, which is ignored when
finding the Page (`[[plans/v1/plan#Goals]]` links to `plans/v1/plan`). A
trailing `.md` is accepted. Wiki links inside fenced code blocks or inline
code aren't links.

#### Example: wiki-links-in-code

Input:

````markdown
[[Inbox/ideas#Later]] and `[[not/a/link]]`

```text
[[also/not/a/link]]
```
````

Reads as:

```yaml
links:
  - { target: Inbox/ideas, text: null }
```

### Backlinks

A Page's backlinks are the Pages linking to it, by a wiki link to its name
or by a markdown link to its `.md` file relative to the linking Page's
folder (`[the plan](../plan.md)`; a link with a scheme such as `https:` or
`slate:`, or starting with `/`, isn't relative). Links in code don't count, nor
do links that leave the Space. Each backlink is the linking Page and the
1-based line the link is on, by path then line; a Page linking to itself
isn't listed.

#### Example: link-targets

The Page each link names, from the Page it is on. slate-core's links graph
and the UI's preview and `gd` follow the same rule. Each line is the linking
Page, the link and the Page it names (`none`: not a link to a Page), split
by ` → `.

Input:

```text
plans/v1/tickets/TICK-001.md → [the plan](../plan.md) → plans/v1/plan.md
Inbox/x.md → [a](auth%20flow.md#top) → Inbox/auth flow.md
a.md → [c](./b/c.md) → b/c.md
a.md → [c](<b/c d.md>) → b/c d.md
a.md → [x](https://e.com/x.md) → none
a.md → [x](slate://notes/open/x.md) → none
a.md → [x](/x.md) → none
a.md → [x](x.png) → none
b/a.md → [x](../../x.md) → none
a.md → [[Projects/slate/GLOSSARY]] → Projects/slate/GLOSSARY.md
a.md → [[plans/v1/plan#Goals|the plan]] → plans/v1/plan.md
a.md → [[notes/idea.md]] → notes/idea.md
a.md → [[ |x]] → none
```

#### Example: backlinks

Input (`plans/v1/plan.md`):

```markdown
# v1
```

Input (`plans/v1/tickets/TICK-001.md`):

```markdown
# TICK-001

Part of [the plan](../plan.md).
```

Input (`Inbox/ideas.md`):

```markdown
See [[plans/v1/plan|the v1 plan]].
Also [[plans/v1/plan]] again.
```

Reads as:

```yaml
backlinks of plans/v1/plan.md:
  - { path: Inbox/ideas.md, line: 1 }
  - { path: Inbox/ideas.md, line: 2 }
  - { path: plans/v1/tickets/TICK-001.md, line: 3 }
```

## slate:// links

Three forms. `<space>` is a Space name from the Spaces config.

| Form | Resolves to |
|---|---|
| `slate://<space>/page/<uid>` | the Page with that `uid` in that Space |
| `slate://page/<uid>` | the Page with that `uid`, searching every Space (default Space first); more than one match is an error naming them |
| `slate://<space>/open/<path>` | the Page at that path in that Space (fallback for Pages without a UID) |

- `<path>` is the Page name (no `.md`; a trailing `.md` is accepted), each
  segment percent-encoded (a space is `%20`).
- Space names are lowercase letters, digits and `-`, starting with a letter
  or digit. `page` and `open` are reserved and can't be Space names, so
  `slate://page/<uid>` is never read as a Space called `page`.
- "Copy link" always produces the first form, adding a `uid` if the Page has
  none.
- Wherever slate takes a Page (the `slate mcp` tools), it accepts a
  Space-relative path (`plans/v1/plan.md`, or `plans/v1/plan` without the
  `.md`, as links name Pages), a bare Page UID (`k3f9x2qa`) or any of these
  links. A bare name that looks like a UID (`scratch1`) is a UID when a Page
  has it, else the Page of that name. A link that names a Space uses that Space; a bare UID
  or `slate://page/<uid>` with no Space given is searched in every Space.
  A link naming a different Space from the one the caller gave is an error.

#### Example: page-address

Space `notes` holds `plans/v1/plan.md` and `other.md` (with `uid: k3f9x2qa`);
there is no `scratch1.md` yet. Each address on its own line:

Input:

```text
plans/v1/plan.md
plans/v1/plan
k3f9x2qa
scratch1
slate://notes/open/plans/v1/plan
slate://notes/page/k3f9x2qa
```

`scratch1` is where a write would create it.

Reads as (address → the Page's path):

```yaml
plans/v1/plan.md: plans/v1/plan.md
plans/v1/plan: plans/v1/plan.md
k3f9x2qa: other.md
scratch1: scratch1.md
slate://notes/open/plans/v1/plan: plans/v1/plan.md
slate://notes/page/k3f9x2qa: other.md
```

#### Example: link-space-page

Input:

```text
slate://chalk/page/k3f9x2qa
```

Reads as:

```yaml
link: { space: chalk, uid: k3f9x2qa }
```

#### Example: link-page-any-space

Input:

```text
slate://page/k3f9x2qa
```

Reads as:

```yaml
link: { space: null, uid: k3f9x2qa }
```

#### Example: link-open-path

Input:

```text
slate://work/open/Inbox/auth%20flow
```

Reads as:

```yaml
link: { space: work, path: Inbox/auth flow }
```

## Templates

A template makes a new Page with a known shape.

- slate has built-in templates: **Plan**, **Grill round**, **Spec**,
  **Ticket**, **Review**, **Retro**, **Handoff**, **ADR**, shared by every
  Space.
- A Space's own templates are Pages in its `templates/` folder with
  frontmatter `type: template`. The template's name is its file name without
  `.md` (`templates/Spec.md` → `Spec`). Pages in `templates/` without
  `type: template` are ordinary Pages.
- A Space template with the same name as a built-in (compared ignoring case)
  overrides the built-in in that Space.
- `page_type:` in the template's frontmatter is the `type:` of Pages made
  from it. On create, the new Page's frontmatter is the template's, with
  `type:` set to `page_type`'s value and `page_type` removed. Without
  `page_type`, the `type:` line is removed.
- Placeholders are `{{name}}`, filled on create in the frontmatter and body.
  slate always fills `{{title}}`, `{{date}}` (today, `YYYY-MM-DD`) and
  `{{project}}` (empty if none); others come from the caller. A placeholder
  with no value is left as it is.
- New Pages go to the Space's Inbox by default: `inbox/`, or `Inbox/` when
  only that exists (folder names compared exactly, though macOS ignores
  case). The file is `<title>.md`, with `/` and `\` in the title turned
  into `-`. The caller may give a `.md` path instead, or a folder to put
  `<title>.md` in. Creating never replaces an existing Page.
- Only Pages directly in `templates/` are templates (not subfolders).
  Templates are listed built-ins first, in the order above (an override
  keeps the built-in's name), then the Space's others by name.

#### Example: template-page

Page: `templates/Decision.md`

Input:

```markdown
---
type: template
page_type: note
project: "{{project}}"
created: "{{date}}"
---
# {{title}}

* [ ] Decide {{title}} [status: awaiting-you]

## Options
```

#### Example: template-create

Today: 2026-01-14

Created from `template-page` with title `Cache layer`, project `aeris`, at
`Inbox/Cache layer.md`:

```markdown
---
type: note
project: "aeris"
created: "2026-01-14"
---
# Cache layer

* [ ] Decide Cache layer [status: awaiting-you]

## Options
```

#### Example: template-override

Page: `templates/spec.md` with frontmatter `type: template`

Reads as:

```yaml
templates:
  Spec: space   # overrides the built-in Spec in this Space
  Plan: built-in
```

### Making a template

"New template" makes a Space template: `templates/<name>.md` (the name made
a file name as titles are), with `type: template` and a starter body using
the placeholders. It never replaces an existing Page; the empty name is
refused.

#### Example: template-new

New template `Meeting`, at `templates/Meeting.md`:

```markdown
---
type: template
created: "{{date}}"
---
# {{title}}

```

### Built-in templates

The built-ins make Pages in the sw shapes, with tasks in the lean format
(only `[status: …]`; project, kind and agent are inferred). Besides
`{{title}}`, `{{date}}` and `{{project}}` they use these placeholders, which
the caller fills (unfilled ones stay as written, for the user to fill):

| Template | Makes `type:` | Other placeholders | Task |
|---|---|---|---|
| Plan | `plan` (`status: awaiting-you`, `stage: draft`) | | `Grill {{title}}` |
| Grill round | `grill-round` (`status: awaiting-you`) | `{{plan}}`, `{{round}}` | the round itself, one empty `Q1` |
| Spec | `spec` (`status: awaiting-you`, `stage: draft`) | `{{plan}}`, `{{id}}` | `Review {{id}}` |
| Ticket | `ticket` (`status: todo`, `blocked_by: []`) | `{{plan}}`, `{{id}}`, `{{spec}}`, `{{branch}}` | `Build {{id}}` |
| Review | `review` | `{{plan}}` | `Read the review of {{title}}` |
| Retro | `retro` | | none |
| Handoff | `handoff` | | none |
| ADR | `adr` (`stage: proposed`) | | none |

Every task the built-ins add has `[status: awaiting-you]`. Every built-in but
Grill round sets `created: {{date}}`.

### Agent instructions in templates

A template (like any Page) may carry instructions for an agent in HTML
comments that start with `claude:`: `<!-- claude: … -->`, on one line or
over several. They are ordinary text to slate:

- A Page made from a template keeps them as written, placeholders inside
  them filled like any others.
- slate's preview doesn't show them; its editor shows them dimmed.
- Agents read them as part of the Page's text (`read`); the sw skills
  follow them when they fill the Page in.
- One inside a fenced code block is code, shown as written.

#### Example: template-claude-comment

Page: `templates/Decision.md`

Input:

```markdown
---
type: template
page_type: note
---
# {{title}}

<!-- claude: list two or three options for {{title}} with their costs;
don't pick one, the user decides -->
## Options

<!-- claude: keep this short --> Write the decision here.
```

#### Example: template-claude-comment-create

Created from `template-claude-comment` with title `Cache layer`, at
`Inbox/Cache layer.md`:

```markdown
---
type: note
---
# Cache layer

<!-- claude: list two or three options for Cache layer with their costs;
don't pick one, the user decides -->
## Options

<!-- claude: keep this short --> Write the decision here.
```

## Images

A Page shows an image with markdown image syntax, its path relative to the
Page's folder: `![diagram](assets/cache-layer-1.png)`.

- Pasting or dropping an image into a Page in slate saves it as
  `assets/<page-slug>-<n>.<ext>` in the Page's folder and inserts
  `![](assets/<page-slug>-<n>.<ext>)`. `<page-slug>` is the Page's file
  name without `.md`, lowercased, each run of characters other than ASCII
  letters and digits made one `-`, with no `-` at either end (`page` if
  nothing is left); `<n>` is the lowest number from 1 that no
  `<page-slug>-<n>.*` file there has yet, whatever its kind. An existing file is never replaced. `<ext>` is `png`, `jpg`,
  `jpeg`, `gif` or `webp`; others are refused. The `assets/` folder is made
  if needed and must stay inside the Space.
- A Page's **images** are its `![…](…)` links outside fenced code whose
  target is a relative path to a file inside the Space, as Space-relative
  paths in the order they appear, each once. A target in `<…>` may hold
  spaces; `%XX` escapes are decoded; a `"title"` after the target is
  ignored. Links with a scheme (`https:`, `data:`, `slate:` …), absolute
  paths, paths leading out of the Space and files that aren't there are
  not images of the Page. `read` (MCP) lists them, with their absolute
  paths, after the Page's text, so an agent can open them.

#### Example: image-save

Page: `projects/aeris/plans/2026-01-14-auth/plan.md`, with
`projects/aeris/plans/2026-01-14-auth/assets/plan-1.png` already there; a
PNG pasted:

```yaml
saved: projects/aeris/plans/2026-01-14-auth/assets/plan-2.png
inserted: "![](assets/plan-2.png)"
```

#### Example: image-slug

```yaml
"plan.md": plan
"Cache layer.md": cache-layer
"TICK-024: Agent context.md": tick-024-agent-context
"---.md": page
```

#### Example: page-images

Page: `notes/Cache layer.md`, with `notes/assets/cache-layer-1.png` and
`shared/flow chart.png` there, and no `notes/assets/gone.png`

Input:

````markdown
# Cache layer

![diagram](assets/cache-layer-1.png) and again ![](assets/cache-layer-1.png)
![remote](https://example.com/x.png) ![inline](data:image/png;base64,AAAA)
See ![flow](<../shared/flow chart.png> "Flow") or ![](../shared/flow%20chart.png).
![missing](assets/gone.png) ![out](../../etc/passwd.png) ![abs](/tmp/x.png)

```markdown
![in code](assets/cache-layer-1.png)
```
````

Reads as:

```yaml
images:
  - notes/assets/cache-layer-1.png
  - shared/flow chart.png
```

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
- Exactly one Space may set `default = true`; with none set, the first is the
  default.
- With no config file, or one with no `[[space]]`, slate behaves as if it
  held only `chalk` → `~/chalk` as the default.
- `mcp` is what `slate mcp` (Claude) may do in the Space: `"read-write"`
  (the default when left out) or `"read-only"`. In a read-only Space every
  MCP tool that writes (`write`, `edit`, `set_task`, `answer_grill`,
  `create_from_template`, and `resolve` asked to add a UID) refuses with an
  error naming the Space and this setting; tools that only read still work.
  The app itself can always write. Any other value is a config error.

## What slate keeps outside a Space

Nothing slate writes for itself goes in a Space. It keeps two folders, so
that a Caches clean-up (macOS may empty `~/Library/Caches` when the disk is
low) only ever costs what slate can build again:

| Folder | Holds | If it's deleted |
|---|---|---|
| `~/Library/Caches/slate/<space>/` | the search index (`search/`) and semantic vectors (`semantic/`) | rebuilt on the next search |
| `~/Library/Caches/slate/.models/` | the semantic search model | downloaded again when you turn semantic search on |
| `~/Library/Caches/slate/.presence/` | which Pages an MCP session wrote lately | written again by the next session |
| `~/Library/Application Support/slate/<space>/` | `trash/` (deleted Pages), `conflicts/` (the side of a conflict you dropped) and `review.json` (what REVIEW last saw you review) | lost: keep it |
| `~/Library/Application Support/slate/runs/` | each plan's agent run log (`<plan uid>.jsonl`) | lost: keep it |
| `~/Library/Application Support/slate/.plugin/` | slate's copy of the sw plugin it ships (the skills OpenCode follows) | copied again from slate.app on the next start |

`SLATE_CACHE_DIR` moves the first folder, `SLATE_DATA_DIR` the second. The
app and `slate mcp` read the same variables, so they share both folders.

On start, the app and `slate mcp` move what an older slate kept in Caches
(`trash/`, `conflicts/`, `review.json`, `runs/`) to Application Support. A
file Application Support already has is never written over; the Caches copy
is then left where it is. Once moved, a later start finds nothing to do.

