# The Board and Page cards

PLAN (`SPC 2`) is the Board. It shows work that needs you or is moving, not
every file:

- **Plans, specs, tickets and grill rounds**, and any Page with a `status:`.
  No other Page is on the Board.
- **A plan rolls up its tickets.** A ticket is its own card only while it
  is Awaiting you, In progress or Blocked; the rest are counted on the
  plan's card ("8/25 tickets open") and listed when you expand it. A
  ticket's plan is the one its `plan:` names, else the plan folder it is in.
  A ticket with no plan is always its own card.
- **Done** keeps a card for 7 days after its `done:` date. A plan's tickets
  and grill rounds leave Done with the plan.

A card shows its kind (Plan, Spec, Ticket, Round), a count that says what
it counts ("3 questions open", "2/5 criteria", "8/25 tickets open") with a
bar, the title, project, agent and age, and at most one pill: **Not in a
project · `f` to file** for an Inbox Page, else its priority, else a
blocked state. A grill round is titled after its plan: "Grill: CSV import
#2".

## Awaiting you

Awaiting you means Claude is stopped until you act: a spec in `draft`, a
ticket in `review`, a grill round with open questions, or a Page with
`status: awaiting-you`. Each card there says its one action, and `<cr>`
does it:

| Card | Action | `<cr>` |
|---|---|---|
| grill round | Answer 3 questions | opens the round full screen |
| spec | Approve spec | opens the spec; `a` approves it (`state: ready`, so it moves to To do), `e` edits it in WRITE |
| ticket | Review TICK-011 | opens the ticket in REVIEW, diffed against what you last reviewed |
| plan, other Page | Review plan, Open page | opens it in WRITE |

TODAY lists the same cards with the same actions. When nothing waits,
the column says **Nothing waiting on you**.

## The filter bar

The Board opens on the Agent view, all projects, This week, with the cursor
in Awaiting you. The bar keeps the **project** and the **Done window**
(This week, Last week, All) in view; **Filters** holds the view, agent,
kind and **Unfiled** (only Inbox Pages no project holds yet).

All five columns fit a 1440-wide window with the sidebar open: Done shows
only its count ("3 done this week") until you go into it.

## Views

`v` cycles the views:

- **Agent**: the Page cards, in Awaiting you, To do, In progress, Blocked
  and Done.
- **Personal**: your todos, in To do, Doing and Done.
- **All**: both.

`d` cycles the Done window. `r` shows Recently modified (the Pages touched
last) as a sixth column, and hides it again.

## Keys

| Key | Does |
|---|---|
| `h` `l` | column (an empty column's placeholder takes the selection); `l` into Done shows its cards |
| `j` `k` | card, and the tickets of an expanded plan (the selection stays in view) |
| `<cr>` | the card's action in Awaiting you; on a plan, show or fold its tickets; on a listed ticket, open it; else open the Page at its top in WRITE (`<C-o>` comes back) |
| `l` on a plan | show its tickets (`l` again moves on); `h` folds them |
| `>` | next state: To do or Awaiting you, then In progress, then Done |
| `m` then `h` `l` | move the card a column (or drag it) |
| `p` then `1` `2` `3` | priority |
| `x` | tick or untick |
| `f` | file an Unfiled plan to a project |
| `u` | show only Unfiled Pages (again: all) |
| `.` | the card's menu (a right-click too) |
| `a` | add a Page card to the Inbox (a todo in Personal) |
| `/` | the filter bar (the project dropdown first) |
| `r` | show or hide Recently modified |
| `<esc>` | back from the filters, a grill round or a spec |

Moving a Page card writes its frontmatter (`status:`, or `state:` in its
type's own word); moving a todo rewrites its one line.

## Unfiled

**Unfiled** Pages are the plans and notes in the Inbox that no project holds
yet. PLAN's sidebar lists them above the plans, with a count; on the Board
they read **Not in a project · `f` to file**, and Filters → Unfiled shows
only them.

Next: [Grill rounds](05-grill-rounds.md).
