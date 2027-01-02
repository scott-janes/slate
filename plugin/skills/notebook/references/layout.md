# Space layout, frontmatter, IDs

## Tree

```
<Space root>  (~/chalk, a local git repo; slate auto-commits)
├── _config.md                   project map: repo path → slug, base branch, flow, code review
├── todo.md                      the user's own todos (tasks; build adds follow-ups)
├── inbox/                       STAGING: new pages, plans without a project, Board-added cards (cards.md)
└── projects/
    └── <slug>/                  one folder per project (= per repo by default)
        ├── GLOSSARY.md          domain vocabulary (lives here, NOT in the repo)
        ├── LESSONS.md           retro output, consumed by build + check
        ├── TESTING.md           repo test profile: commands, rules, default seams (owned by tdd)
        ├── out-of-scope.md      rejected requests (triage), lazily created
        ├── adrs/NNNN-<slug>.md  architecture decision records
        ├── notes/               session scratch + activity.md
        ├── retros/YYYY-MM-DD.md          session-level, not plan-level
        ├── handoffs/YYYY-MM-DD-HHMM.md   session-level, not plan-level
        └── plans/<plan-slug>/            ONE FOLDER PER PLAN — everything for it
            ├── plan.md                    the plan (grill target, source of truth)
            ├── assets/                    images pasted into its Pages (slate)
            ├── grill/round-NN.md          one Page per set of questions
            ├── spec/SPEC-NNN-<topic>.md
            ├── tickets/TICK-NNN-<topic>.md
            └── reviews/YYYY-MM-DD-<topic>.md   also YYYY-MM-DD-tick-NNN-code.md, a code review's comments
```

Nothing is created up front. `nb.write` creates folders lazily; create
`GLOSSARY.md` only when the first term is resolved, `adrs/` only when the
first ADR is offered.

## Inbox → promotion

`inbox/` is the staging area: pages made from slate's templates, plans that
don't belong to a project yet (a page, or a folder `inbox/<name>/plan.md`),
and cards added from the Board (`inbox/cards.md`, leave it alone). When a
workflow (`grill`, `triage`) adopts an inbox page or plan as a project plan:

1. resolve the project (below; not in its repo → ask which project, offering
   the slugs under `projects/`), derive the plan slug, confirm both once
2. `nb.write` the canonical `projects/<slug>/plans/<plan-slug>/plan.md` with
   the page's content + frontmatter `type: plan`, `project`, `status:
   awaiting-you`, `stage: draft`
   (an inbox plan folder: move its other Pages along with `mv`, keeping
   their names)
3. rewrite the inbox original to a pointer: title + `status: done` +
   `stage: moved` +
   `> moved to [[projects/<slug>/plans/<plan-slug>/plan]]` (keep the pointer
   so old links resolve; triage may `nb.delete` pointers older than 30 days).
   Keep its `uid:` off the pointer and on the new plan, so `slate://` links
   follow the plan
4. the item's question rounds (`inbox/grill/<page-name>/`) move into the
   plan's `grill/`, keeping their names (triage → “Promoting”)
5. everything else for the plan (rounds, spec, tickets, reviews) is created
   under the plan folder from then on

Anything still in `inbox/` after a while is triage's input.

## Plan slug rules

The skill derives the slug and confirms it with the user once — never rename
an existing plan folder, resume it:

1. **Ticket/ref given** (skill argument, or the `Ticket:` field in `plan.md`)
   → `<REF>-<topic-slug>` (e.g. `PROJ-142-auth-flow`); ref only if no topic
   (`PROJ-142`). REF sanitized to `[A-Za-z0-9._-]` and kept as-is, topic
   lowercased `[a-z0-9-]`.
2. **No ref** → `<YYYY-MM-DD>-<topic-slug>` (e.g. `2026-01-14-auth-flow`).
3. Slug is the folder name; `plan.md` lives INSIDE it.

## Project resolution

1. Read `_config.md` at the Space root. Table rows: repo path (absolute or
   `~/…`) → slug → base branch → flow. Match the repo root (`git rev-parse
   --show-toplevel`). Several repos may map to one slug when they belong to
   the same project. Base branch empty → `develop` if `origin/develop`
   exists, else the remote's default branch. Flow: `trunk` (commit straight
   to the base branch, no stacked PRs) or `stacked` (one branch + PR per
   ticket, stacked on its blocker); empty → `stacked`. Code review: `on`
   makes a build end at `awaiting-you` for the user to read the code in
   slate (build → “Code review”); empty or no column → off.
