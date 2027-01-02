# Reference: keys

Every key slate has, by where it works. Everything here can be clicked too:
footer hints, menus and buttons show their keys. `?` outside a text field
opens this page. The leader is `SPC`, in Vim normal mode (and visual mode in
the editor) and outside text fields; press it and wait for which-key.
Leader keys and the global shortcuts can be changed in Settings →
Keybindings.

## Anywhere

| Keys | Does |
|---|---|
| `SPC 1` `SPC 2` `SPC 3` `SPC 4` | WRITE, BOARD, REVIEW, TODAY |
| `SPC t i` | INSIGHTS (no tab: also the palette and Settings → Insights) |
| `SPC t w` | this week's review Page |
| `SPC b b` `SPC b t` | the Board, TODAY |
| `SPC f f` or `⌘P` | quick switcher |
| `SPC f b` | open and recent Pages |
| `SPC f g` | search all Pages |
| `SPC f r` | resume the last search |
| `SPC :` or `⌘⇧P` | command palette |
| `SPC e` | the sidebar (`<` `>` switch its lists) |
| `SPC z` | zen |
| `SPC =` | format the Page (prettier: headings, lists, tables; the frontmatter stays as it is) |
| `SPC p` or `⌘\` | the preview |
| `SPC q` | close the Page |
| `SPC c` | Copy for agent |
| `SPC y y` | copy the Page's `slate://` link |
| `SPC y f` | copy the Page's path and line (a range in visual mode) |
| `SPC y c` | copy the selected lines as a code block headed with the path |
| `SPC h a` `SPC h h` | pin the Page; the pins menu |
| `SPC h 1` `SPC h 2` `SPC h 3` `SPC h 4` | open a pin |
| `SPC n t` `SPC n T` | new Page from a template; new template |
| `SPC a a` or `⌘↩` | run the Page's next step with the default agent (in BOARD: the selected card's, as `R`) |
| `SPC a s` | choose the agent, then run |
| `SPC a o` | Run with options… on a plan |
| `SPC a p` | the Agent panel |
| `SPC g g` | the Space's history |
| `SPC g s` | sync the Space: pull (fast-forward only), then push |
| `SPC g d` | REVIEW's diff, or a code review's, inline or side by side |
| `SPC g v` | a code review as Diff, Hunks or Tour, the next one |
| `SPC ,` or `⌘,` | Settings |
| `SPC ?` or `F1` | Help, at Start here |
| `⌘⇧O` | switch Space |
| `⌘⇧Space` | quick capture, from any app |
| `<c-h>` `<c-j>` `<c-k>` `<c-l>` | focus the pane left, below, above, right |
| `<c-o>` | back to the mode the Page was opened from |
| `<esc>` `<bs>` | close which-key; back a key |

## WRITE

| Keys | Does |
|---|---|
| `gd` | follow the link under the cursor |
| `zf` | show or hide the frontmatter |
| `gd` `gR` `gK` | while "changed outside slate" shows: Compare, Reload from disk, Keep my edits |
| `V` then `SPC y f` or `SPC y c` | copy lines for an agent |

Vim works as in Neovim: `<c-d>` `<c-u>` keep the cursor centred, visual `J`
`K` move lines, `sa` surrounds, and `gg` goes to the first line after the
frontmatter. `⌘V` pastes an image into the Page.

The sidebar (Files): `j` `k` move, `<cr>` opens, `a` new Page, `A` new
folder, `r` rename, `m` move, `f` move to project, `d` delete, `/` filter,
`<esc>` clears it.

## BOARD: the Board

