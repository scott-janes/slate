# Getting started

slate is a keyboard-first markdown app for your notes, plans and the work you
do with Claude. Everything it shows is a plain `.md` file in a folder you own;
slate never reformats a file, and an edit changes only the line or key it is
about.

## Spaces

A **Space** is a folder of markdown files. Each window shows one Space.

- `⌘⇧O` opens the Space switcher. Type to filter, `<cr>` opens the Space in
  its own window, `⌘<cr>` in this one. **Add space…** picks a folder.
- Your default Space is `chalk` (`~/chalk`). The `/sw:` skills write their
  plans there, under `projects/`.
- The Space list lives in `~/.config/slate/config.toml`, beside your
  settings.

## Pages

A **Page** is one `.md` file, named by its path without `.md`
(`projects/slate/plans/2026-12-24-v1/plan`). A Page may start with
**frontmatter**, a block between two `---` lines:

```markdown
---
type: plan
status: awaiting-you
stage: draft
project: slate
---
# CSV import
```

`type:` says what the Page is (`plan`, `grill-round`, `spec`, `ticket`,
`review`, `note`, …) and its title is the first `# ` heading.

## Cards and tasks

A **card** is a Page on the Board: a plan, spec, ticket, grill round, or
any Page with a `status:` (see [The Board and cards](04-board-and-cards.md)).

A **task** is a task line with a status. You only type the status, and a
priority if you want one; slate works out the rest from the path and the
Page's `type:`.

```markdown
* [ ] Review the spec [status: awaiting-you] [priority: 1]
```

Done means the box is ticked; ticking adds `[done: YYYY-MM-DD]`.

## Your first five minutes

1. Press `SPC 4` for **TODAY**, then `a` to add a todo.
2. Press `P` on it to make it a plan in the Inbox.
3. Press `SPC 2` for **PLAN**: the plan sits under **No project** in the
   sidebar and on the Board with a No project badge.
4. Press `f` on it to move it to a project, or `G` to copy a
   `/sw:grill` command for Claude.

Next: [Modes and keys](02-modes-and-keys.md).
