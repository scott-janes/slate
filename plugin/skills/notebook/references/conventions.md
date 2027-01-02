# Board signal, tasks, grill rounds, feed

Full contract: slate's `docs/space-format/` (`cards.md`, `tasks.md`,
`grill-rounds.md`). This page is what the skills need from it.

## Board = cards

slate's Board (Agent view) shows one card per Page. A Page is a card when it
is a plan (`type: plan`, or a `plan.md`), spec, ticket, grill round, or any
Page with a frontmatter `status:`. Two fields, never `state:`:

- **`status:` is the column**, the same words on every type:
  `awaiting-you`, `todo`, `doing`, `blocked`, `done`. No `status:` → To do.
- **`stage:` is the lifecycle** of a plan or spec (a pill on the card; it
  never decides the column): plan `draft` → `grilling` → `grilled` →
  `specced`; spec `draft` → `ready`. Non-card Pages keep their own word
  there (ADR `proposed|accepted|superseded`, Inbox `needs-triage`, …).

Older Pages may still carry `state:`; slate reads it through its table for
one release and `slate migrate-status <space>` rewrites it. Never write
`state:`; when you change a Page that has one, replace that line with
`status:`/`stage:` (draft → `awaiting-you` + `draft`, grilled → `todo` +
`grilled`, ready → `todo` + `specced` on a plan / `ready` on a spec,
review → `awaiting-you`, doing/in-progress/active → `doing`,
blocked/paused → `blocked`, done → `done`, moved → `done` + `moved`).

Transitions the skills make (`nb.status` for the column, `nb.stage` for
the lifecycle):

- **plan**: created `status: awaiting-you`, `stage: draft` → grill running
  `stage: grilling` → grilled `status: todo`, `stage: grilled` → spec
  approved `stage: specced` (in chat or on the Board) → `status: doing`
  while building → `status: done`. A re-grill of a plan with a spec ends
  at `specced` again, not `grilled`.
- **spec**: `status: awaiting-you`, `stage: draft` (the approval request)
  → approved `status: todo`, `stage: ready` → `status: done` as soon as
  `tickets` writes its tickets (the work is in the tickets now)
- **ticket**: `status: todo` → `doing` → `awaiting-you` (needs the user's
  review) / `blocked` → `done`
- **grill round**: `status: awaiting-you` → `answered` (by answering, never
  set by hand; reads as Done)
- **any other Page that needs the user** (review with hard findings,
  handoff, retro candidates, inbox item awaiting info): frontmatter
  `status: awaiting-you`; `status: done` once handled

`nb.status` keeps the lines that go with a column: `done:` in Done, `since:`
(the day the card entered its column), `blocked_reason:`. Optional
`priority: 1|2|3` (1 = top) in the frontmatter orders a column, then
`since:`, oldest first. A card moved to Blocked says why in one line:
`nb.status(page, blocked, "<why>")`. `building: <computer> <id>` on a card in
Doing is slate's: the computer that builds it, written when a Build starts
there. Never write or change it.

Inside a Page, task lines are **plain checklists** (`- [ ] …`, no
attributes): acceptance criteria, fixes, candidates. They show as the card's
progress. Don't add "Build …" / "Review …" lines to make a card appear.

## Tasks (only where they remain)

A task line with `[status: …]`, or any task line on the Space's root
`todo.md` (the user's own todos), is a task. Skills rarely write them;
the Board's “add a task” writes `inbox/cards.md`. Lean format:

```
* [ ] Rotate the staging keys [status: awaiting-you] [priority: 1]
```

`project`, `kind` and `agent` are inferred (path `projects/<slug>/…`, the
Page's `type:`, default `claude`); write them only to override. Ticking adds
`[done: YYYY-MM-DD]` (`nb.tick`); unticking removes it. Never delete a line
to close it.

## Activity feed

To make an event explicit (e.g. "agent started build"), append a line to
`projects/<slug>/notes/activity.md`:

```
- 2026-01-14 14:02 — claude — started build on TICK-011
```

## Grill rounds

One Page per set of questions, made with `nb.ask`, never by hand. It goes in
the plan's `grill/`; for a Page outside any plan (an Inbox item, from triage)
next to it, `inbox/grill/<page name>/round-01.md`, and moves to the plan's
`grill/` when triage promotes the item (triage → “Promoting”). A plan that is
a local file outside the Space still gets a plan folder: its companion
`plan.md` carries `source: <absolute path>` plus the decisions.

- any skill but grill names itself (`skill`): slate's Send answers then runs
  that skill again on the Page the questions are about, in its session.
- a round is **one card** on the Board (“round N: x of y open”).
- in the file a question = top-level task; `suggestion:` / `answer:` (and optional
  `options:`, `why:`, …) are nested bullets.
- **answer protocol**: unchecked = open. Checked + empty `answer:` =
  suggestion accepted. Checked + filled `answer:` (plus deeper-indented
  continuation lines) = the user's own answer. Re-read the round with
  `nb.read` on every resume; never trust chat memory.
- unchecked with a nested `rephrase: please` = the user wants it reworded
  (grill skill handles it).
- answering in chat → `nb.answer` per question. Every question ticked →
  `status: answered` + `done:` (`answer_grill` does this itself).

## Page instructions and images

- **`<!-- claude: … -->` comments** (usually inherited from a template;
  slate hides them in preview) are extra instructions for that Page, e.g.
  `<!-- claude: bug: ask for a repro first -->`. Every skill that works on
  a Page reads them and follows them. Never delete or edit them, and keep
  them when promoting or rewriting a Page.
- **Images**: a Page may embed pasted images from `assets/` next to it
  (`![](assets/…png)`). They are part of the Page; open them (Read the
  file) when the work depends on how something looks.

## Writing style for notebook pages

- Markdown only, no HTML (the `<!-- claude: … -->` comments above are the
  one exception, and only the user writes them). `[[projects/<slug>/…]]`
  wiki links (Space path, no `.md`) and `- [ ]` tasks are preferred inside
  the Space.
- Append, don't rewrite, for logs and glossary entries.
- Never put secrets in the Space.