| Keys | Does |
|---|---|
| `h` `l` `j` `k` | column, card (and an expanded plan's rows) |
| `<cr>` | the card's action; on a plan, show or fold its tickets |
| `R` | run the card's next step (its ▶) |
| `>` | next column |
| `m` then `h` or `l` | move the card a column |
| `p` then `1` `2` `3` | priority |
| `x` | tick or untick |
| `f` | move to project |
| `P` `G` | on a todo: make a plan; grill with Claude |
| `i` `s` | the plan's pipeline; its stack |
| `.` | the card's menu |
| `a` | add a card |
| `v` | view: Agent, Personal, All |
| `D` | Done window: this week, last week, all |
| `r` | Recently modified |
| `u` | only Pages with no project |
| `z` | compact cards |
| `/` | Filters |
| `<esc>` | back, or close |

On a row of an expanded plan: `R` builds it, `W` builds it in a worktree
(a ready ticket while another of the plan builds), `<cr>` opens it (a blocked
one: what it waits on), `l` `h` show or fold its done tickets. The card
keys that act on the plan (`x` `m` `p` `>` `.` `f`) wait until you fold it
with `h`.

The card's menu, while it is open: `<cr>` open, `1` `2` `3` priority, `a`
Awaiting you, `t` To do, `i` Doing, `b` Blocked, `x` tick, `r` run, `B`
Build anyway (a ticket in Doing with no agent heard), `S` sessions.

Pipeline: `h` `l` stage, `j` `k` Page, `<cr>` open, `s` stack, `<esc>` the
Board. Stack: `j` `k`, `<cr>` open, `o` open its PR, `r` refresh, `i`
pipeline, `<esc>` the Board. A spec to approve: `a` approve, `e` edit in
WRITE, `<esc>` back.

The sidebar (plans): `j` `k` move, `<cr>` open, `h` `l` fold, `a` new
ticket, `g` new grill round, `s` next status, `r` rename, `d` delete, `f`
move to project, `R` run next step, `/` filter, `<esc>` clears it.

## Grill rounds

| Keys | Does |
|---|---|
| `]q` `[q` | next, previous question |
| `1` `2` `3` | take that option |
| `i` | answer (`<cr>` saves, `<esc>` leaves the box) |
| `<c-s>` | save and go to the next open question |
| `<c-y>` | accept the suggestion |
| `<c-c>` | ask Claude to rephrase |
| `l` `<cr>` | open up an answered (folded) question in WRITE's form |
| `o` | reopen an answered question |
| `gn` | copy "next" for the agent |
| `<c-cr>` | Send answers (the fallback when Claude isn't waiting) |
| `<esc>` | leave |

## REVIEW

| Keys | Does |
|---|---|
| `]c` `[c` | next, previous hunk |
| `ga` `gr` | accept, revert the hunk |
| `gA` | accept the whole Page |
| `]g` `[g` | next, previous changed Page |
| `gm` | Mark done (a ticket in review) |
| `R` | restore the Page to the commit shown |
| `<esc>` | back |

The Changed list: `<cr>` diff, `ga` accept, `gr` revert, `A` accept all,
`]g` next. History: `<cr>` show the commit, `R` restore, `P` push, `S` sync.

In a code review:

| Keys | Does |
|---|---|
| `1` `2` `3` | as Diff, as Hunks, as Tour |
| `]c` `[c` | next, previous change, over every file |
| `]f` `[f` | next, previous file |
| `j` `k` or the arrows | next, previous line |
| `c` `C` | comment on the line, on the whole file |
| `v` | tick the file as viewed, or untick it |
| `gk` `gx` | keep, dismiss what check found on the line, else in the file |
| `⌘↩` `<esc>` | in a comment: save it, close it |
| `⌘I` | in a comment: mark it as a nit (`NBD:`), or not |
| `gw` | after a round: what is new since your last review, or the whole change |
| `gc` | by file, or by commit |
| `gd` or a `⌘` click | go to where the name is defined: with `gd`, the one you last pointed at on the line in hand. Then `<esc>` goes back, `j` `k` scroll |
| `gA` | approve: the ticket or plan goes to Done |
| `gR` | request changes: your open comments go back to the agent (`⌘↩` sends) |
| `y` `n` | with open comments: approve anyway, or not (`<esc>` too) |
| `<esc>` | back to the changed Pages |

In Hunks the same keys work, over the changes in its order, where `j` `k` stay
in the lines shown and `]c` after the last one gives the summary. These too:

| Keys | Does |
|---|---|
| `a` | fine, and on to the next |
| `s` | skip, and on to the next |
| `n` | a nit on the line; saving it, or a comment, goes on to the next |
| `u` | undo the last fine or skip, and return to it (a saved comment stays) |
| `e` | ten more lines on each side, again for more |
| `f` | show it in Diff |

In Tour `]c` and `]f` stay in the step shown, the arrows alone go over its lines,
`n` is a nit, and:

| Keys | Does |
|---|---|
| `j` `k` | next, previous step; after the last one, the summary |

## TODAY

| Keys | Does |
|---|---|
| `j` `k` `<cr>` | move, open or do the action |
| `a` | add a todo (`t` too) |
| `n` | new Page |
| `x` | tick or untick |
| `T` | push to tomorrow |
| `P` | make a plan |
| `G` | grill with Claude (copies the command) |
| `R` | run the row's next step |

The sidebar: `j` `k`, `<cr>`, `a` add, `x` tick, `T` tomorrow, `d` delete.

## INSIGHTS

`1` `2` `3` `4` `5` `6` pick a tile, `<cr>` drills in, `j` `k` move, `gp` to BOARD,
`[` `]` shorter or longer range, `R` refresh, `W` weekly review, `<esc>`
back to the overview.

## Pickers and panels

- Search and the quick switcher: `<c-j>` `<c-k>` move, `<cr>` opens,
  `<tab>` marks, `<c-q>` opens the marked as the Buffers list, `<c-u>`
  `<c-d>` scroll the preview, `<c-s>` text or semantic, `<c-c>` closes.
- Run's project and repo: `<c-j>` `<c-k>` move, `<cr>` choose, `<c-n>`
  new project, `<esc>` cancel.
- Pins menu: `j` `k`, `J` `K` reorder, `d` remove, `<cr>` or `1` … `4`
  open, `<esc>` close.
- Agent panel: `j` `k` runs, `<c-c>` stop, `N` new session, `T` open in
  terminal, `S` sessions, `q` close.
- Sessions: `j` `k`, `l` or `<cr>` show runs, `h` fold, `r` resume, `t`
  terminal, `c` make current, `d` forget, `v` conversation, `q` close.

## One key, one meaning

Keys mean the same thing everywhere they can in a mode. The pane with focus
(`<c-h>` … `<c-l>` move it) gets the key, so a sidebar and the view beside
it may use a letter differently, and modes may differ. These were changed
so no key means two things in one place:

| Key | Was | Now |
|---|---|---|
| `gd` in REVIEW | Mark done, beside `gm` Mark reviewed | gone: `gm` is Mark done, the one action on a ticket in review; `gd` only follows a link in the editor |
| `r` on an expanded plan's row | build it, or Recently modified on a row it couldn't build | `R` builds (as `R` runs the next step in TODAY and the plan sidebar); `r` is always Recently modified |
| `>` in TODAY's sidebar | tomorrow on a todo, else the next list | `T` is tomorrow, in TODAY and its sidebar; `>` always switches the list |

The same key differs between these, on purpose:

| Key | Where | Means |
|---|---|---|
| `>` | Board · sidebars | next column · next list |
| `r` | Board · sidebars · Sessions · Stack | Recently modified · rename · resume · refresh |
| `R` | REVIEW and History · INSIGHTS · elsewhere | restore · refresh · run or build |
| `a` | Board · plan sidebar · spec · elsewhere | add a card · new ticket · approve · add |
| `d` | sidebars, pins, Sessions | delete, remove, forget (always with a confirm or undo); the Board's Done window is `D` |
| `s` | Board · plan sidebar | stack · next status |
| `h` `l` | Board · plan rows and sidebar | column · fold and show |
| `P` | TODAY and Board · History | make a plan · push |
| `S` | History | sync with the remote |
| `T` | TODAY · Agent panel | tomorrow · open in terminal |
| `<c-c>` | grill · Agent panel · pickers | rephrase · stop · close |
| `t` | TODAY · card menu · Sessions | add a todo · To do · terminal |
| `i` | Board · card menu · grill | pipeline · Doing · answer |
