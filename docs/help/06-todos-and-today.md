# Todos and TODAY

`todo.md` at the root of a Space is your personal list. Every task line on it
is a todo, with or without a status, grouped by the heading above it.
`[status: todo]` anywhere else makes a todo too. Everything else is an agent
card.

## TODAY (`SPC 5`)

The start screen: this Space's todos first, then, for every Space, the Page
cards in the Board's Awaiting you column (a spec in draft, a ticket in
review, a grill round with open questions, a Page with `status:
awaiting-you`), each with the Board's action ("Answer 3 questions",
"Approve spec", "Review TICK-011"; a grill round titled after its plan),
and the agent cards that are Awaiting you, In progress or Blocked, then
recent Pages. `<cr>` on a Page card opens the Page.

| Key | Does |
|---|---|
| `j` `k`, `<cr>` | move, open |
| `a` or `t` | add a todo to this Space's `todo.md` |
| `x` | tick or untick |
| `>` | push it to tomorrow (sets `[due: …]`) |
| `P` | make a plan: an Inbox Page from the Plan template; the todo is ticked and links to it |
| `G` | grill with Claude: makes the plan if needed and copies `/sw:grill "<path>"` |
| `n` | new Page |

Todos with no due date, or due today or earlier, are today's; later ones are
upcoming. The sidebar (`SPC e`) has **Lists** (every Space's `todo.md`, then
upcoming todos) and **Done** (todos ticked today).

Next: [Links and Copy for Claude](07-links-and-copy-for-claude.md).
