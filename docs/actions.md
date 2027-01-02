# Actions: every key and where it is clicked

The audit for TICK-028 ("every shortcut can also be clicked"). One row per
key or binding: the action id it runs (as `lib/actions.ts` names it), what
it is called, where it could be clicked before TICK-028, and the gap that
was closed. Keys are the defaults; leader keys follow `[keys]` and are
written `SPC …`.

Places, as the registry names them:

| Place | What it is |
|---|---|
| `palette` | A command in the palette (`SPC :`, ⌘⇧P) |
| `which-key` | An entry in the which-key panel (clicking it runs it) |
| `title-bar` | The title bar: mode tabs, Space, Help, Settings |
| `status-bar` | The status bar: the mode block (mode menu) and the branch (history menu) |
| `write-header` | WRITE's header buttons |
| `sidebar-tabs` | The sidebar's source tabs and rail icons |
| `sidebar-header` | A button in the sidebar's header (add, …) |
| `footer` | A key hint in a footer or hint line (clicking it presses the key) |
| `row` | The row, card, tile or item itself (click, double-click or hover) |
| `button` | A visible button on the screen or dialog |
| `card-menu` | The right-click menu on a Board card |
| `tree-menu` | The right-click menu on a sidebar row (Files, Buffers, Git, Pins, Backlinks, Similar) |
| `editor-menu` | The right-click menu in the editor |
| `hunk-menu` | The right-click menu on a REVIEW hunk |
| `grill-menu` | The right-click menu on a grill question |
| `today-menu` | The right-click menu on a TODAY row (TICK-033) |
| `pane` | Clicking into the pane gives it focus |

Totals (from the registry, `app/ui/src/lib/actions.ts`): see the end. "Left as keys only" lists what is deliberately out of scope, and why.

## Window and leader (`SPC`, `LeaderAction` in slate-core)

