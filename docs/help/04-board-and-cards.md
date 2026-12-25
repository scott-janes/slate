# The Board and cards

PLAN (`SPC 2`) is the Board. It shows work that needs you or is moving, not
every file:

- **Plans, specs, tickets and grill rounds**, and any Page with a `status:`.
  No other Page is on the Board.
- **A plan rolls up its tickets.** A ticket is its own card only while it
  is Awaiting you, Doing or Blocked; the rest are counted on the
  plan's card ("17/25 done") and listed when you expand it. A
  ticket's plan is the one its `plan:` names, else the plan folder it is in.
  A ticket with no plan is always its own card.
- **Done** shows a card while its `done:` date is this week (since
  Monday), the same week todos use. A plan's tickets and grill rounds leave
  Done with the plan.

A card shows only what its column doesn't: its kind (Plan, Spec, Ticket,
Round), a red **P1** mark when it is priority 1 (P2 and P3 don't show on
the card; `p` and the card's menu set them), a count that says what it counts ("3
questions open", "2/5 criteria", "17/25 done") with a bar that fills as it says, the
title, project, agent and age, then small badges: **No project · `f` to
move** for an Inbox Page (else a blocked state), a plan's or spec's stage
(`grilled`, `draft`, …) and, in Awaiting you, its action ("Approve spec").
A grill round is titled after its plan: "Grill: CSV import #2".

**Compact** (`z`, or the header's **Compact** button) makes every card one
line: its kind icon, P1 if it is, the title, the project, and one badge,
the action in Awaiting you or, on a ticket, the most telling bit of its
repo status (`CI failing`, `2 uncommitted`, `PR #44 open`). A compact card
has no Run button: `r` in its menu runs the step. `z` again goes back to
comfortable. Each window remembers its choice, across restarts too.

A card whose next step is the agent's shows it as a button at its foot,
whether or not it is selected: **▶ Write spec** on a grilled plan, **▶
Make tickets** on a spec, **▶ Build TICK-009** on a ticket. A grilled plan
the grill marked `size: small` shows **▶ Build**: it is built straight from
its Decisions, with no spec or tickets. The step follows what the plan
folder already holds: a plan with tickets shows **▶ Build** (it runs the
next ticket), one with a spec and no tickets **▶ Make tickets**, and a spec
whose plan has tickets shows no button. The button runs the step with your
default agent, as `r` in the card's menu does; with no agent set up it is
disabled and says so. A run on a plan with no project (or a project with
no repo) asks for them first (see Agents). Awaiting you cards have no run
button: their action is yours.

## A plan's tickets

`<cr>` or `l` on a plan card lists its tickets under it, open work first:
how many are open, then **In progress**, **Awaiting you**, **Next** (To
do, waiting on nothing open) and **Blocked**, each by priority, then id.
An empty group is left out. Each row is a dot in its column's colour, the
id and the title without the id, on up to two lines (hover for all of it).

- The first ticket in Next is marked **next**: what to build now.
- A blocked one says what it **waits on** ("waits on TICK-036", the
  plan's tickets in its `blocked_by` not yet done). `<cr>` on it, or a
  click on "waits on", selects that ticket.
- The selected (or hovered) row shows **▶ Build** (`r`) and **Open**
  (`<cr>`). Build is only on tickets in progress or next. The hint line
  shows the row's keys.
- At most 8 open rows show. Past that, **+N more · Pipeline `i`** opens the
  plan's pipeline, which lists every ticket.
- Done tickets fold to **31 done ▸**. `l` or a click on it shows them,
  `h` folds them again. Each plan remembers this while the Board is open.

The card's count reads its bar: "31/37 done" with the bar 84% full.

## Awaiting you

Awaiting you means Claude is stopped until you act: a Page with
`status: awaiting-you` (a spec in `stage: draft` waiting for approval, a
ticket to review, a draft plan), or a grill round with open questions. Each
card there says its one action, from its type and stage, and `<cr>` does
it:

| Card | Action | `<cr>` |
|---|---|---|
| grill round | Answer 3 questions | opens the round full screen |
| spec | Approve spec | opens the spec; `a` approves it (`status: todo`, `stage: ready`, so it moves to To do), `e` edits it in WRITE |
| ticket | Review TICK-011 | opens the ticket in REVIEW, diffed against what you last reviewed; there **Mark reviewed** (`gm`) moves it back to Doing and **Mark done** (`gd`) to Done |
| plan, other Page | Review plan, Open page | opens it in WRITE |

TODAY lists the same cards with the same actions, and `<cr>` there does
the same. When nothing waits,
the column says **Nothing waiting on you**.

## The header and Filters

The Board opens on the Agent view, every project and Done this week, with
the cursor in Awaiting you. The header shows only the title, the count of
open cards, **Add**, **Compact** and **Filters**.

**Filters** (or `/`) opens a popover holding the **view** (Agent, Personal,
All), the **project**, the **Done** window (This week, Last week, All), the
**kind**, the **agent**, the **Recently modified** column and **No project**
(only Inbox Pages no project holds yet). `<esc>` or a click outside closes it.

Each filter that is set shows as a chip beside the title: `slate ×`,
`Last week ×`, `Personal ×`. Click a chip to take that filter off (Done
goes back to This week). With nothing set, no chips show.

All five columns fit a 1440-wide window with the sidebar open: Done shows
only its count ("3 done this week") until you go into it.

## Views

`v` cycles the views:

- **Agent**: the cards (one per Page), in Awaiting you, To do, Doing, Blocked
  and Done.
- **Personal**: your todos, in To do, Doing and Done.
- **All**: both.

`d` cycles the Done window (This week, Last week, All). `r` shows Recently
modified (the Pages touched last) as a sixth column, and hides it again.

## Keys

| Key | Does |
|---|---|
| `h` `l` | column (an empty column's placeholder takes the selection); `l` into Done shows its cards |
| `j` `k` | card, and the rows of an expanded plan (the selection stays in view) |
| `<cr>` | the card's action in Awaiting you; on a plan, show or fold its tickets; on a listed ticket, open it (a blocked one: select what it waits on); else open the Page at its top in WRITE (`<C-o>` comes back) |
| `l` on a plan | show its tickets (`l` again moves on); `h` folds them |
| `r` on a listed ticket | build it (in progress or next); elsewhere `r` is Recently modified |
| `l` `h` on "N done" | show or fold the plan's done tickets |
| `>` | next column: To do or Awaiting you, then Doing, then Done |
| `m` then `h` `l` | move the card a column (or drag it) |
| `p` then `1` `2` `3` | priority |
| `x` | tick or untick |
| `f` | move a plan with no project to a project |
| `u` | show only Pages with no project (again: all) |
| `i` | the plan's pipeline (on a plan, or any card of one) |
| `s` | the plan's stack of tickets |
| `.` | the card's menu (a right-click too) |
| `a` | add a card (a new Page) to the Inbox (a todo in Personal) |
| `/` | open Filters, on the project dropdown |
| `r` | show or hide Recently modified |
| `z` | compact cards (one line each) or comfortable; the **Compact** button in the header too |
| `<esc>` | back from the filters, a grill round, a spec, the pipeline or the stack |

The card's menu lists each item with its key. A key drawn as a key (`>`,
`m h`, `p 1`, `x`, `i`, `s`) is the Board's own, so it works without the
menu. A muted, underlined letter works only while the menu is open: `1`
picks Priority 1, `i` Doing, `y` Copy link, and so on.

Moving a card writes its frontmatter `status:` (the column's word, the
same for every type; an old `state:` line is rewritten to `status:` and
`stage:` first, never written); moving a todo rewrites its one line.

## Pipeline and stack

`i` on a plan card (or on a ticket, spec or grill round of the plan) shows
the plan's **pipeline**: seven columns, **Idea → Grill → Spec → Tickets →
Build → Check → Done**, each with its state (active, done, skipped or
waiting) and the Pages it holds:

- **Idea**: the plan itself; **Grill**: its rounds and their open questions;
  **Spec**: its specs; **Tickets**: tickets not started; **Build**: tickets
  `doing` or in review; **Check**: the reviews and their open fixes;
  **Done**: finished tickets.
- `h` `l` move between stages, `j` `k` between Pages, `<cr>` opens one in
  WRITE.

`s` shows the plan's **stack**: its tickets in the order they build, each
after the tickets in its `blocked_by`, indented one step per blocker. On a
stacked project that is the order of the branches and their PRs. Each row
has the ticket's repo status (below); `o` opens its PR in the browser, `r`
asks git and GitHub again. `i` and `s` switch between the two views; `<esc>`
is back to the Board.

## Repo status on ticket cards

Ticket cards show where their code is, read from the project's repo (its
row in the Space's `_config.md`: `Repo path`, `Base branch`, `Flow`):

- **Stacked** projects: the ticket's `branch:`, `↑` commits ahead of and `↓`
  behind the base branch, uncommitted files while it is checked out, its
  last commit, and its pull request and CI from `gh` (`PR #12 open`, `CI
  failing`). A branch that isn't made yet says **no branch yet**.
- **Trunk** projects (`flow: trunk`): the base branch and the ticket's
  commits on it (those whose subject starts `TICK-NNN:`), with the last one.

slate runs `git` and `gh` in the background and keeps each answer about 20
seconds, so the Board never waits. A ticket whose project has no repo row,
or whose repo can't be read, shows nothing. `gh` needs to be installed and
logged in for PR and CI state.

## Jira badge

A plan with a `ticket:` in its frontmatter shows a Jira badge: the key and
`ticket_type:`. A click opens the issue, from the link in the plan's
`## Ticket` section. slate never calls Jira: the `jira` skill writes these.

## No project

Pages with **No project** are the plans and notes in the Inbox that no
project holds yet. PLAN's sidebar lists them above the plans, with a count;
on the Board they read **No project · `f` to move**, and Filters → Only
Pages with no project shows only them. `f` (**Move to project…**) moves one
into a project.

Next: [Grill rounds](05-grill-rounds.md).
