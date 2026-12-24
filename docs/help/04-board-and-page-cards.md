# The Board and Page cards

PLAN (`SPC 2`) is the Board: one card per Page in the plan lifecycle (plans,
specs, tickets, grill rounds, and any Page with a `status:`). A card shows its
kind (Plan, Spec, Ticket, Round) with its progress bar and count, the title,
project, agent and age, and at most one pill: **Unfiled** for an Inbox Page,
else its priority, else a blocked state.

All five columns fit a 1440-wide window; narrower, the Board scrolls
sideways and fades at the edge. The bar above it holds the **project**
dropdown, the **Unfiled** toggle and **Filters** (view, agent, kind and how
far back Done goes).

## Views

`v` cycles the views:

- **Agent**: the Page cards, in Awaiting you, To do, In progress, Blocked
  and Done.
- **Personal**: your todos, in To do, Doing and Done.
- **All**: both.

The Done column is narrow and shows This week, Last week or All (`d`
cycles). Recently modified shows the Pages touched last (`r` hides it).

## Keys

| Key | Does |
|---|---|
| `h` `l` | column (an empty column's placeholder takes the selection) |
| `j` `k` | card (the selected card stays in view) |
| `<cr>` | open the Page at its top in WRITE (`<C-o>` comes back); a grill round opens full screen |
| `>` | next state: To do or Awaiting you, then In progress, then Done |
| `m` then `h` `l` | move the card a column (or drag it) |
| `p` then `1` `2` `3` | priority |
| `x` | tick or untick |
| `f` | file an Unfiled plan to a project |
| `u` | show only Unfiled Pages (again: all) |
| `.` | the card's menu (a right-click too) |
| `a` | add a Page card to the Inbox (a todo in Personal) |
| `/` | the filter bar (the project dropdown first) |
| `<esc>` | back from the filters or a grill round |

Moving a Page card writes its frontmatter (`status:`, or `state:` in its
type's own word); moving a todo rewrites its one line.

## Unfiled

**Unfiled** Pages are the plans and notes in the Inbox that no project holds
yet. PLAN's sidebar lists them above the plans, with a count; on the Board
they carry a badge, and the **Unfiled** filter shows only them.

Next: [Grill rounds](05-grill-rounds.md).