| Key | Action | Label | Click before | Gap → closed by |
|---|---|---|---|---|
| `SPC e` | `toggle-tree` | Sidebar | rail icons (expand only) | no collapse button → sidebar header `«` button, palette |
| `SPC f f` / ⌘P | `quick-switcher` | Quick switcher | palette | none on screen → title bar search button |
| `SPC f g` | `search` | Search all Pages | palette | → title bar search menu |
| `SPC f b` | `recent-pages` | Open or recent Pages | palette | → title bar search menu |
| `SPC f r` | `resume-search` | Resume last search | palette | → title bar search menu |
| `SPC g g` | `history` | History | palette | → status bar branch menu |
| `SPC g s` | `sync` | Sync | palette | → status bar branch menu, History's Sync button |
| `SPC q` | `close-page` | Close Page | palette | → WRITE header ×, editor menu |
| `SPC b b` | `board` | Board | palette, BOARD tab | — (mode tab) |
| `SPC b t` | `today` | Today | palette, TODAY tab | — |
| `SPC p` / ⌘\ | `toggle-preview` | Toggle preview | layout buttons | — (Editor / Split / Preview) |
| `SPC c` | `copy-for-claude` | Copy for Claude | Run menu, palette | → WRITE header copy menu, card menu |
| `SPC y y` | `copy-link` | Copy link | palette | → WRITE header copy menu, editor menu, tree menu, card menu |
| `SPC y f` | `copy-file-ref` | Copy file:line reference | palette | → editor menu, copy menu |
| `SPC y c` | `copy-code` | Copy selection as code block | palette | → editor menu, copy menu |
| `SPC 1`–`4` | `mode-write` `mode-plan` `mode-review` `mode-today` | WRITE … TODAY | mode tabs, palette | — (also the status bar mode menu; `mode-plan` also the status bar's `N awaiting · M doing`, TICK-033) |
| `SPC t i` | `mode-insights` | Insights | mode tab `4 Insights` (until TICK-035) | no tab (TICK-035) → palette "Insights", Settings → Insights "Open Insights" |
| `SPC z` | `zen` | Zen | palette | → WRITE header zen button |
| `SPC :` / ⌘⇧P | `command-palette` | Command palette | — | → title bar palette button, status bar mode menu |
| `SPC h a` | `harpoon-add` | Pin this Page | palette | → WRITE header pin button, editor menu, tree menu |
| `SPC h h` | `harpoon-menu` | Pins menu | palette | → Pins tab header, TODAY's Harpoon heading |
| `SPC h 1`–`4` | `harpoon-1` … `harpoon-4` | Pin 1–4 | Pins tab rows, TODAY Harpoon | — (rows) |
| `SPC n t` | `new-from-template` | New from template | palette | → sidebar add menu |
| `SPC n T` | `new-template` | New template | palette | → sidebar add menu |
| `SPC ,` / ⌘, | `settings` | Settings | title bar gear | — |
| `SPC ?` / F1 | `help` | Help | — | → title bar Help button |
| `SPC a a` / ⌘↵ | `agent-run` | Run with the default agent | Run button, card ▶ | — |
| `SPC a s` | `agent-pick` | Run with an agent… | Run menu | — |
| `SPC a o` | `agent-run-options` | Run with options… | Run button's ▾ on a plan, WRITE's ⋯ | — (TICK-008, parallel ticket runs) |
| `SPC a p` | `agent-panel` | Agent panel | — | → WRITE header Run menu "Agent panel", status bar mode menu |
| `SPC g d` | `diff-inline` | Diff inline / side by side | — | → REVIEW header segmented Inline / Side by side, a code review's header columns button |
| `SPC g v` | `review-style` | Code review as Diff / Hunks / Tour | — | → a code review's header Diff / Hunks / Tour |
| `SPC t w` | `weekly-review` | Weekly review | INSIGHTS button, sidebar row | — (also TODAY's button and Settings → Insights, TICK-035) |
| `SPC =` | `format` | Format Page | WRITE header brush | — |
| ⌘⇧Space | `quick-capture` | Quick capture | — | → TODAY "Capture" button, palette |
| ⌘⇧O | `switch-space` | Switch Space | title bar Space | — |
| `<C-o>` | `jump-back` | Back to the mode a view opened the Page from | — | → WRITE header "‹ BOARD" back button |
| `<C-h/j/k/l>` | `focus-pane` | Focus the pane left/below/above/right | `pane` | — (clicking a pane focuses it) |
| `?` (views, sidebars) | `help` | Help (every key) | — | → `? more` footer hint is clickable |
| `<` `>` (sidebar) | `sidebar.source` | Previous / next source | tabs (overflowed off-screen) | Similar unreachable → icon tabs with tooltips, all visible |
| leader `<esc>` `<bs>` | `which-key.close` / `.back` | Close / back | — | → which-key footer hints clickable |

## Board (`BOARD_KEYS`, `CARD_KEYS`, card menu)

| Key | Action | Label | Click before | Gap → closed by |
|---|---|---|---|---|
| `h` `l` | `board.column` | column | card click selects | footer not clickable → footer |
| `j` `k` | `board.card` | card | card click | → footer |
| `v` | `board.view` | view | Filters popover select | hidden in a popover → header segmented Agent / Personal / All; TICK-035: Filters' segmented switch, and the view chip |
| `a` | `board.add` | add | — | → header "+ Add" button |
| `/` | `board.filter` | filter | Project select | — (TICK-035: the Filters button; `/` opens it on the project) |
| `D` | `board.done` | Done window | Done select | — (TICK-035: in Filters, and the Done chip, which opens Filters on it; its × removes it) |
| `r` | `board.recent` | recent | — | → header "Recent" toggle; TICK-035: Filters' Recently modified toggle, and its chip |
| `u` | `board.unfiled` | no project | Filters checkbox | — (and its chip, TICK-035) |
| `z` | `board.density` | compact cards | — | → the header's "Compact" toggle (TICK-033) |
| `<cr>` | `card.open` | open | card click, menu | — |
| `R` | `card.run` | run | ▶ on the card, menu | the card's ▶ (final review: `SPC a a`/`⌘↩` in BOARD run it too); on a card the review gate holds, its **Review first** opens REVIEW |
| `.` | `card.menu` | menu | right-click | menu now opens at the pointer, shared component |
| `>` | `card.next` | next state | — | → card menu "Next state" |
| `m h/l` | `card.move` | move | drag | → card menu "Move left / right" |
| `p 1/2/3` | `card.priority` | priority | menu | — |
| `x` | `card.tick` | tick | menu | — |
| `P` | `card.plan` | make plan | a todo card's **▶ Plan it** | → card menu (todos) |
| `G` | `card.grill` | grill with Claude | — | → card menu (todos) |
| `f` | `card.file` | move to project | "No project" pill (text) | → card menu, pill is a button |
| `i` | `card.pipeline` | pipeline | — | → header Pipeline button, card menu |
| `s` | `card.stack` | stack | — | → header Stack button, card menu |
| menu `r` | `card-menu.run` | Run: step | ▶ on the card | the card's labelled "▶ <step>" button, always shown (TICK-031) |
| menu `B` | `card-menu.anyway` | Build anyway | — (TICK-004) | the card's menu, the WRITE Run button's ▾ and a TODAY Doing row's button, on a ticket in Doing with no agent heard (the in-progress guard) |
| menu `S` | `card.sessions` | Sessions… | menu | — |
| menu `y` | `card.copy-link` | Copy link | — | new in the card menu |
| menu `c` | `card.copy-for-claude` | Copy for Claude | — | new in the card menu |
| `<esc>` | `board.close` | close split | "Back to the Board" text | → it is a button |

An expanded plan card's selected row (`PLAN_ROW_KEYS` in `lib/plan/planTickets.ts`, TICK-038):

| Key | Action | Label | Click before | Gap → closed by |
|---|---|---|---|---|
| `R` | `plan-row.build` | build | — (only the plan card's ▶) | → the row's compact **▶ R** in its right-hand slot (selected or hovered row) |
| `W` | `plan-row.worktree` | build in a worktree | — (TICK-005) | the row's **▶ W** in the same slot, on a ready ticket while another of its plan builds in the checkout; the WRITE Run button's ▾ offers it too |
| `<cr>` | `plan-row.open` | open (a blocked row: go to what it waits on) | row click | → the row's title (a button, tooltip "Open TICK-NNN (<cr>)"); a blocked row's `waits on TICK-NNN` |
| `l` `h` | `plan-row.done` | show or fold done | — | → a click on `N done ▸` |
| `<cr>` on `+N more` | `card.pipeline` | pipeline | — | → `+N more · Pipeline i` is a button |

Pipeline / stack (`PIPELINE_KEYS`, `STACK_KEYS`): `h l` stage, `j k` page or
ticket, `<cr>` open, `i` `s` switch (segmented buttons), `o` open PR, `r`
refresh, `<esc>` Board. Before: rows, the segmented switch. Gap: footer, `o`,
`r`, `<esc>` → footer hints clickable, "Board" a button.

Spec approval: `a` approve, `e` edit, `<esc>` back. Before: buttons for `a`
and `e`. Gap: `<esc>` → "Back to the Board" button.

## Grill (`GRILL_KEYS`: BOARD's full-view round and WRITE's grill form)

| Key | Action | Label | Click before | Gap → closed by |
|---|---|---|---|---|
| `]q` `[q` `<c-n>` `<c-p>` | `grill.next` / `grill.prev` | next / prev question | question click, Skip | → footer, grill menu |
| `1`–`3` | `grill.option` | pick an option | option buttons | — |
| `i` `a` `<cr>` | `grill.answer` | answer | answer box click | → footer |
| `o` | `grill.reopen` | reopen | Reopen button | → grill menu |
| `l` `<cr>` (on an answered question, WRITE's form) | `grill.expand` | open up an answered question | the folded line | — |
| `gn` | `grill.copy-next` | copy next | Copy next button | — |
| `<c-s>` | `grill.save` | save | Save and next | — |
| `<c-y>` | `grill.accept` | accept suggestion | Accept suggestion | → grill menu |
| `<c-c>` | `grill.rephrase` | rephrase | Ask Claude to rephrase | → grill menu |
| `<c-cr>` | `grill.send-answers` | send answers | Send answers | — |
| `<esc>` | `grill.leave` | back to the Board | text only | → button, footer |

Right-click on a question: accept, skip, rephrase, reopen (new: `grill-menu`).

## REVIEW (`VIEW_KEYS`, `CHANGED_KEYS`, `HISTORY_KEYS`)

| Key | Action | Label | Click before | Gap → closed by |
|---|---|---|---|---|
| `]c` `[c` | `review.next-hunk` / `prev-hunk` | next / prev hunk | — | → hunk float, hunk menu, header ↑ ↓ |
| `ga` | `review.accept-hunk` | accept | — | → header Accept, hunk float, hunk menu |
| `gr` | `review.revert-hunk` | revert | — | → header Revert, hunk float, hunk menu |
| `gA` | `review.accept-file` | accept file | — | → header "Accept file", hunk menu |
| `A` | `review.accept-all` | accept all | — | → header "Accept all" |
| `]g` `[g` | `review.next-file` / `prev-file` | next / prev file | Changed rows | → sidebar footer |
| `R` | `review.restore` | restore | Restore button | — |
| `<esc>` | `review.back` | back | Back button | — |
| `gm` | `review.mark-done` | mark done | Mark done button (a ticket in review) | — |
| `<cr>` | `review.open` | diff / show commit | rows | — |
| `gr` (Changed) | `review.revert-file` | revert | — | → sidebar footer |
| `P` | `review.push` | push | Push button | — |
| `SPC g d` | `diff-inline` | inline / side by side | text only | → header segmented |
| `gR` `gK` | `review.conflict-reload` / `conflict-keep` | reload from disk / keep my edits | Conflict Compare's header buttons | — |

A code review (`CODE_KEYS`, in REVIEW while one is open):

| Key | Action | Label | Click |
|---|---|---|---|
| `]c` `[c` | `code-review.next-hunk` / `prev-hunk` | next / previous hunk | header ↑ ↓ |
| `]f` `[f` | `code-review.next-file` / `prev-file` | next / previous file | header ‹ ›, the file list's rows (by commit, its commits too) |
| `j` `k`, arrows | `code-review.next-line` / `prev-line` | next / previous line | a click on the line |
| `c` | `code-review.comment` | comment on the line | the line's + button |
| `C` | `code-review.comment-file` | comment on the file | the file header's Comment |
| `v` | `code-review.viewed` | viewed | the tick in the file list and the file header |
| `gk` `gx` | `code-review.keep` / `dismiss` | keep / dismiss check's finding | the finding's Keep and Dismiss |
| `SPC g d` | `diff-inline` | inline / side by side | header Side by side |
| `1` `2` `3`, `SPC g v` for the next | `code-review.style-diff` / `style-hunks` / `style-tour` | Diff / Hunks / Tour | header Diff / Hunks / Tour (with no tour, Hunks instead, which says so; with another model set to write tours, Tour, which has **Write the tour**, a click only) |
| `gw` | `code-review.range` | since my last review, or whole | header Since my last review / Whole |
| `gc` | `code-review.by-commit` | by file, or by commit | header By file / By commit (not in the Tour, which says so) |
| `gd`, a cmd-click on a name | `code-review.definition` | go to definition | Go to definition, in what hover shows |
| `gA` | `code-review.approve` | approve | header Approve |
| `gR` | `code-review.request-changes` | request changes | header Request changes |
| `<esc>` | `code-review.back` | back to the Pages | header Back |

In Hunks these work too, the moves over the changes in its order (a square of
the strip goes to one), `C` from its file's header, and `HUNKS_KEYS`, each a
button under the code (`c` too):

| Key | Action | Label | Click |
|---|---|---|---|
| `a` | `code-review.fine` | fine, and on to the next hunk | Fine |
| `n` | `code-review.nit` | nit on the line | Nit |
| `s` | `code-review.skip` | skip, and on to the next hunk | Skip |
| `u` | `code-review.undo` | undo the last fine or skip | Undo |
| `e` | `code-review.more-context` | more lines around the hunk | More lines |
| `f` | `code-review.in-diff` | this hunk in Diff | Show in Diff |

In the Tour `j` `k` are `TOUR_KEYS` and the arrows alone go over the lines; `n`
and the rest work too, the moves over the changes of the step:

| Key | Action | Label | Click |
|---|---|---|---|
| `j` `k` | `code-review.next-step` / `prev-step` | next / previous step | Next / Previous under the step (a number at the top goes to one) |

In a file `gd` opened (`FILE_KEYS`) only `gd` and `<esc>` (its header's Back,
to what was there before) work; `j` `k` and the arrows scroll it.

Approve's question, when open comments hold it up (`APPROVE_KEYS`): `y`
`code-approve.approve` Approve anyway, `<esc>` or `n` `code-approve.cancel`
Cancel, each its button. A comment in it is a button that goes to it.

Request changes' box: ⌘↵ sends, `<esc>` closes it and keeps the note, each its
button. When no agent was started, **Copy prompt** is a button only and `<esc>`
or Close closes that dialog.

In the comment box ⌘↵ saves, `<esc>` closes it and ⌘I makes it a nit, each a
button too. A
comment on the whole change, Reply, Resolve, and the links to check's report and
the next finding under the file list are buttons only.

The conflict banner (`CONFLICT_KEYS`, in the editor while "changed outside
slate" shows): `gd` `conflict.compare`, `gR` `conflict.reload`, `gK`
`conflict.keep`, each a banner button with its key. Without the banner,
`gd` follows a link and `gR` `gK` do nothing.

## INSIGHTS (`OVERVIEW_KEYS`, `DRILL_KEYS`, `SIDEBAR_KEYS`)

Every action already had a click (TICK-020: tiles, items, range buttons,
Refresh, Weekly review, Back, to BOARD). Gap: the footer hints → clickable.

## TODAY (`TODAY_KEYS`, items, `TODAY_SIDEBAR_KEYS`)

| Key | Action | Label | Click before | Gap → closed by |
|---|---|---|---|---|
| `n` | `today.new-page` | new Page | — | → "New Page" button |
| `a` `t` | `today.add` | add todo | — | → "Add todo" button |
| ⌘⇧Space | `quick-capture` | capture | — | → "Capture" button |
| `j` `k` `<cr>` | `today.move` / `today.open` | move / open | rows | → footer |
| `x` `T` `P` `G` | `today.toggle` … `today.grill` | toggle / tomorrow / plan / grill | a todo's **▶ Plan it** (`P`) | → footer (on the item), the row's menu (TICK-033) |
| `R` | `today.run` | run next step | — | → the "▶ <step>" button on Doing rows (TICK-031) |
| ~~item keys~~ | — | — | — | removed in TICK-033: `j` `k` `<cr>` is TODAY's one scheme; `<cr>` (Open) is in the row's menu |
| sidebar `a` `x` `T` `<cr>` `d` | `today-sidebar.*` | add / toggle / tomorrow / open / delete | rows | → footer, sidebar header "+" |

## WRITE sidebar (`WRITE_KEYS`) and the other sidebars

| Key | Action | Label | Click before | Gap → closed by |
|---|---|---|---|---|
| `j` `k` | `write-sidebar.move` | move | rows | — |
| `a` | `write-sidebar.add` | new Page | — | → tree menu, sidebar header "+" |
| `A` | `write-sidebar.dir` | new folder | — | → tree menu, add menu |
| `r` | `write-sidebar.rename` | rename | — | → tree menu |
| `m` | `write-sidebar.relocate` | move | — | → tree menu |
| `d` | `write-sidebar.delete` | delete | — | → tree menu |
| `f` | `write-sidebar.file` | move to project | No project badge | → tree menu |
| `/` `<esc>` | `write-sidebar.filter` / `.clear` | filter | — | → footer |

BOARD sidebar (`PLAN_KEYS`: `a` ticket, `g` round, `s` state, `<cr>` open,
`h l` fold, `/` filter, `r` rename, `d` delete, `f` file, `R` run next
step): rows click
open/fold; the rest only keys → footer hints clickable and the tree menu on
its rows. REVIEW, INSIGHTS and TODAY sidebars: footers clickable. Agents
tab: rows.

## Overlays

| Where | Keys | Click before | Gap → closed by |
|---|---|---|---|
| Picker | `<c-j>/<c-k>` `<cr>` `<c-v>/<c-x>` `<tab>` `<c-q>` `<c-u>/<c-d>` `<c-s>` `<esc>` | results (click opens), mode toggle | footer → clickable |
| Harpoon | `j/k` `J` `K` `d` `<cr>` `1-4` `<esc>` | rows open | footer → clickable (`J` `K` `d` on the selected row) |
| Which-key | the next key, `<esc>`, `<bs>` | — | → entries and footer clickable |
| Sessions | `j k l h <cr> r t c d v q` | buttons for each | — (TICK-027) |
| Agent panel | `j k ⌃C N T S q` | buttons | footer → clickable |
| Run menu | `j k <cr> <esc>` | items | — |
| Run's project and repo picker | `<c-j>/<c-k>` `<cr>` `<c-n>` `<esc>` | rows, New project row, Choose / Save and run, Cancel / Back (TICK-031) | — |
| Switcher, Move to project, Quick capture, Prompt, Help, Keybindings | `<cr>` `<esc>` `<tab>` `[` `]` `/` | buttons for each | — |

## Left as keys only

These are text editing, not actions, and have their mouse equivalent in the
editor itself (selection, the cursor, the clipboard):

- Vim's own motions and operators in the editor, slate's mappings on them
  (`<C-d>`/`<C-u>` centred, `n`/`N` centred, visual `<` `>` `J` `K`,
  `sa`/`sd`/`sr` surround) and the markdown pairs. The editor menu covers
  the editor's app actions (`gd` open link, copy reference / code block /
  link, pin); `zf` (show or hide the frontmatter) is WRITE's Frontmatter
  pill.
- Typing in a field (`<cr>` saves, `<esc>` cancels) where the field has its
  own Save / Cancel buttons.

## Totals

From the registry (`allActions`, counted after TICK-028):

- **195 keyed actions**: 36 leader, 1 global (quick capture; the other four
  global shortcuts run leader actions), 10 window keys, and 148 in the
  views' tables (Board 9, card 11, card menu 11, Pipeline 5, Stack 6, spec 3,
  grill 11, WRITE sidebar 9, BOARD sidebar 11, TODAY sidebar 6, TODAY 8,
  Harpoon 7, agent panel 6, Sessions 9, REVIEW 11, Changed 5, History 3,
  INSIGHTS 5, drill-down 7, INSIGHTS sidebar 4, editor 1).
- **TICK-031 adds 6**: `today.run` and `plan-sidebar.run` (`R`), and Run's
  project and repo picker's 4 (`run-project.*`).
- **TICK-034 adds 1**: `editor.toggle-frontmatter` (`zf`), clicked as the
  WRITE header's Frontmatter pill.
- **TICK-038 adds 3**: an expanded plan card's row keys, `plan-row.build`
  (`R`, was `r` until TICK-037), `plan-row.open` (`<cr>`) and `plan-row.done` (`l`/`h`), clicked as
  the row's ▶ Build and Open buttons and `N done ▸`.
- **The final review adds 1**: `card.run` (`R`), clicked as the card's ▶
  and its menu's Run.
- **TICK-010 (v1.2) adds 5**: the conflict banner's `conflict.compare`,
  `.reload` and `.keep` (`gd` `gR` `gK`), and Conflict Compare's
  `review.conflict-reload` and `review.conflict-keep` (`gR` `gK`), each a
  button with its key.
- **TICK-005 adds 1**: `plan-row.worktree` (`W`), Build in a worktree,
  clicked as the row's ▶ W.
- **TICK-004 (parallel ticket runs) adds 1**: `card-menu.anyway` (menu
  `B`), Build anyway past the in-progress guard, clicked in the card's menu
  and the WRITE Run button's ▾.
- **TICK-008 (parallel ticket runs) adds 3**: the leader action
  `agent-run-options` (`SPC a o`, Run with options…, clicked in the Run
  button's ▾ on a plan and WRITE's ⋯), and its dialog's `run-options.run`
  (`<cr>`) and `run-options.cancel` (`<esc>`), each its button.
- **Gaps the audit found** (actions whose only place was a key): the footer
  hints, which-key entries, the card menu's move and copy items, the tree
  rows' rename/move/delete/file/pin/copy link, REVIEW's hunk keys and
  layout, grill's accept/skip/rephrase/reopen/save, the Board's view, add
  and recent, TODAY's add, capture and Harpoon menu, the status bar's mode
  and branch, the editor's `gd` and copies, `<C-o>` back, `?` and `F1` help,
  Find, and the Similar tab that scrolled off.
- **Left with no click place: 0.** `actions.test.ts` fails if a keyed action
  has no place, or a place in the UI names no action. Vim's motions and
  field typing stay keys only (above).
