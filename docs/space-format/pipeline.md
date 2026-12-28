# Pipeline, stack, repo status and Insights

Part of [the Space format](index.md).

## Pipeline, stack and repo status

BOARD shows a plan as a **pipeline** (`i` on a plan card, or on any Page
card of the plan) and its tickets as a **stack** (`s`). Both are read from
the plan's folder, except its tickets: those are the plan's tickets by the
Board rule (see [The Board rule](cards.md#the-board-rule): in its
`tickets/`, or tied in by `plan:` from anywhere), the same ones its card
counts. The pipeline also counts them, done of all (`1/3 done` on its
`tickets` stage; none without tickets). The stack and the ticket cards on
the Board also show each ticket's **repo status** from the project's
repository.

### A plan's pipeline

A plan's Pages fall into seven stages, in this order:

| Stage | Holds |
|---|---|
| `idea` | the plan itself (`plan.md`), with its stage (else its status) |
| `grill` | its grill rounds, each with its open questions |
| `spec` | its specs, with their stage (else status) |
| `tickets` | tickets not started: in To do or Blocked (or with no `status:`) |
| `build` | tickets being built or reviewed: in Doing or Awaiting you |
| `check` | its reviews (`type: review`, or no `type` in a `reviews/` folder), each with its open task lines (the fixes still to do); the last is usually the plan's fulfilment review (`reviews/YYYY-MM-DD-plan-fulfilment.md`: each decision met, partly or missed) |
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

### A plan's waves

A **wave** is a set of the plan's open tickets (not in Done) that can be
built side by side. Wave 1 holds every open ticket whose `blocked_by`
tickets are all Done (or that has none); wave n+1 holds the open tickets
that wait only on tickets of waves 1 to n. Done tickets have no wave. A
wave is derived, never written.

An open ticket gets no wave, and says why, when it:

- names an id in `blocked_by` that no ticket of the plan has (`missing`);
- is part of a loop of blockers (`cycle`, the loop's ids);
- waits on an open ticket that has no wave (`waits`, those ids).

The stack (above) and a plan card's tickets carry each ticket's wave.

#### Example: plan-waves

Page `plans/pay/plan.md`:

```markdown
---
type: plan
---
# Pay
```

Page `plans/pay/tickets/TICK-001-schema.md`:

```markdown
---
type: ticket
id: TICK-001
status: done
---
# TICK-001: Schema
```

Page `plans/pay/tickets/TICK-002-api.md`:

```markdown
---
type: ticket
id: TICK-002
blocked_by: [TICK-001]
---
# TICK-002: API
```

Page `plans/pay/tickets/TICK-003-docs.md`:

```markdown
---
type: ticket
id: TICK-003
---
# TICK-003: Docs
```

Page `plans/pay/tickets/TICK-004-ui.md`:

```markdown
---
type: ticket
id: TICK-004
blocked_by: [TICK-002, TICK-003]
---
# TICK-004: UI
```

Page `plans/pay/tickets/TICK-005-export.md`:

```markdown
---
type: ticket
id: TICK-005
blocked_by: [TICK-009]
---
# TICK-005: Export
```

Page `plans/pay/tickets/TICK-006-ping.md`:

```markdown
---
type: ticket
id: TICK-006
blocked_by: [TICK-007]
---
# TICK-006: Ping
```

Page `plans/pay/tickets/TICK-007-pong.md`:

```markdown
---
type: ticket
id: TICK-007
blocked_by: [TICK-006]
---
# TICK-007: Pong
```

Page `plans/pay/tickets/TICK-008-report.md`:

```markdown
---
type: ticket
id: TICK-008
blocked_by: [TICK-005]
---
# TICK-008: Report
```

Reads as:

```yaml
waves:
  TICK-001: none (done)
  TICK-002: 1
  TICK-003: 1
  TICK-004: 2
  TICK-005: { missing: [TICK-009] }
  TICK-006: { cycle: [TICK-006, TICK-007] }
  TICK-007: { cycle: [TICK-006, TICK-007] }
  TICK-008: { waits: [TICK-005] }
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
[Where an agent run starts](plans.md#where-an-agent-run-starts)) for its repo,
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
- **Blocked by reason** (INSIGHTS): the cards in Blocked now, grouped by
  their `blocked_reason:` (see [Moving a card](cards.md#moving-a-card)),
  most first; cards without one are the last group, `no reason`.
- **Claude vs you** (the weekly review): lines added plus removed in
  `slate (claude): ` and `slate: ` commits; outside commits count for nobody.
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
