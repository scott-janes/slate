# Todos and TODAY

`todo.md` at the root of a Space is your personal list. Every task line on it
is a todo, with or without a status, grouped by the heading above it.
`[status: todo]` anywhere else makes a todo too. Everything else is an agent
card.

## TODAY (`SPC 5`)

The start screen. One line at the top gives the date and the counts (done
today, awaiting you), with New Page, Add todo and Capture beside it. Below
it: this Space's todos first, then, for every Space, the
cards in the Board's Awaiting you column (a spec in draft, a ticket in
review, a grill round with open questions, a Page with `status:
awaiting-you`), each with the Board's action ("Answer 3 questions",
"Approve spec", "Review TICK-011"; a grill round titled after its plan),
and the agent cards that are Awaiting you, Doing or Blocked, then
recent Pages. `<cr>` (or a click) on a card does its action, as on
the Board: a grill round opens full screen, a spec opens to approve (`a`),
a ticket in review opens in REVIEW, a plan or other Page opens in WRITE.
`<esc>` comes back to TODAY from a round or a spec.

There is one way to move: `j` `k` and `<cr>`, or a click. A right-click on a
row opens its menu: Open, and on a todo Toggle, Tomorrow, Plan and Grill,
each with its key. The keys are also in the hint footer at the bottom.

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

## Quick capture (`⌘⇧Space`)

`⌘⇧Space` works from any app. It brings slate forward and opens a small
float that asks **Todo or Note?**. `Tab` switches between them, `<cr>` saves
and `<esc>` cancels. Before you save, the float shows where the line will go:

- **Todo** adds `* [ ] <text>` to the end of `todo.md`.
- **Note** makes a new Page in the Inbox, named after the text
  (`inbox/plan-a-csv-import.md`), with `type: note` and
  `stage: needs-triage`. A name that is already taken gets `-2`, `-3`, …;
  a Page is never written over. File it later with `f` or `/sw:grill`.

Both go to the **default Space**, whichever window you're in; the float names
the Space when it isn't this window's. It opens on the kind you saved last.
Change the shortcut in Settings → Keybindings (**Quick capture**).

Next: [Links and Copy for Claude](07-links-and-copy-for-claude.md).
