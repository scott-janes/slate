# REVIEW and history

slate keeps each Space's history in git without you thinking about it.
REVIEW shows what changed outside slate (an agent, another editor, a `git
pull`), so you can keep or undo it a hunk at a time.

slate can push a Space's branch (`SPC g g`, then **Push**), and its core
can now `fetch`, compare with the upstream and fast-forward `pull` — the
Sync button and auto-sync come in a later version, so for now pull with
`git` in a terminal.

## Auto-commit

Once nothing has changed for 60 seconds, slate commits the Pages that
changed: `slate: 3 pages`. An agent's writes through slate are committed
as `slate (claude): …`, and changes from other apps as `slate (outside): …`.
Nothing else you staged is touched, and slate never pushes on its own.

A Space that isn't a git repository is never committed: REVIEW offers
**Make it a repository (git init)**.

## REVIEW

The sidebar's **Changed** list holds the Pages changed outside slate this
week. A change that only moves a card (its `status:`, `stage:`, `done:`,
`priority:` and the like) isn't listed. The list is grouped by plan, with
**Other** for Pages in no plan; a plan done more than a week ago drops
out.

A spec or ticket not yet done that changed outside slate (an agent,
another editor, a commit) waits for you here: until you accept its change,
its Board card (and its plan's) says **Review first** and it can't be
built or ticketed. Click **Review first** to open the change
here; on a plan's card, its first pending ticket or spec. A done ticket's
change (the Outcome a build writes; the code was reviewed in the build) is
listed here to read but holds nothing. A project turns this off with `off` in its `Review gate` column
in `_config.md`. The view shows a Page's diff, side by side or inline, against what
you last reviewed. The buttons above it, and a small float by the hunk in
hand, show these keys:

| Key | Does |
|---|---|
| `]c` | the next hunk |
| `ga` | accept it: the Page stays as it is |
| `gr` | revert it: slate writes the old lines back |
| `gm` | on a ticket in review: **Mark done** |

When every hunk is accepted or reverted, REVIEW moves to the next Page. If
the Page changes again later it comes back, diffed against what you
accepted.

## History

Under the diff, **History** lists the Page's commits: who made each (you,
the agent or someone else), its subject and its age. Click one to see what it
changed; **Restore** puts the Page back to it as a new commit, so nothing
is lost.

`SPC g g` opens the whole Space's log, with **Push** when there is a
remote.

## In the editor

WRITE's gutter marks lines that differ from the last commit. On a line
the agent wrote, a dim `Claude, 14m ago` follows the cursor.
