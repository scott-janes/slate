# TODAY and capture

TODAY is the start screen: your todos, and what is waiting on you in every
Space.

## TODAY

The top line gives the date and the counts (its awaiting count is this
Space's Board, as the status bar's), with **New Page**, **Add todo** and
**Capture**. Below it:

1. **Todos**: this Space's `todo.md`, due today or earlier, grouped by the
   heading above them.
2. **Awaiting you**: the Board's Awaiting you cards from every Space, each
   with its action ("Answer 3 questions", "Approve spec"); a click does it.
3. The cards in Doing or Blocked, each with its **▶** next step. Rows mark
   only **P1**.
4. Recent Pages.

On a todo:

| Key | Does |
|---|---|
| `a` | add a todo |
| `x` | tick it, or untick it |
| `T` | push it to tomorrow (sets `[due: …]`) |
| `P` | make it a plan in the Inbox; the todo is ticked and links to it |

Right-click a row for the rest, such as **Grill with Claude**, which makes
the plan if needed and copies the `/sw:grill` command.

A todo due later is **upcoming**: the sidebar's **Lists** shows it, with
every Space's `todo.md`; **Done** lists what was ticked today.

## Quick capture

`⌘⇧Space` works from any app. It asks **Todo or Note?** and shows where
the text will go before you save:

- **Todo** adds `* [ ] <text>` to the end of `todo.md`.
- **Note** makes a new Page in the Inbox named after the text, as a slug
  (`inbox/plan-a-csv-import.md`).

Both go to the default Space, whichever window you are in. The shortcut
is in Settings → Keybindings (**Quick capture**).