2. No row → slug = repo directory basename, lowercased, `[^\w]+` → `-`
   (`My-Repo` → `my-repo`). A row with that slug still gives the base branch
   and flow: `_config.md` syncs, and the repo may be elsewhere on this
   computer. Leave its path as it is, and add no second row.
3. Still ambiguous → ask once, then append the mapping to `_config.md`.

## Frontmatter schemas

Plan (`projects/<slug>/plans/<plan-slug>/plan.md`):

```yaml
---
type: plan
project: <slug>
ticket: ENG-142         # optional, drives the slug and the Jira pull
ticket_type: Story      # from Jira, when pulled
ticket_updated: 2026-01-14T09:12:00Z   # Jira `updated` at last pull
status: awaiting-you    # the Board column: awaiting-you | todo | doing | blocked | done
stage: draft            # draft | grilling | grilled | specced (moved: an inbox pointer)
size: small             # small | large, set by grill when it finishes: small = one PR
created: 2026-01-14
review_base: <sha>      # with Code review on, a plan built without tickets: as on a ticket
review_head: <sha>
---
```

`size:` decides the next step after the grill (slate's Board shows it):
`small` → `/sw:build` straight from `## Decisions` (no spec, no tickets, no
spec approval); `large` → `/sw:spec` then `/sw:tickets`. No `size:` (older
plans) → spec, unless the plan has a `## Ticket` section and no spec or
tickets.

Plan body order: `# <title>`, `## Ticket` (Jira snapshot, owned by the `jira`
skill — replaced on refresh), `## Problem`, `## Decisions needed` (grill
lite's table, only while it waits on the user), `## Decisions`, `## Ticket
changes` (append-only refresh log), `## Outcome` and `## Follow-up` (written
by `build` when it finishes; tickets get them too), then anything else.
Only the `jira` skill rewrites `## Ticket`; nothing rewrites `## Decisions`
on a refresh.

Spec (`…/plans/<plan-slug>/spec/SPEC-NNN-*.md`):

```yaml
---
type: spec
project: <slug>
plan: <plan-slug>
id: SPEC-001
status: awaiting-you    # awaiting-you (waiting for approval) | todo | doing | blocked | done
stage: draft            # draft | ready (approved)
created: 2026-01-14
---
```

Ticket (`…/plans/<plan-slug>/tickets/TICK-NNN-*.md`):

```yaml
---
type: ticket
project: <slug>
plan: <plan-slug>
id: TICK-001
spec: SPEC-001          # parent spec, if any
blocked_by: [TICK-001]  # same plan; [] if none
branch: feat/ENG-142-01-schema   # set by `tickets` on every flow: its stacked-PR layer, or its worktree branch on trunk
jira: ENG-150           # optional — Jira subtask key once created
status: todo            # todo | doing | awaiting-you (to review) | blocked | done
review_base: <sha>      # with Code review on, set by build: the commit before the ticket's first
review_head: <sha>      # and its last; slate's REVIEW shows what changed between them
created: 2026-01-14
---
```

ADR (`projects/<slug>/adrs/NNNN-*.md`): `type: adr`, `project`, `stage:
proposed|accepted|superseded`.

Glossary term section: plain `## Term` headings, no frontmatter churn.

Grill round (`…/plans/<plan-slug>/grill/round-NN.md`): `type: grill-round`,
`project`, `plan: <plan-slug>`, `round: 1`,
`status: awaiting-you|answered` (+ `done:` once answered). External (local-file) plans: companion
`plan.md` carries `source: <absolute path>`.

Inbox page (before promotion): `type: plan|note`, `stage: inbox|needs-triage|
needs-info|ready-for-plan|ready-for-spec|wontfix|moved`, `category:
bug|enhancement|note|plan`, optional `ticket:`, `project:`; `status:
awaiting-you` while it waits on the user (needs-info).

Retro / handoff / review: `type: retro|handoff|review`, `project`, `created`
(reviews also `spec:` or `plan:`); `status: awaiting-you` while something in
it waits on the user, `status: done` + `done:` once handled. A plan's
**fulfilment review** (`reviews/YYYY-MM-DD-plan-fulfilment.md`, written by
`build` when the plan's last ticket is done) is one of these: one line per
decision (met / partly / missed); the plan goes to `done` only when all are
met.

Code review page (`…/plans/<plan-slug>/reviews/YYYY-MM-DD-tick-NNN-code.md`,
`-plan-code.md` for a plan built without tickets): the user's comments on the
code of one ticket, in slate. Made by `build` when it stops for the review,
one per ticket for all its rounds; slate finds it by `type:` and `page:`.

```markdown
---
type: code-review
project: <slug>
plan: <plan-slug>
page: projects/<slug>/plans/<plan-slug>/tickets/TICK-NNN-<topic>.md
base: <the ticket's review_base>
viewed: []
---
# Code review: TICK-NNN: <title>

## Comments
```

`viewed:` and `head:` are slate's (the files and the last commit the user has
read). No `status:` (it is never
a card), and nothing after `## Comments`. Each
comment there is a checklist line, ticked once resolved, with its details
indented under it:

```markdown
- [ ] `src/a.ts:12` The comment.
  > the line it is on
  at: <sha the line number is counted in>
  - claude: a reply, one list item each; more lines of it indented below
```

`` `src/a.ts` `` alone is the whole file, `` `src/a.ts:-7` `` a removed line (in
the old file), no backticks the whole change; `NBD:` first is a suggestion.
`check: hard:` or `check: soft:` first
(`` - [ ] `src/a.ts:12` check: soft: <text> ``) is a finding of check's the user
hasn't decided on: not their comment, and nothing to act on until they keep it,
which takes the mark off.

With a tour (build → “The tour”), it goes above `## Comments`:

```markdown
## Tour

### 1. <title>

Why, then what. Paragraphs, lists, `code` and fenced code; no links or HTML.

Unsure: <only when there is a real doubt>
hunks: `src/a.ts:12-40`, `src/a.ts:-7-9`, `tests/a.test.ts`
at: <review_head its lines are counted in, as a full sha>
```

With `tour-notes` (build → “The notes”), `## Notes` goes above both, and slate
has the tour written from it:

```markdown
## Notes

- <why `src/a.ts` is so, what was turned down, what breaks without it>
- Unsure: <only when there is a real doubt>
```

Steps are `### <n>. <title>`, any heading inside one `####`. Refs: lines in
the new file, `-` before removed ones (counted in the file at
`review_base:`; for a pure removal the line above it will do), no lines for
the whole file. `Unsure:`, `hunks:` and `at:` start a line, in that order.

Change one comment at a time with `nb.edit`, adding a reply as its last line;
never reword, move or delete what the user wrote.

Any Page may carry `uid:` (slate adds it on Copy link) and `priority:
1|2|3`. Never remove or change a `uid:`.

## ID allocation

`SPEC-`, `TICK-` are zero-padded 3 digits, allocated **per plan folder**:

1. `nb.list("projects/<slug>/plans/<plan-slug>/spec/")` (resp. `tickets/`)
2. max existing number + 1; start at 001
3. never reuse within the plan, even if the page was deleted

IDs are only unique inside a plan — always cite a ticket as its full path
(or via a `[[link]]`), never by bare `TICK-001` across plans.

ADRs: 4 digits, max+1 over `projects/<slug>/adrs/` (project-wide).

## Glossary and ADRs live in the notebook, not the repo

The repo's `GLOSSARY.md` / `docs/adr/` are gone — this Space owns them:

- glossary: `projects/<slug>/GLOSSARY.md`
- ADRs: `projects/<slug>/adrs/NNNN-*.md`
- lessons: `projects/<slug>/LESSONS.md` (retro appends, `build` and
  `check` read at start)

When a workflow skill needs "the project's documented standards" or "the
glossary", it reads these paths via `nb.read`. Repo-local `CONTRIBUTING.md`
and `CODING_STANDARDS.md` still exist in the repo and are still read from
disk — the notebook replaced glossary/ADRs, not repo contribution docs.

Linking: inside the Space, link pages with `[[projects/<slug>/GLOSSARY]]`.
From outside (chat, a repo file) use the page path or its `slate://` link
(`nb.resolve` with copy link).

## Hard rule: skills never edit themselves

Workflow skills write only inside the Space. The skills ship inside slate
(its repo's `plugin/`, the `sw` plugin), and a workflow skill never edits
`plugin/` unless the plan it is building is about the skills: an agent
rewriting its own instructions is how workflows silently drift. Skill
changes land via git in slate's repo like any other slate change; the
installed plugin is a cached copy that only changes when slate installs or
updates it (Settings → Agents → Connect).
