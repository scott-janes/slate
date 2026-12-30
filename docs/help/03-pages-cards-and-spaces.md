# Pages, cards and Spaces

Everything slate shows is a plain `.md` file in a folder you own. slate
never reformats a file: an edit changes only the line or key it is about.

## Spaces

A **Space** is a folder of markdown files, and each window shows one.
`~/chalk` is the default Space: the sw skills write there, and quick
capture adds to it. `⌘⇧O` switches Space, or adds a folder as one.

## Pages and frontmatter

A **Page** is one `.md` file, named by its path without `.md`
(`projects/slate/plans/2026-12-24-v1/plan`). Its title is its first
heading. It may start with **frontmatter**, between two `---` lines:

```markdown
---
type: plan
status: awaiting-you
stage: grilled
size: small
project: word-count
---
```

- `type:` says what it is: `plan`, `grill-round`, `spec`, `ticket`,
  `review`, `note`, …
- `status:` is its Board column, one word per column and the same for
  every type: `awaiting-you`, `todo`, `doing`, `blocked`, `done`. None
  is To do.
- `stage:` is how far it has got, never its column: a plan goes `draft`
  → `grilling` → `grilled` → `specced`, a spec `draft` → `ready`.
- `size:` (`small` or `large`, set by the grill) picks a grilled plan's
  next step: a small one is built straight away, a large one is specced.
- `project:` and `priority:` (1 to 3).

WRITE hides the frontmatter and shows it as pills in the header: type,
status, stage, project and priority. Click one to change it: **type** picks
plan, spec, ticket or note; **stage** picks from the type's lifecycle (a
plan's draft, grilling, grilled, specced; a spec's draft, ready) and hides
while it is draft; **project** runs Move to project on a plan or an Inbox
Page, and a plan moves with its folder. **Frontmatter** (`zf`) shows the
YAML. A deep path in the header shows its first folder and last two parts;
click **…** for the rest.

## Cards and tasks

A **card** is a Page on the Board: a plan, spec, ticket, grill round, or
any Page with a `status:` ([The Board](04-the-board.md)). A **task** is a
task line with a status; on `todo.md` every task line is a todo:

```markdown
* [ ] Review the spec [status: awaiting-you] [priority: 1]
```

Ticking a task adds `[done: YYYY-MM-DD]`.

## Where Pages go

| What | Where |
|---|---|
| your todos | `todo.md` at the Space's root |
| a new plan, a captured note | `inbox/`: **No project** on the Board |
| a project's plans | `projects/<project>/plans/<date>-<name>/plan.md`, with `grill/`, `spec/`, `tickets/` and `reviews/` beside it |
| which repo a project is | the table in `_config.md` at the Space's root |

A plan with no project moves into one when it is grilled, or when you
pick **Move to project…** (`f`) on it. Its whole folder moves, links and
all, and `project:` is set.

## Links

- `[[wiki links]]` name a Page by its path; type `[[` for suggestions. A
  link to a Page that isn't there yet shows dotted. `gd` follows a link.
- The sidebar's **Backlinks** lists the Pages linking to the open one,
  each with its title and the linking line. Below, **Unlinked mentions**
  lists the lines in other Pages that name its title (its first
  heading, in any case) without linking it; **link it** turns one into
  `[[<path>|<the text as written>]]`, and it moves up to the backlinks.
  Mentions in links, code and frontmatter don't count.
- **Copy link** (`SPC y y`) copies the Page's `slate://` link. It names
  the Page by a `uid:` slate adds once, so it survives a rename or a move.
- Paste or drop an image into a Page: slate saves it beside the Page in
  `assets/` and links it.
- A line `<!-- claude: ask for a repro first -->` is an instruction for
  the agent about that Page. The preview hides it; the skills follow it.
