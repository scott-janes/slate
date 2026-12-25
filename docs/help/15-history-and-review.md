# History and REVIEW

slate keeps every Space's history in git without you thinking about it,
and REVIEW (`SPC 3`) shows what changed outside slate (Claude over MCP,
another editor, a `git pull`) so you can accept or undo it a hunk at a time.

## Auto-commit

Once nothing has changed for 60 seconds, slate commits the Pages that
changed: `slate: 3 pages`, with their paths in the commit's body. Only those
Pages are committed; anything else you have staged or changed by hand is
left alone. Quitting slate commits what is waiting.

`slate mcp` does the same for Claude's writes, as `slate (claude): 2 pages`,
and commits what is left when Claude Code disconnects. A change made
outside slate (vim, a sync tool) is committed as `slate (outside): …` a
little later, so Claude's own commit gets there first. Every commit skips
hooks and signing.

In Settings → Spaces → History you can change the quiet period (5 seconds
or more) and turn auto-commit off for a Space.

A Space that isn't a git repository is never committed. REVIEW offers
**Make it a repository (git init)**.

## REVIEW

The sidebar's **Changed** list holds the Pages changed outside slate in the
last week, grouped Today, Yesterday and Earlier. Each row shows when it
changed, its `+`/`-` line counts and its state: a dot for pending, a tick for
accepted, a cross for reverted. The view shows the Page's diff side by side
(what you last reviewed, or the commit before the change, on the left; the
file as it is now on the right), with the changed words highlighted.
`SPC g d` switches to an inline diff and back.

| Keys | Does |
|---|---|
| `]c` `[c` | next / previous hunk |
| `ga` | accept the hunk: the Page stays as it is |
| `gr` | revert the hunk: slate writes the old lines back, as your change |
| `gA` | accept the whole Page |
| `]g` `[g` | next / previous changed Page |
| `gm` | on a ticket in review: Mark reviewed (back to In progress, `state: doing`) |
| `gd` | on a ticket in review: Mark done (`state: done`) |
| `SPC g d` | inline / side by side |

The small float beside the hunk in hand shows these keys. In the Changed
list, `<cr>` diffs a Page, `ga` accepts it, `gr` reverts it and `A` accepts
every pending one. The status line shows how many are pending and which
file and hunk you are on.

When every hunk is accepted or reverted, the Page is done and REVIEW moves
to the next pending one. If it changes again later, it comes back as a new
round, diffed against what you accepted. What you have reviewed is kept in
`~/Library/Application Support/slate/<space>/review.json`, never in the
Space, so clearing Caches doesn't lose it.

On the Board, `<cr>` on a ticket in review opens it in REVIEW.

## History

Under the diff, **History** lists the open Page's commits: who made each
one (you, Claude, or the author of an outside commit), its subject and its
age. Click one, or `<cr>` on it, to see what that commit changed. `R`
restores the Page to that commit as a new commit, so nothing is lost.
`<esc>` goes back to the review.

`SPC g g` opens the whole Space's log in the sidebar's History list (`<cr>`
shows a commit, `R` restores, `P` pushes). When the repository has a remote,
a **Push** button sits above it. slate never
pushes on its own.

## In the editor

In WRITE, the gutter marks the lines that differ from the last commit: a
bar for added and changed lines, a small mark where lines were removed. On
a line Claude wrote, a dim `Claude, 14m ago` follows the cursor line.
