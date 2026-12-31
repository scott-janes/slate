# TODAY and capture

TODAY is the start screen: your todos, and what is waiting on you in every
Space.

## TODAY

The top line gives the date and the counts (its awaiting count is this
Space's Board, as the status bar's), with **New Page**, **Add todo** and
**Capture**. Below it:

1. **Todos**: this Space's `todo.md`, due today or earlier, grouped by the
   heading above them. Each open one has **▶ Plan it**.
2. **Awaiting you**: the Board's Awaiting you cards from every Space, each
   with its action ("Answer 3 questions", "Approve spec"); a click does it.
3. **Doing / Blocked**: the cards in Doing or Blocked, each with its **▶**
   next step. A ticket being built shows what its agent is doing
   (**working**, **waiting**) instead, as on the Board; one in Doing with
   no agent heard offers **Build anyway**. Rows mark only **P1**; a long
   title takes two lines.
4. **Harpoon**, once you have pinned a Page.
5. Recent Pages.

On a todo:

| Key | Does |
|---|---|
| `a` | add a todo |
| `x` | tick it, or untick it |
| `T` | push it to tomorrow (sets `[due: …]`) |
| `P` | make it a plan in the Inbox (as **▶ Plan it**); the todo is ticked and links to it, and a toast's **Open plan** opens it, typing under `## Problem` |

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

On a Linux desktop that uses Wayland, apps often can't take a shortcut from
other apps. There, add a custom shortcut in the desktop's own keyboard
settings that runs `slate capture`: it opens the same window, and starts
slate if it isn't running.
