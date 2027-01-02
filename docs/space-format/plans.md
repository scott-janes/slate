# Plans

Part of [the Space format](index.md).

## Plans

A **plan** is a folder holding a `plan.md`, anywhere in the Space (the
Space's root too). BOARD mode's sidebar lists them: those still on the
Board (not done, or done inside the Board's Done window), then the rest,
folded, under "Older plans". The Board adds Page cards to the Inbox.

- The plan's **title** is `plan.md`'s first `# ` heading, else the folder's
  name; its **state** (the word shown beside it) is `plan.md`'s stage,
  else its `status:` (see [Status and stage](cards.md#status-and-stage)), else none.
- A Page belongs to the deepest plan folder above it (a plan inside another
  plan's folder takes its own Pages). Inside a plan:
  - a **grill round** is a Page with `type: grill-round` (see
    [Grill rounds](grill-rounds.md#grill-rounds)), with its open and total questions;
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
plan or note no project holds yet (BOARD's sidebar lists them above the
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
when only that exists: see [Templates](templates.md#templates)), made if it isn't
there. Its line endings are kept, and a Page without a final newline gets
one before the task. (The Board's `a` adds a card in the Agent view,
see [Adding a card from the Board](cards.md#adding-a-card-from-the-board),
and a todo in the Personal view, see [Adding a todo](tasks.md#adding-a-todo).)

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

`a` in BOARD's sidebar adds a ticket to the plan of the row it is on: a Page
from the Ticket template (see [Templates](templates.md#templates)) at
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

### Making a plan's tickets

An agent breaking a plan into tickets gives only what each ticket says, all
in one call (`create_tickets` in `slate mcp`); slate makes the Pages.

- Each ticket is a Page at `<plan>/tickets/TICK-<NNN>-<topic>.md`, numbered
  on from the plan's highest id in the order given. `<topic>` is the topic
  given, else the title, as a slug (as above).
- `project:` is the plan's (its `projects/<slug>/` folder, else its
  frontmatter), `plan:` the plan folder's name; either line is left out when
  there is nothing to put in it, as are `spec:` and the `Spec:` line.
- The **spec** is the one given (its id or path), else the plan's only one.
  A plan with several needs one given.
- A ticket's **blockers** are ids of the plan's tickets, or positions in the
  call (`1` is the first). One in the call must come before the ticket it
  blocks, so blockers get the lower numbers and there is no cycle.
- `branch:` is `<type>/<ref>-<NN>-<topic>`: the type `feat` (or `fix`,
  `chore`), the ref the plan's `ticket:` key, else its folder's name without
  a leading date, and the ticket's number, at least two digits.
- Each acceptance criterion is one plain `- [ ]` line.
- The tickets are then listed, each a link and its branch, at the end of the
  `## Tickets` section of the spec (without one, of `plan.md`), added as the
  Page's last section when it has none.
- The spec goes to `stage: ready` and Done (its work is in the tickets now),
  and the plan to `stage: specced`.

Anything wrong (no such plan, spec or blocker, a ticket without a title,
what to build or a criterion) is refused before anything is written. The
Ticket template isn't used: it is for a ticket a person fills in.

#### Example: plan-make-tickets

Today: 2026-01-16

Page `projects/aeris/plans/2026-01-14-auth/plan.md`:

```markdown
---
type: plan
status: todo
stage: grilled
---
# Auth
```

Page `projects/aeris/plans/2026-01-14-auth/spec/SPEC-001-auth.md`:

```markdown
---
type: spec
id: SPEC-001
status: todo
stage: ready
---
# SPEC-001: Auth

## Further Notes

None.
```

Page `projects/aeris/plans/2026-01-14-auth/tickets/TICK-001-schema.md`:

```markdown
---
type: ticket
id: TICK-001
status: done
---
# TICK-001: Schema
```

After (make `Login form`, blocked by `TICK-001`, and `Stay signed in`, topic
`sessions`, blocked by the first),
`projects/aeris/plans/2026-01-14-auth/tickets/TICK-002-login-form.md`:

```markdown
---
type: ticket
project: aeris
plan: 2026-01-14-auth
id: TICK-002
spec: SPEC-001
blocked_by: [TICK-001]
branch: feat/auth-02-login-form
status: todo
created: 2026-01-16
---
# TICK-002: Login form

**What to build:** you sign in with a name and a password.

**Blocked by:** [[projects/aeris/plans/2026-01-14-auth/tickets/TICK-001-schema]]

**Branch:** `feat/auth-02-login-form`

Spec: [[projects/aeris/plans/2026-01-14-auth/spec/SPEC-001-auth]]

- [ ] A wrong password says so.
- [ ] `make check` green.
```

After, `projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-sessions.md`:

```markdown
---
type: ticket
project: aeris
plan: 2026-01-14-auth
id: TICK-003
spec: SPEC-001
blocked_by: [TICK-002]
branch: feat/auth-03-sessions
status: todo
created: 2026-01-16
---
# TICK-003: Stay signed in

**What to build:** you are still signed in tomorrow.

**Blocked by:** [[projects/aeris/plans/2026-01-14-auth/tickets/TICK-002-login-form]]

**Branch:** `feat/auth-03-sessions`

Spec: [[projects/aeris/plans/2026-01-14-auth/spec/SPEC-001-auth]]

- [ ] Closing the app keeps you signed in.
```

After, `projects/aeris/plans/2026-01-14-auth/spec/SPEC-001-auth.md`:

```markdown
---
type: spec
id: SPEC-001
status: done
stage: ready
done: 2026-01-16
since: 2026-01-16
---
# SPEC-001: Auth

## Further Notes

None.

## Tickets

- [[projects/aeris/plans/2026-01-14-auth/tickets/TICK-002-login-form]] — `feat/auth-02-login-form`
- [[projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-sessions]] — `feat/auth-03-sessions`
```

After, `projects/aeris/plans/2026-01-14-auth/plan.md`:

```markdown
---
type: plan
status: todo
stage: specced
---
# Auth
```

### Adding a grill round to a plan

`g` in BOARD's sidebar adds the plan's next grill round: a Page from the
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

`s` in BOARD's sidebar sets the next `status:` of a plan (its `plan.md`) or
a ticket (added as the last key when missing; only that line changes, and
an old `state:` line is rewritten as [Migrating `state:`](cards.md#migrating-state)
says first):

- a plan: `awaiting-you` → `doing` → `blocked` → `done` → `awaiting-you`;
- a ticket: `todo` → `doing` → `awaiting-you` → `done` → `todo`.

A status that isn't in the cycle (or none) goes to the cycle's first. Other
Pages have no status to cycle. Like any change of column, it also sets
`since: <today>` (see [Moving a card](cards.md#moving-a-card)).

#### Example: plan-state-cycle

Page: `plans/2026-01-14-auth/tickets/TICK-008-login.md`

Today: `2026-01-16`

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
since: 2026-01-16
---
# TICK-008: Login
```

#### Example: plan-state-added

Page: `plans/2026-01-14-auth/plan.md`

Today: `2026-01-16`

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
since: 2026-01-16
---
# Auth
```

#### Example: plan-state-old

An old `state:` is rewritten in place, then cycled.

Page: `plans/2026-01-14-auth/tickets/TICK-009-logout.md`

Today: `2026-01-16`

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
since: 2026-01-16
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
session on Send answers; its runs are logged under that `uid:` too
(`<data root>/runs/<uid>.jsonl`), given on its first run when it has
none. Which agent session is writing which Page right now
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
An empty `Repo path` cell is no repo: it is asked for again.

`_config.md` syncs with the Space, and a repo may be somewhere else on each
computer. So in a Space whose repository has a remote, a repo given for a
project whose cell already names another folder is kept on this computer only,
in slate's config, and the cell is left as it is:

```toml
[[space]]
name = "notes"
path = "~/notes"

[space.repos]
aeris = "~/code/aeris"
```

A project's `[space.repos]` entry goes before its row's `Repo path`; the rest
of the row holds. **Clear** removes the entry first.

Settings → Agents lists every project (its `projects/<slug>/` folder or
its row) with its repo, and writes the same cell: **Browse…** sets it to a
folder that passes the repo rules and is a git repository (it holds a
`.git`), **Clear** empties it, keeping the row.

A column whose header contains `Review` (`Review gate`; not `Code review`) holds the
project's **review gate**: empty or `on` is on, `off` is off. While it is
on, a spec or ticket not yet done with a change REVIEW still lists as
pending can't run
its next step (its Board card says "Review first", and Run and Copy for
Claude refuse it) until that change is accepted; nor can its plan, whose
card's Build or Make tickets would run it. A done one (a built ticket's
Outcome) holds nothing: its change stays in REVIEW to read; nor
does a ticket waiting for its [code review](code-reviews.md#code-reviews), which is its
review. A map slate makes has the column.

The `Code review` column turns [code reviews](code-reviews.md#code-reviews) on for the
project: `on` is on, empty or `off` is off. A map slate makes has the
column, after `Review gate`: a slate from before code reviews reads the
first column with `Review` in its header as the gate.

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
