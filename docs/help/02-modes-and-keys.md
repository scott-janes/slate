# Modes and keys

slate is driven from the keyboard, Neovim style. The leader is `SPC`: it
works in Vim normal mode and, in the editor, in visual mode (so `SPC y f`
and `SPC y c` act on the selection), and outside text fields. Press `SPC` and wait a moment
for the which-key panel, which lists the keys that can follow.

## Click or key

Everything can be clicked or keyed, and both do the same thing:

- **Key hints** at the foot of a view or sidebar are buttons: click `r rename`
  and it does what `r` does, on the row you're on.
- **Right-click** a Board card, a TODAY row, a sidebar row, a line in the
  editor, a REVIEW hunk or a grill question for its menu. Each item shows its key; `j`/`k`
  move, `<cr>` runs, `<esc>` closes, or type the item's key.
- **Buttons** for the rest: the title bar's mode tabs, Find (the pickers) and
  Help; the status bar's mode block (modes, the palette, panels) and branch
  (History, REVIEW); WRITE's header (back, frontmatter pills, editor/split/preview, zen,
  pin, copy, more, close); the sidebar's source icons, filter, + and hide;
  REVIEW's hunk buttons and Inline / Side by side; the Board's Add, Compact
  and Filters (and its filter chips); TODAY's New Page, Add todo and Capture.
- **Which-key** entries (after `SPC`) are clickable too.

## The four modes

| Keys | Mode | What it is |
|---|---|---|
| `SPC 1` | WRITE | the editor and its preview |
| `SPC 2` | PLAN | the Board, with plans, grill rounds and tickets in the sidebar |
| `SPC 3` | REVIEW | what changed outside slate, a hunk at a time, and the history |
| `SPC 4` | TODAY | your todos and what is waiting on you |

The modes are the tabs in the title bar (`1 Write` … `4 Today`; click one or
press its keys); the open mode's tab is underlined in its colour.

**INSIGHTS** (the dashboards: work done, cycle time, grill rounds, Claude vs
you, stale work, projects) has no tab: open it with `SPC t i`, **Insights**
in the palette, or **Open Insights** in Settings → Insights. The weekly
review is `SPC t w`, TODAY's **Weekly review** button, or Settings →
Insights. The mode
also shows in the first block of the status line, in the same colour. A new
window starts in TODAY unless Settings says otherwise.

The right side of the status line says, in every mode, how much of this
Space's Board is waiting: `2 awaiting · 3 doing`. Click either to go to
the Board with that column selected (`SPC 2` goes to the Board too). With
nothing awaiting or doing, it says `SPC keys ? help` instead.

Each pane ends in one line of hints, its most used keys; `?` (outside a text
field) opens Help for the rest.

## Moving around

| Keys | Does |
|---|---|
| `SPC e` | open or close the sidebar (`<` `>` switch its lists) |
| `<C-h>` `<C-j>` `<C-k>` `<C-l>` | move focus between panes |
| `<C-o>` | back to the mode you opened a Page from |
| `SPC z` | zen: the text centred at 80 columns, nothing else |
| `SPC p` or `⌘\` | show or hide the preview |
| `SPC q` | close the Page |

## Finding things

| Keys | Does |
|---|---|
| `SPC f f` or `⌘P` | quick switcher (fuzzy, with a preview) |
| `SPC f b` | open and recent Pages |
| `SPC f g` | search all Pages: full text, with the matching line |
| `SPC f r` | resume the last search |
| `SPC :` or `⌘⇧P` | command palette: every built action, with its keys |
| `SPC h a` | pin the open Page (Harpoon) |
| `SPC h h` | the pins menu (`J` `K` reorder, `d` removes) |
| `SPC h 1`–`4` | jump to a pin |

In the picker, `<C-j>` `<C-k>` move, `<tab>` marks, `<C-q>` opens the marked
Pages as the Buffers list and `<C-u>` `<C-d>` scroll the preview. See
[Search](14-search.md) for what a search can say.

## Making things

| Keys | Does |
|---|---|
| `SPC n t` | new Page from a template (Plan, Spec, Ticket, …) |
| `SPC n T` | new template |
| `a` / `A` in Files | new Page / new folder |

## Copying

| Keys | Does |
|---|---|
| `SPC y y` | Copy link: the open Page's `slate://` link |
| `SPC y f` | the Page's absolute path and line, `…/plan.md#L12` (`#L12-L18` for a visual selection) |
| `SPC y c` | the selected lines as a code block headed `…/plan.md:12-18` |
| `SPC c` | Copy for Claude: the `/sw:` command for the open Page |

See [Links and Copy for Claude](07-links-and-copy-for-claude.md).

## History and review

| Keys | Does |
|---|---|
| `SPC g g` | the Space's history (REVIEW's History list) |
| `SPC g d` | REVIEW's diff inline or side by side |
| `SPC t w` | this week's review page (written once, then opened as it is) |
| `]c` `[c` `ga` `gr` `gA` `]g` | in REVIEW: next/previous hunk, accept, revert, accept the Page, next Page |

See [History and REVIEW](15-history-and-review.md).

## Running an agent

| Keys | Does |
|---|---|
| `SPC a a` or `⌘↵` | run the open Page's next `/sw:` step with the default agent |
| `SPC a s` | pick the agent (Claude Code or OpenCode), then run |
| `SPC a p` | the Agent panel: output, history, Stop `<c-c>`, New session, Open in terminal |

Copying still works the same: running is just another way. See
[Agents](13-agents.md).

## Help and settings

| Keys | Does |
|---|---|
| `SPC ?`, `F1`, or `?` outside a text field | this Help |
| `SPC ,` or `⌘,` | Settings |
| `⌘⇧O` | Space switcher (or click the Space's name in the title bar) |

Every leader binding can be changed in **Settings → Keybindings**; slate
refuses a binding that clashes with another or with one it reserves.

## In the editor

Vim behaves like the Neovim setup it is modelled on: `<C-d>` `<C-u>` and `n`
keep the cursor centred, visual `J` `K` move lines, `sa` then `b` `i` `c` `l`
surrounds with bold, italic, code or a link, `gd` follows a link, and the
unnamed register is the system clipboard. Paste (`⌘V`) or drop an image to
put it in the Page (see [Links and Copy for Claude](07-links-and-copy-for-claude.md)).

## Frontmatter pills

WRITE hides a Page's frontmatter, in the editor and the preview. The header
shows what matters in it as pills: **type**, **status**, **stage**,
**project** and **priority** (a plan, spec or ticket with no status or
priority shows **To do** and **No priority**). Click a pill for its menu:

- **status** moves the Page to another column and **priority** sets 1 to
  3, both as the Board does;
- **Edit in frontmatter** (on every pill) shows the YAML with the cursor
  on that key's line.

The **Frontmatter** pill, or `zf` in the editor, shows or hides the YAML.
Hidden, it is still in the file: line numbers count it, and `gg` goes to
the first line after it. To always show it, turn on **Settings → Editor →
Show frontmatter**.

Next: [From idea to done](03-from-idea-to-done.md).
