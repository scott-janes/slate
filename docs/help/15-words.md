# Words

The words slate uses, and how it writes keys.

## Keys

Keys are written the way Vim writes them, except the few that work
everywhere in slate, which are written as on your keyboard.

- `<cr>` is Return, `<esc>` is Escape, `<tab>` is Tab, `<bs>` is Backspace.
- `<c-x>` is X pressed while you hold Control; `<c-s>` is S with Control.
- `SPC` is the space bar. `SPC f f` means press space, then f, then f.
  Space starts the **leader** keys, which work in NORMAL (below).
- `⌘` starts the shortcuts that work anywhere in slate, even while you
  type: hold it and press the next key. `⌘P` finds a Page and `⌘,` opens
  Settings.
- One letter, such as `a` or `P`, is that key alone (a capital means with
  Shift). Two, such as `gd`, are pressed one after the other.

Every button shows its key. `?` lists them all, outside the editor (F1
anywhere).

## NORMAL and INSERT

With **Vim keybindings** on (Settings → Editor, on by default), the editor
has two modes, shown at the bottom left:

- **NORMAL**: keys move around and run commands instead of typing. slate
  starts here, and the leader keys work here.
- **INSERT**: keys type text. Press `i` to start typing where the cursor is,
  and `<esc>` to go back to NORMAL.

Turn Vim keybindings off and the editor types like any other: no modes
and no leader. `⌘P`, `⌘⇧P` and the buttons still reach everything.

## Terms

**Space**: a folder of markdown files slate opens; each window shows one.
`~/chalk` is the default.

**Page**: one markdown file in the Space, named by its path without `.md`.

**uid**: a short random id in a Page's frontmatter (`uid:`). Links that use
it keep working when the Page moves or is renamed.

**card**: a Page on the Board: a plan, spec, ticket, grill round, or any
Page with a `status:`.

**task**: a line such as `- [ ] Call the bank [status: todo]`, or any task
line on `todo.md`. It shows on the Board and in TODAY.

**checklist line**: a `- [ ]` line with no status, outside `todo.md`. It
is part of its Page, not a task.

**status**: a card's Board column, in its frontmatter: Awaiting you, To do,
Doing, Blocked or Done. Only the status decides the column.

**stage**: how far a plan or spec has got (a plan: draft, grilling,
grilled, specced). It shows as a pill, never as a column.

**plan**: a `plan.md` saying what to build and why, in its own folder with
everything that follows from it.

**spec**: what a bigger plan builds and how it is tested, before tickets.

**ticket**: one change of a spec, built and reviewed on its own.

**wave**: a plan's open tickets that can be built side by side. Wave 1
waits on nothing still open; wave 2 waits only on wave 1, and so on.

**grill**: questions about a plan, one round at a time, until it is clear
enough to build.

**grill round**: one Page of those questions, each with a suggested answer
to accept or change.

**Inbox**: the `inbox/` folder, where new ideas and captures land.

**No project**: an Inbox Page that no project holds yet; Move to project
files it.

**backlink**: a link to the open Page from another Page.

**unlinked mention**: the open Page's title on another Page, outside a
link; "link it" turns it into one.

**sw skills**: the workflow commands slate ships for Claude Code
(`/sw:grill`, `/sw:build`, …).

**session**: an agent's conversation, kept so the next run on the same
plan or Page remembers it.

**leader**: the keys that start with `SPC`.
