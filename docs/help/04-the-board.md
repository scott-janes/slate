# The Board

BOARD (`SPC 2`) is the Board: work that needs you or is moving, not every
file. Its five columns are **Awaiting you**, **To do**, **Doing**,
**Blocked** and **Done**, each the Page's `status:`.

## What is on it

- Plans, specs, tickets and grill rounds, and any Page with a `status:`.
- A plan's tickets are counted on its card ("17/25 done"), and its
  pipeline counts the same ones: those in its `tickets/` folder (a
  Page there with no frontmatter is a ticket in To do) and any with its
  `plan:`. A ticket is a card of its own only while it is Awaiting you,
  Doing or Blocked; it names its plan and sits right after the plan's card.
- A plan card's **▶ Build** names the ticket it will run ("Build TICK-036").
  While one of its tickets is building, it shows a greyed **Build** saying
  why (see [One ticket at a time](08-running-agents.md#one-ticket-at-a-time)).
- The header counts the Board: "12 open · 3 done".
- **Done** shows what was done this week (since Monday).
- A Page in the Inbox reads **No project · `f` to move**: **Move to
  project…** (`f`) files it.

A card shows its kind, its priority (a red **P1**, a quieter **P2** or
**P3**), a count with a bar ("2/5 criteria"), the title, project, agent and
age, and its stage. A Doing or Blocked card also shows how long it has been
there ("9d"): amber from 7 days, red from 14. A Blocked card reads
"blocked 3d", and "blocked 3d: <why>" when it was blocked with a reason
(the build gives one; MCP `set_page` takes `reason`). A column lists priority 1
first, then the cards that have waited longest.

## Awaiting you

Awaiting you means the agent is stopped until you act. Each card says its one
action, and `<cr>` (or a click) does it:

| Card | Action | Does |
|---|---|---|
| grill round | Answer 3 questions | opens the round |
| spec | Approve spec | opens the spec, with **Approve** and **Edit** |
| ticket | Review TICK-011 | opens it in REVIEW, with **Mark done** |
| plan, other Page | Review plan, Open page | opens it in WRITE |

A draft plan's card also has **▶ Grill**, to start the grill straight
from the Board.

TODAY lists the same cards, with the same actions.

## Next steps

A card whose next step is the agent's shows it as a button at its foot:
**▶ Write spec** on a large grilled plan, **▶ Build** on a small one,
**▶ Make tickets** on a spec. A click runs it with your default agent
([Running agents](08-running-agents.md)). With no agent set up the button
says so; Copy for Claude still works.

## A plan's tickets

`<cr>` on a plan card lists its tickets under it, open work first:
**Doing**, **Awaiting you**, **Next** and **Blocked**.

- The first in Next is marked **next**: what to build now.
- A blocked ticket says what it **waits on**; a click goes there.
- Each open ticket shows its **wave** (**W1**, **W2**, …): tickets in the
  same wave can be built side by side. **no wave** means a blocker is
  missing, in a loop, or itself has no wave; its tooltip says which.
- A row's title opens its ticket; the selected or hovered row shows
  **▶ R** (build) beside it.
- At most 8 open rows show; **+N more** opens the plan's pipeline.
- Done tickets fold into **31 done ▸**; a click shows them, and they stay
  open until slate quits.

## The header and Filters

The header has the title, the number of open cards, **Add**, **Compact**
(`z`: one line per card, its action as one word such as **Approve**) and
**Filters** (`/`). Filters holds the view
(Agent, Personal, All), project, Done window, kind, agent, Recently
modified and No project. Each filter that is set shows as a chip by the
title: click it to change that filter in Filters, or its **×** to take it
off.

Right-click a card for everything else, each item with its
key; [Reference: keys](12-reference-keys.md) has them all.
