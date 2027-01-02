# Tasks and todos

Part of [the Space format](index.md).

## Tasks

A **task** is a task line that carries a `[status: …]` attribute, or any
task line in a Space's `todo.md` (see [Todos](#todos-todomd)). It is what
Today, the Board's Personal view and the `tasks` tool show; the Board's
Agent view shows whole Pages instead, as cards (see [Cards](cards.md#cards)). In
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
in the Space's `todo.md`). Nothing on a [code review
Page](code-reviews.md#the-code-review-page) is a task: its checklist lines are
comments.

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

The round task (see [Grill rounds](grill-rounds.md#grill-rounds)) and any other task on a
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
Done); its Agent view shows cards (see [Cards](cards.md#cards)), and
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
[Templates](templates.md#templates)) in the Inbox, titled with the todo's title and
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
