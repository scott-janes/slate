# Code reviews

Part of [the Space format](index.md).

## Code reviews

In a project with `Code review` `on` (its row in `_config.md`), a build
ends at Awaiting you instead of Done, with the commits it made on the
ticket, or on the plan when it was built without tickets (`size: small`):

- `review_base`: the commit before its first one.
- `review_head`: its last commit. When a build's commits are rebased onto
  the base branch, both are the commits as they landed there.

Each is a commit's SHA in the project's repo, 7 to 64 hex digits; a build
writes them in full. slate shows what changed between the two (`git diff
<review_base> <review_head>`), so uncommitted and untracked files are never
part of it.

A ticket or plan **waits for its code review** while it is in Awaiting you
with a `review_head:` and its project has Code review on. REVIEW lists it
under its plan as a Code entry, and its card's action is `code-review` (see
[the Board rule](cards.md#the-board-rule)). Otherwise the two keys do
nothing, and they stay on the Page once it is Done.

#### Example: project-map-code-review

Page: `_config.md`

Input:

```markdown
| Repo path | Slug | Base branch | Flow | Review gate | Code review | Notes |
|---|---|---|---|---|---|---|
| ~/git/slate | slate | main | trunk | off | on | |
| ~/git/aeris | aeris | | | on | off | |
| ~/git/budget | budget | | | | | |
```

Reads as:

```yaml
slate: { review_gate: false, code_review: true }
aeris: { review_gate: true, code_review: false }
budget: { review_gate: true, code_review: false }
```

#### Example: code-review-waiting

Page `_config.md`:

```markdown
| Repo path | Slug | Base branch | Flow | Review gate | Code review | Notes |
|---|---|---|---|---|---|---|
| ~/git/aeris | aeris | main | trunk | | on | |
```

Page `projects/aeris/plans/2026-01-14-auth/plan.md`:

```markdown
---
type: plan
status: doing
stage: specced
---
# Auth
```

Page `projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md`:

```markdown
---
type: ticket
project: aeris
plan: 2026-01-14-auth
id: TICK-003
blocked_by: []
status: awaiting-you
review_base: 3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c
review_head: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
---
# TICK-003: Logout
```

Page `projects/aeris/plans/2026-01-14-auth/tickets/TICK-004-tokens.md`:

```markdown
---
type: ticket
project: aeris
plan: 2026-01-14-auth
id: TICK-004
blocked_by: []
status: doing
review_base: 3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c
review_head: 99aa88bb77cc66dd55ee44ff33a1b2c3d4e5f607
---
# TICK-004: Tokens
```

Reads as:

```yaml
# TICK-004 isn't in Awaiting you: nothing of it waits.
waiting: [projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md]
action: { kind: code-review, label: "Review TICK-003's code" }
```

## The code review Page

What is said in a code review is on a Page of its own, which an agent reads
and answers with the tools it has for any Page:
`reviews/YYYY-MM-DD-<page>-code.md` in the plan folder, where `<page>` is the
ticket's id in lowercase (`tick-003`), or `plan` for a plan built without
tickets. There is one for each ticket or plan, kept over every round of its
review, and the date is that of its first. Build makes it when it stops for
the review; slate makes it, when it isn't there, with the first comment or
viewed file.

Its frontmatter:

- `type: code-review`. Such a Page is never a card, whatever its other keys
  say, and its comments are never [tasks](tasks.md#tasks). REVIEW doesn't
  list it with the changed Pages: its replies show in the code review.
- `project`, `plan`: as on the ticket.
- `page`: the Space path of the ticket or `plan.md` it is the review of.
- `base`: the `review_base:` it was made with.
- `head`: the last `review_head:` the user has finished reading. Left out
  until a round of the review is over (see [Request changes](#request-changes)).
- `viewed`: the files ticked as viewed, a YAML list on one line, each
  `path@commit` with the first 12 digits of the `review_head:` it was viewed
  at (see [Later rounds](#later-rounds)); one with anything but letters,
  digits, `_`, `.`, `/`, `-` and `@` is in double quotes.

Under the title it holds the [builder's notes](#the-builders-notes) and
[the tour](#the-tour), when there are any, and the [comments](#comments).

slate finds the Page by its `type:` and by `page:`, not by its date. Only the
file name of `page:` counts, inside the same plan folder, so a plan filed to
another folder keeps its reviews. A ticket renamed since is found by its id in
the review's file name. When there are two for one ticket (made on two
computers), the first by file name is the one used, always.

#### Example: code-review-page

Page: `projects/aeris/plans/2026-01-14-auth/reviews/2026-01-16-tick-003-code.md`

Input:

```markdown
---
type: code-review
project: aeris
plan: 2026-01-14-auth
page: projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md
base: 3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c
head: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
viewed: [src/session.ts@a1b2c3d4e5f6, "src/sign in.ts@a1b2c3d4e5f6"]
---
# Code review: TICK-003: Logout

## Comments

- [ ] `src/logout.ts:12` This leaves the refresh token behind.
  Clear both, as `signOut` does.
  >   clear(session.token);
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
  - claude: `signOut` also calls the server. Do you want that here?
  - you: Yes, the same.
    Without waiting for it.
- [x] `src/logout.ts:-7` Why did this check go?
  > if (!session) return;
  at: 3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c
  - claude: fixed in 99aa88bb77cc66dd55ee44ff33a1b2c3d4e5f607
- [ ] `src/session.ts` NBD: this file could be two.
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
- [ ] The names are good. Is there a test for a lost network?
```

Reads as:

```yaml
viewed: ["src/session.ts" at a1b2c3d4e5f6, "src/sign in.ts" at a1b2c3d4e5f6]
comments:
  - on: src/logout.ts line 12
    text: "This leaves the refresh token behind.\nClear both, as `signOut` does."
    suggestion: false
    blocks: true
    quote: "  clear(session.token);"
    at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
    resolved: false
    replies: ["claude: `signOut` also calls the server. Do you want that here?", "you: Yes, the same.\nWithout waiting for it."]
  - on: src/logout.ts removed line 7
    text: "Why did this check go?"
    suggestion: false
    blocks: false
    quote: "if (!session) return;"
    at: 3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c
    resolved: true
    replies: ["claude: fixed in 99aa88bb77cc66dd55ee44ff33a1b2c3d4e5f607"]
  - on: src/session.ts
    text: "this file could be two."
    suggestion: true
    blocks: false
    quote: none
    at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
    resolved: false
    replies: []
  - on: the whole change
    text: "The names are good. Is there a test for a lost network?"
    suggestion: false
    blocks: true
    quote: none
    at: none
    resolved: false
    replies: []
```

### Comments

Comments are under the heading `## Comments`, which is the Page's last
section, so a comment added at the end of the Page is in it. It ends at the
next `# ` or `## ` heading. A checklist line anywhere else isn't a comment,
and slate leaves the rest of the Page alone.

A comment is a checklist line at the start of a line, and what is indented
below it. Ticked, it is **resolved**. In order, it holds:

1. **Where it is**, in backticks, right after the box: `` `path:12` `` a line
   of the file as it is now, `` `path:-7` `` a removed line, counted in the
   file as it was, `` `path` `` the whole file. With nothing in backticks
   first, it is on the whole change. The path is the file's from the repo's
   root, a renamed one's new path.
2. **Its text**, on that line and on indented lines below it. Text starting
   `NBD:` (in any case) is a **suggestion** ("no big deal"), which the agent
   may leave. Text starting `check: hard:` or `check: soft:` on the checklist
   line is a [finding of check's](#checks-findings), not the user's.
3. `> ` and the line it was made on, as it read then (at most 300
   characters of it).
4. `at: ` and the commit that line is counted in: the change's last commit,
   or for a removed line the commit before its first. Made while
   [reading by commit](#by-commit) it is that commit, or for a removed line
   the one before it. Any commit will do, as the line is followed from there.
   7 to 64 hex digits.
5. **Replies**, each a list item `- <name>: <text>` with one word for the
   name: `you` is the user, `claude` the agent. More lines of a reply are
   indented below it.

Where a line of a comment belongs, when it isn't that plain:

- Blank lines inside a comment or a reply are kept. It ends at the next line
  that isn't indented.
- Once there is a reply, every line that isn't a new one belongs to it, also
  `> ` and `at:`. An item indented further than the first reply is part of a
  reply.
- Any other indented line is text, so nothing anyone writes is lost. Code
  fences have no say: a `- [ ]` at the start of a line is a comment.
- The `\` in front of `>`, `\`, `-`, `*` or `+` at the start of an indented
  line isn't part of the text, nor is the one in `at\:`. slate writes it where
  a line the user typed would otherwise be a quote, a reply or `at:`. In the
  same way a comment on the whole change that starts with a backtick is
  written `` \` ``, and one that says `check: hard:` itself `\check: hard:`.

A path holding backticks is in a longer run of them, as in markdown, with a
space inside each end if it starts or ends with one. The line is what follows
the last colon, if that is a number, so a path may hold colons and spaces; a
whole file whose own name ends like a line (`notes:3`) is written with line 0
(`` `notes:3:0` ``).

A comment **blocks Approve** while it is open and isn't a suggestion, whether
it has replies or not. It is **for the agent** while it is open and the last
word on it is the user's: one whose last reply is anyone else's waits for the
user. A finding of check's is neither.

slate's edits each touch only their own lines: a comment is added after the
last one, a reply after the comment's other lines, a box ticked, `viewed:`
replaced. They find the comment by what it says and where it is, so a Page an
agent is writing to meanwhile is safe: an edit of a comment that is gone, or
says something else, is refused. Lines end as the file's do.

#### Example: code-review-comments

Page: `projects/aeris/plans/2026-01-14-auth/reviews/2026-01-16-tick-003-code.md`

Before:

```markdown
---
type: code-review
page: projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md
viewed: []
---
# Code review: TICK-003: Logout

## Comments

- [ ] `src/logout.ts:12` Clear both tokens.
  > clear(session.token);
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
```

After (a comment on the whole file `src/session.ts`, of three lines):

```markdown
---
type: code-review
page: projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md
viewed: []
---
# Code review: TICK-003: Logout

## Comments

- [ ] `src/logout.ts:12` Clear both tokens.
  > clear(session.token);
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
- [ ] `src/session.ts` Two things:
  \- [ ] a test
  \- [ ] a name
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
```

After (the first comment answered, then resolved):

```markdown
---
type: code-review
page: projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md
viewed: []
---
# Code review: TICK-003: Logout

## Comments

- [x] `src/logout.ts:12` Clear both tokens.
  > clear(session.token);
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
  - you: Never mind, they are one now.
```

After (`src/logout.ts` and `src/sign in.ts` viewed):

```markdown
---
type: code-review
page: projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md
viewed: [src/logout.ts@a1b2c3d4e5f6, "src/sign in.ts@a1b2c3d4e5f6"]
---
# Code review: TICK-003: Logout

## Comments

- [ ] `src/logout.ts:12` Clear both tokens.
  > clear(session.token);
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
```

### Check's findings

Check, the agent's own review of its code, writes what it found and nobody
fixed as comments too: `check: hard:` for a broken rule or requirement,
`check: soft:` for a judgement call. The mark comes after the location, with
the text after it on the same line. Everything else is as in any comment.

An open finding waits for the user, and until they decide it blocks nothing,
is sent to no one, and isn't counted among the open comments. They can:

- **Keep** it: the mark goes, and nothing else, so it is their own comment from
  then on. Where what is left would read as something else, it gets a `\`
  (`\NBD:`).
- **Dismiss** it: it is ticked, with the reply `- you: dismissed`.
- Reply to it, which also keeps it, so the agent gets both.

#### Example: code-review-findings

Page: `projects/aeris/plans/2026-01-14-auth/reviews/2026-01-16-tick-003-code.md`

Before:

```markdown
---
type: code-review
page: projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md
viewed: []
---
# Code review: TICK-003: Logout

## Comments

- [ ] `src/logout.ts:12` check: hard: `signOut` can fail here, and nothing says so.
  > clear(session.token);
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
- [ ] `src/session.ts` check: soft: This file does two jobs.
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
```

Reads as:

```yaml
viewed: []
comments:
  - on: src/logout.ts line 12
    finding: hard
    text: "`signOut` can fail here, and nothing says so."
    suggestion: false
    blocks: false
    quote: "clear(session.token);"
    at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
    resolved: false
    replies: []
  - on: src/session.ts
    finding: soft
    text: "This file does two jobs."
    suggestion: false
    blocks: false
    quote: none
    at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
    resolved: false
    replies: []
```

After (the first kept, the second dismissed):

```markdown
---
type: code-review
page: projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md
viewed: []
---
# Code review: TICK-003: Logout

## Comments

- [ ] `src/logout.ts:12` `signOut` can fail here, and nothing says so.
  > clear(session.token);
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
- [x] `src/session.ts` check: soft: This file does two jobs.
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
  - you: dismissed
```

### Check's report

What check found in all, fixed since or not, is in its report: a `type: review`
Page in the plan's `reviews/` with the ticket in its `ticket:` (its id, or a
link to it). slate links to the last one by file name. A plan built without
tickets has the last `type: review` Page there, its fulfilment review
(`…-plan-fulfilment.md`) aside. Two frontmatter keys count what it found:

- `hard`: broken rules and requirements.
- `soft`: judgement calls.

With both, slate shows them ("check: 0 hard, 2 soft"); without, only the link.
It reads nothing else of the report.

#### Example: code-review-report

Page: `projects/aeris/plans/2026-01-14-auth/reviews/2026-01-16-logout.md`

Input:

```markdown
---
type: review
project: aeris
plan: 2026-01-14-auth
ticket: TICK-003
created: 2026-01-16
status: done
done: 2026-01-16
hard: 0
soft: 2
---
# Review: TICK-003: Logout
```

Reads as:

```yaml
check: { hard: 0, soft: 2 }
```

### The tour

A build can write a walk through its change, for a user who reads a big one
or doesn't know the code: the section `## Tour`, above `## Comments`. Each
step of it starts with `### <n>. <title>`, in the order to read them, and
holds:

- **Prose**: why the change is so, then what it does. slate shows its
  paragraphs, lists, `` `code` `` and fenced code; any other markdown, HTML,
  links and images too, shows as it is typed.
- `Unsure: <text>`, where there is something the writer isn't sure of.
- `hunks: ` and the lines it is about, each in backticks: `` `path:12-40` ``
  (or `` `path:12` ``) lines of the file as it is now, `` `path:-7-9` `` (or
  `` `path:-7` ``) removed lines, counted in the file as it was at
  `review_base:`, `` `path` `` the whole file. Paths are as in
  [comments](#comments).
- `at: ` and the commit that its lines are counted in: the `review_head:` it
  was written for. Each step has its own, so that one which is written again
  in a later round says so, and the others keep theirs.

The marks (`Unsure:`, `hunks:` and `at:`, in any case) are at the start of a
line, outside fenced code. Text after `Unsure:` goes on over the next lines up
to a blank one or another mark, and so do the refs of `hunks:`. Inside a step:

- A heading is `#### ` or deeper. The tour ends at the next `# ` or `## `
  outside fenced code. A `### ` heading with no number is prose.
- A checklist line is prose, never a comment.
- Fenced code can hold anything, `## Comments` too. Its fences are at the
  start of a line, and it has to be closed.

Nothing in it makes a review fail to open. What slate can't read as a mark is
prose. A ref it can't read (no path of the repo, or lines that aren't a range)
shows as written, and so do lines that are gone. Without `at:` the lines are
counted in the current `review_head:`, which holds only until the next round.
Text before the first step isn't shown, and a tour with no step is none.

**What a step covers.** Its lines are followed from `at:` to `review_head:` as
a [comment's](#later-rounds) are, and it has the hunks of the change shown
that hold one of them. Removed lines are where they were: a hunk that only
removes is in a step that names them, or the line just above or below it, and
one that replaces lines is in a step that names either side. When some of the
lines changed since, what replaced them counts as theirs, and they show as
changed; when they are all removed, or their file is, as gone. So they do as
changed when the `at:` commit isn't in the repo. A step is there whatever
became of its lines. The hunks no step has come after the last one.

Edits of comments leave the tour as it is. A build is asked for one with the
word `tour` at the end of its prompt (`/sw:build "<file>" tour`), only in a
project with `Code review` `on` and with Settings → Agents → Code review →
**Build writes the tour** on. In a later round the agent writes again only the
steps whose lines it changed.

#### A tour by another model

With another model set to write tours (Settings → Agents → Steps → **Tour**),
the build's prompt ends in `tour-notes` instead: it writes its
[notes](#the-builders-notes) and no tour. slate then gives that model the
ticket, the notes and the change, and writes the tour from its answer:

- Only when the answer has steps, and every ref of each reaches a hunk of the
  change. Else the Page stays as it is, byte for byte.
- Each step anew, as prose, lists, code and its marks. Whatever else the answer
  has in it (headings, checklist items, tables, links, images, HTML) is written
  as plain words. Its `at:` is always the whole `review_head:`.
- In the newest text of the Page, in the place of the tour there was, else above
  `## Comments`; the rest of the Page stays byte for byte. Nothing is written
  once `review_head:` is another, the review is over, or the tour was changed.
- In a later round only the steps whose hunks changed are replaced, those about
  nothing that is still there go, and hunks that are new get steps at the end.
  The others stay byte for byte.

#### Example: code-review-tour

Page: `projects/aeris/plans/2026-01-14-auth/reviews/2026-01-16-tick-003-code.md`

Input:

````markdown
---
type: code-review
page: projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md
viewed: []
---
# Code review: TICK-003: Logout

## Tour

### 1. Forget both tokens

Signing out left the refresh token behind, so the next visit signed the user
in again. `clear` now takes both:

```ts
clear(session.token, session.refresh);
```

Unsure: `signOut` also tells the server. Nothing waits for its answer, so a
lost network goes unseen.
hunks: `src/logout.ts:10-14`, `src/logout.ts:-7-9`, `src/session.ts:3`
at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678

### 2. Tests

- signing out, then in again

hunks: `tests/logout.test.ts`
at: 99aa88bb77cc66dd55ee44ff33a1b2c3d4e5f607

## Comments

- [ ] `src/logout.ts:12` Is there a test for a lost network?
````

Reads as:

```yaml
steps:
  - title: Forget both tokens
    text: "Signing out left the refresh token behind, so the next visit signed the user\nin again. `clear` now takes both:\n\n```ts\nclear(session.token, session.refresh);\n```"
    unsure: "`signOut` also tells the server. Nothing waits for its answer, so a\nlost network goes unseen."
    hunks: [src/logout.ts lines 10 to 14, src/logout.ts removed lines 7 to 9, src/session.ts line 3]
    at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
  - title: Tests
    text: "- signing out, then in again"
    unsure: none
    hunks: [tests/logout.test.ts]
    at: 99aa88bb77cc66dd55ee44ff33a1b2c3d4e5f607
comments: 1
```

### The builder's notes

What only the builder of a change knows, for the model that writes
[the tour](#a-tour-by-another-model) instead of it: the section `## Notes`,
above `## Tour`. Short lines, in any markdown: why the change is so, and what
the builder wasn't sure of. They end at the next `# ` or `## ` outside fenced
code.

slate only reads them, and hands them on as they are. They don't show in the
code review, and a checklist line in them is never a comment. Neither a
comment nor a tour that is written changes them.

#### Example: code-review-notes

Page: `projects/aeris/plans/2026-01-14-auth/reviews/2026-01-16-tick-003-code.md`

Input:

```markdown
---
type: code-review
page: projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md
viewed: []
---
# Code review: TICK-003: Logout

## Notes

- `clear` takes both tokens: a caller that forgot one left the user signed in.
- Unsure: `signOut` also tells the server, and nothing waits for its answer.
- [ ] `src/logout.ts:12` is the line to look at.

## Comments

- [ ] `src/logout.ts:12` Is there a test for a lost network?
```

Reads as:

```yaml
notes:
  - "- `clear` takes both tokens: a caller that forgot one left the user signed in."
  - "- Unsure: `signOut` also tells the server, and nothing waits for its answer."
  - "- [ ] `src/logout.ts:12` is the line to look at."
comments: ["Is there a test for a lost network?"]
```

## Approve

Approve ends a code review: the ticket or plan goes to `status: done`, with
`done:` and `since:` as for any [move on the Board](cards.md#moving-a-card),
and only those lines change. It never merges or pushes, and the review's Page
stays as it is. Dragging the card to Done does the same, without asking.

slate lists the comments that [block it](#comments) first, and approves in
spite of them when the user says so. It approves only what the user saw: if
`review_base:` or `review_head:` has changed since the review was opened, or a
blocking comment came in that wasn't listed, it is refused.

#### Example: code-review-approved

Page: `projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md`

Before:

```markdown
---
type: ticket
project: aeris
id: TICK-003
status: awaiting-you
review_base: 3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c
review_head: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
since: 2026-01-15
---
# TICK-003: Logout
```

After (approved on 2026-01-16):

```markdown
---
type: ticket
project: aeris
id: TICK-003
status: done
review_base: 3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c
review_head: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
since: 2026-01-16
done: 2026-01-16
---
# TICK-003: Logout
```

## Request changes

Request changes sends the comments that are [for the agent](#comments),
suggestions too, to the session that built the change. slate writes two
Pages, only these lines of each:

1. The review's: the user's note, if they gave one, as a comment on the whole
   change, and `head:`, the `review_head:` they read. The Page is made when it
   isn't there.
2. The ticket or plan: `status: doing` with `since:`, as for any
   [move on the Board](cards.md#moving-a-card). In a Space slate syncs this is
   a [claim](cards.md#who-is-building-it), made before the review is written,
   so it has `building:` too. It stays when no agent could be started: the
   prompt is pasted on this computer.

It is refused, with nothing written, when there is neither a note nor a
comment for the agent, and when `review_base:` or `review_head:` has changed
since the review was opened, also by what came in with the claim. So is a
ticket that another computer builds by now.

The agent goes through those comments one at a time. What it fixes it commits,
answers with `- claude: fixed in <sha>` and ticks. What it asks or disagrees
with it answers and leaves open. A suggestion worth more than a few lines it
answers with `- claude: skipped: <why>` and ticks. Then it replaces
`review_head:` with its last commit, leaves `review_base:` as it was, and moves
the ticket back to Awaiting you, where it waits for its code review again.

#### Example: code-review-changes

Page: `projects/aeris/plans/2026-01-14-auth/reviews/2026-01-16-tick-003-code.md`

Before (the review):

```markdown
---
type: code-review
page: projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md
base: 3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c
viewed: [src/session.ts@a1b2c3d4e5f6]
---
# Code review: TICK-003: Logout

## Comments

- [ ] `src/logout.ts:12` Clear both tokens.
  > clear(session.token);
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
```

After (the review, sent on 2026-01-16 with a note):

```markdown
---
type: code-review
page: projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md
base: 3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c
viewed: [src/session.ts@a1b2c3d4e5f6]
head: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
---
# Code review: TICK-003: Logout

## Comments

- [ ] `src/logout.ts:12` Clear both tokens.
  > clear(session.token);
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
- [ ] Close to done.
  Please add a test for a lost network.
  at: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
```

Before (the ticket):

```markdown
---
type: ticket
project: aeris
id: TICK-003
status: awaiting-you
review_base: 3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c
review_head: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
since: 2026-01-15
---
# TICK-003: Logout
```

After (the ticket):

```markdown
---
type: ticket
project: aeris
id: TICK-003
status: doing
review_base: 3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c
review_head: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
since: 2026-01-16
---
# TICK-003: Logout
```

## Later rounds

Once the review's Page has a `head:` and the ticket another `review_head:`, a
round has passed. slate then shows what is new since the user's last review
(`git diff <head> <review_head>`), or the whole change (`git diff
<review_base> <review_head>`) when asked. The first is a plain comparison of
two commits, so after a rebase it holds what came with that too. When `head:`
is the `review_head:`, or isn't a commit in the repo on this computer, there
is only the whole change. Approve and Request changes are about the whole
change, whichever is shown.

**Where a comment is now.** A comment's line is counted in its `at:` commit,
for good: nothing rewrites it. To show it, slate follows the line through what
changed from `at:` to `review_head:`, a renamed file to its new name:

- It wasn't changed: the comment is at the line's new number.
- It was changed or removed, or its file was: the comment is **outdated**, and
  shows with the line it quotes instead. It is open, resolved, for the agent
  and blocks Approve as any other.
- A removed line (`path:-7`) is followed to the commit the shown change starts
  from. It is outdated once neither range removes it, as when the line is back.
- The `at:` commit isn't in the repo: the comment stays at its number if that
  line still reads as the quote does, else it is outdated.

**Viewed files.** A file in `viewed:` counts as viewed while it is the same at
`review_head:` as at the commit behind its `@`. One that changed since, or whose
commit isn't in the repo, reads as not viewed; ticked again it replaces the
old entry with the new commit, and the other entries stay as they are. An entry
with no `@commit`, written by hand, is of the Page's `head:`; before there is
one, it counts as viewed.

## By commit

slate shows the same change file by file, or commit by commit: the commits of
the range shown (`git log <from>..<review_head>`), oldest first, each against
its first parent. A merge is listed with no files, since what it brought in is
in its own commits; what was changed in the merge itself shows by file. Past
200 commits only the oldest 200 are listed.

Nothing on the Page says which way it was read. A comment shows in one commit:

- The one whose own change has its line: the line is followed from `at:` to
  each commit as [above](#later-rounds), and the last that adds it (a removed
  line: removes it) has it.
- When there is none, the commit it was made on, if that changed the file. A
  comment on a whole file is always with that one.
- Else no commit has it, and it shows above them.

A comment made on a commit's line that a later commit changed is outdated by
file, and still at its line in that commit.
