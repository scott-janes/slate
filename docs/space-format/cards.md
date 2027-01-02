# Cards and the Board

Part of [the Space format](index.md).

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
[The round is one task](grill-rounds.md#the-round-is-one-task)). An older word in
`status:` (`in-progress`, `review`, …) reads as the table below says. No
`status:`, or a word nobody knows: To do.

`stage:` is where a plan or spec is in its lifecycle: a plan's `draft`,
`grilling`, `grilled`, `specced` (or `moved`, an Inbox pointer), a spec's
`draft` and `ready`. Other Pages may keep their own word there (an ADR's
`proposed`, an Inbox page's `needs-triage`). The Board shows it as a pill
on the card; it never decides the column. It does pick the card's action
in Awaiting you (see [The Board rule](#the-board-rule)) and the next
`/sw:` step (Help, "The sw skills").

WRITE's header sets them by hand: its stage pill picks from the type's
lifecycle above (a plan's four, a spec's two; other types have none, and
the pill hides while the stage is `draft`, the default), its type pill
from `plan`, `spec`, `ticket` and `note`. Each writes only its own line,
adding it at the end of the frontmatter when the Page has none.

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
> `plan`, `spec`, `grill-round` or `ticket`, or it has no `type` and is
> directly in a plan's `tickets/` folder (a ticket; with no `status:` it is
> in To do). A ticket, or a spec with a plan, is shown as its own
> card only when its column is Awaiting you, Doing or Blocked;
> otherwise it is counted on its plan's card and listed when the plan card
> is expanded. A card in Done is shown while its `done:` date is this
> week (since Monday, as todos are); a plan's tickets and grill rounds
> leave Done with the plan. No other Page appears on the Board.

- **A ticket's or grill round's plan** is the plan whose folder is named by
  its frontmatter `plan:` (`plan: 2026-01-14-auth` is the plan in a folder
  `2026-01-14-auth`), else the plan folder it is in (the deepest folder
  above it holding a `plan.md`, as in `plans/<slug>/tickets/`). One with no
  plan is always its own card, in its own column. This one rule decides a
  plan's tickets everywhere: its card's count, its pipeline's stages and
  done/total, and its stack. A Page with no `type` in a `tickets/` folder
  that no plan holds is not a card.
- **An approved spec rolls up into its plan**: a spec with a plan, in To
  do or Done, is counted on its plan's card as a ticket in To do is, so a
  plan in To do is one card; the plan card carries Make tickets. A spec
  shown as its own card (waiting for approval, Doing or Blocked) leaves
  its plan with no run button.
- **A plan card's Build names the ticket it runs**: the lowest-numbered
  of its tickets in To do waiting on nothing open ("Build TICK-036"), as
  the build takes them in order.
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
  | ticket waiting for its [code review](code-reviews.md#code-reviews) | `code-review` (opens it in REVIEW) | `Review <id>'s code` |
  | plan | `open` (opens it in WRITE) | `Review plan` |
  | plan waiting for its code review (built with no tickets) | `code-review` | `Review the code` |
  | any other (a spec already `ready` too) | `open` | `Open page` |

  A card with an action has no run button, except a plan in `stage:
  draft`: beside Review plan it offers its next step (Grill, or Build
  once it has tickets, which outrank its stage).

#### Example: board-rule-tickets

A plan's tickets: one in its `tickets/` with no frontmatter (To do), and
one elsewhere tied in by `plan:`. Its card counts three, one done; its
pipeline's tickets read `1/3`.

Page `plans/p/plan.md`:

```markdown
---
type: plan
status: doing
---
# P
```

Page `plans/p/tickets/TICK-001-a.md`:

```markdown
---
type: ticket
status: done
---
# TICK-001: A
```

Page `plans/p/tickets/TICK-002-b.md`:

```markdown
# TICK-002: B
```

Page `notes/TICK-003-c.md`:

```markdown
---
type: ticket
plan: p
status: doing
---
# TICK-003: C
```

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
line is rewritten as [Migrating `state:`](#migrating-state) says first),
and `since: <today>` as any move to another column does (see
[Moving a card](#moving-a-card)). Its plan (the nearest folder above it
with a `plan.md`), when its stage is `grilled`, gets `stage: specced`; a
plan at any other stage is left alone. Only a `type: spec` Page can be
approved.

#### Example: approve-spec

Page: `plans/auth/spec/SPEC-001.md`

Today: `2026-01-16`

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
since: 2026-01-16
---
# SPEC-001 — Auth
```

#### Example: approve-spec-old

Page: `plans/auth/spec/SPEC-001.md`

Today: `2026-01-16`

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
since: 2026-01-16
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
To do. Setting its priority sets `priority:`.

Every move that changes the column also sets `since: <today>`, the day the
card entered it (in place, or as the last key), into and out of Done too.
A move to the column it is already in, or a priority change alone, leaves
`since:` as it is. A card without `since:` (written by hand, or before
slate wrote it) counts from its file's last change instead.

A move to Blocked can carry a reason: one line, written as
`blocked_reason: <reason>` (in place, or as the last key). Any move out of
Blocked removes `blocked_reason:`; a move to Blocked without a reason
leaves one already there. The card shows "blocked 3d: <reason>"
("blocked 3d" without one). The Board
sorts a column by priority, then by `since:`, oldest first (Done keeps
newest done date first), and shows how long a Doing or Blocked card has
been there. A ticket whose plan's card is in the same column then moves to
just after it (its plan's tickets keeping their order), so a plan and the
tickets being worked on read together. A grill round isn't moved by
hand: it is answered when its questions are (see
[Answer protocol](grill-rounds.md#answer-protocol)), so moving one is refused.

#### Example: board-order-ticket-after-plan

Today: `2026-01-16`. By priority and `since:` alone the Doing column would
read X, TICK-001, Y, Auth; with the ticket after its plan's card it reads
X, Y, Auth, TICK-001.

Page `notes/x.md`:

```markdown
---
status: doing
priority: 1
since: 2026-01-12
---
# X
```

Page `notes/y.md`:

```markdown
---
status: doing
since: 2026-01-08
---
# Y
```

Page `plans/p/plan.md`:

```markdown
---
type: plan
status: doing
since: 2026-01-10
---
# Auth
```

Page `plans/p/tickets/TICK-001-a.md`:

```markdown
---
type: ticket
status: doing
since: 2026-01-05
---
# TICK-001: A
```

#### Example: page-card-move-state

An old `state:` is rewritten where it stood, then moved.

Page: `plans/auth/tickets/TICK-001-schema.md`

Today: `2026-01-16`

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
since: 2026-01-16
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
since: 2026-01-16
---
# Auth
```

#### Example: page-card-move-no-state-word

A Page with neither gets `status:` added.

Page: `plans/auth/spec/SPEC-001.md`

Today: `2026-01-16`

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
since: 2026-01-16
---
# SPEC-001 — Auth
```

#### Example: page-card-move-out-of-done

Page: `notes/release.md`

Today: `2026-01-16`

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
since: 2026-01-16
---
# Release notes
```

#### Example: page-card-move-since

`since:` is replaced where it stands when the column changes.

Page: `plans/auth/tickets/TICK-002-api.md`

Today: `2026-01-16`

Before:

```markdown
---
type: ticket
status: todo
since: 2026-01-02
priority: 2
---
# TICK-002: API
```

After (move to Doing):

```markdown
---
type: ticket
status: doing
since: 2026-01-16
priority: 2
---
# TICK-002: API
```

#### Example: page-card-move-blocked-reason

Page: `plans/auth/tickets/TICK-003-tokens.md`

Today: `2026-01-16`

Before:

```markdown
---
type: ticket
status: doing
since: 2026-01-12
---
# TICK-003: Tokens
```

After (move to Blocked, reason `waiting on the API key`):

```markdown
---
type: ticket
status: blocked
since: 2026-01-16
blocked_reason: waiting on the API key
---
# TICK-003: Tokens
```

#### Example: page-card-move-out-of-blocked

Page: `plans/auth/tickets/TICK-003-tokens.md`

Today: `2026-01-16`

Before:

```markdown
---
type: ticket
status: blocked
blocked_reason: waiting on the API key
since: 2026-01-14
---
# TICK-003: Tokens
```

After (move to Doing):

```markdown
---
type: ticket
status: doing
since: 2026-01-16
---
# TICK-003: Tokens
```

### Who is building it

In a Space slate syncs, a Build claims its ticket first (or its plan's
`plan.md`, when the plan has no tickets), so two computers never build the
same one:

`building: <computer> <claim id>`

`<computer>` is what the computer is called (Settings → Agents, else the
system's name for it): letters, digits, `-`, `_`, `.` and spaces, at most 40
characters. `<claim id>` is one word, new for each run. The claim is a move to
Doing (`status:` and `since:` as above) with `building:` as the last key, in
one commit slate pushes before it changes the files here; of two such pushes
git takes one, and that computer has the ticket.

`building:` counts only while the ticket is in Doing, and says nothing
anywhere else. slate removes it with every move into or out of Doing; a hand
edit or an older slate may leave it behind, which does no harm. A move within
Doing keeps it. When a sync finds a ticket's status lines changed on both
sides and one side is a claim, slate settles those lines itself: a move out of
Doing wins over a claim, and of two claims the one on the server. A ticket
removed on one side and only claimed on the other is removed.

Two computers may have the same name: each keeps the ids of the claims it made
(`slate-claims` in the repository's `.git`), which are never synced.

No claim is made in a Space inside a bigger repository: slate never merges
there, so a commit made while the claim goes out would leave two histories.

[Request changes](code-reviews.md#request-changes) claims the ticket or plan
it sends back the same way.

It is slate's own bookkeeping: a change to it alone is nothing to review.

#### Example: claim-made

Page: `plans/pay/tickets/TICK-001-t.md`

Before:

```markdown
---
type: ticket
id: TICK-001
status: todo
since: 2026-01-10
---
# TICK-001: Checkout
```

After (claimed by a computer called Laptop on 2026-01-16):

```markdown
---
type: ticket
id: TICK-001
status: doing
since: 2026-01-16
building: Laptop k3f9x2qa
---
# TICK-001: Checkout
```

#### Example: claim-stale

Moved by hand, so nobody is building it:

Page: `plans/pay/tickets/TICK-001-t.md`

Page text:

```markdown
---
type: ticket
id: TICK-001
status: todo
building: Laptop k3f9x2qa
---
# TICK-001: Checkout
```

### Adding a card from the Board

`a` on the Board's Agent view adds a card: a new Page in the Space's
Inbox named after its title (as the Plan template names one: see
[Templates](templates.md#templates)), with `status: awaiting-you` and the day it was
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
