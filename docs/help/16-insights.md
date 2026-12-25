# INSIGHTS

INSIGHTS (`SPC 4`) is dashboards, kept apart from your plans. Every number
comes from your Spaces as they are and from their git history: nothing is
tracked on the side, and INSIGHTS writes nothing except the weekly review.

## The six tiles

1. **Cards done per day**: Cards with a Done date in the range, one bar a
   day (today's in green), with the total, the daily average and the best
   day.
2. **Cycle time**: for Page cards Done in the range, the days from the
   first commit that put them in progress to the last that put them in
   Done. Median and p90, the last six weeks' medians as bars, and the change
   since six weeks ago.
3. **Grill rounds answered**: rounds answered in the range against those
   still open, questions answered, suggestions accepted, and the average
   time from a round's first commit to its answer.
4. **Claude vs you edits**: lines added and removed in `slate (claude):`
   commits against `slate:` ones, for all Pages, plans (with specs and grill
   rounds), tickets and the rest. Changes made outside slate count for
   nobody.
5. **Stale Cards**: open Cards whose Page hasn't changed for 7 days or
   more, oldest first.
6. **Per project**: open, in progress, blocked and done in the range, per
   project, with the total.

"Cards" here are agent work: Page cards and task lines with a status, not
your todos. Grill rounds have their own tile, so they aren't counted as
Cards done, in cycle time or per project. A Space that isn't a git
repository has no cycle time or edits.

Every chart has a text version for screen readers (its label lists the
numbers).

## Keys and clicks

| Key | Click | Does |
|---|---|---|
| `1`-`6` | | picks a tile |
| `<cr>` | a tile | drills in: the tile with the Cards or Pages behind it |
| `j` / `k` | | moves through them (drilled in) |
| `<cr>` | a row | opens it in WRITE at its line (`<C-o>` comes back) |
| `gp` | **to PLAN** | the Board |
| `<esc>` | **Overview** | back to every tile |
| `[` / `]` | the **7d 14d 30d 90d** buttons | a shorter or longer range |
| `R` | the refresh button | reads everything again |
| `W`, `SPC t w` | **Weekly review** | writes this week's review page |

A stale Card on the Overview opens with a click straight from its tile. An
item in another Space opens in that Space's window.

## The sidebar

`SPC e` shows the dashboards (Overview, one per tile, and Weekly review),
the range and the Spaces: **all Spaces**, or one of them. Click a row or
press `<cr>` on it; `[` `]` and `R` work there too.

## The weekly review

`SPC t w` (or **Weekly review** in INSIGHTS or its sidebar) writes
`reviews/weekly/<YYYY>-W<NN>.md` in this window's Space, for the ISO week
holding today: the week's Cards done, grill rounds answered, Pages created
and Claude's and your changed lines, then a **Notes** section for you. It
is a normal Page: edit it as you like. It is written once; running it again
opens the page as it is, never over your edits. `/sw:retro` can read it
(`type: review`, `review: weekly`).
