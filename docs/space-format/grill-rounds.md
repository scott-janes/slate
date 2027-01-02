# Grill rounds

Part of [the Space format](index.md).

## Grill rounds

A grill round is a Page with frontmatter `type: grill-round`, one file per
set of questions, at `…/plans/<plan-slug>/grill/round-NN.md`. A skill's
questions about a Page outside any plan (triage on an Inbox item) go next
to that Page, at `<folder>/grill/<page name>/round-NN.md`: the questions
about `inbox/2026-12-25-idea.md` are
`inbox/grill/2026-12-25-idea/round-01.md`; each is its own card on the
Board. Triage skips `inbox/grill/`. When the Page is promoted to a plan,
its rounds move to the plan's `grill/`, keeping their names, and become
the plan's rounds (`plan:`, no `page:` or `skill:`).

- Frontmatter: `type: grill-round`, `project`, `plan`, `round`, and `status:
  awaiting-you|answered`. `done:` is added by slate with `status: answered`.
- A round asked by a skill other than grill, or outside a plan, also says
  `page: <Space path>` (the Page the skill works on) and `skill: <sw
  command>` (`triage`, `spec`, `build`, …). **Send answers** runs `/sw:<skill>
  "<page>"` in that Page's agent session (see [A plan's agent
  session](plans.md#a-plans-agent-session)), from where that Page runs. Without
  them it runs the grill on the round's plan; a round with neither a plan
  nor `page:` has nothing to continue.
- **Questions** are the top-level task lines (no indentation). They carry
  **no attributes**. The question text is the task text, usually
  `**Qn — …?**`.
- Under each question, nested bullets: `suggestion: …` and `answer: …`. Other
  nested bullets (`options:`, `why:`, `example uses:`, `resolved:`, …) are
  notes shown with the question and kept as they are.
- The answer is the text after `answer:` on that line, plus any lines
  indented deeper than the `answer:` bullet that follow it, each trimmed and
  joined with line breaks; a blank line ends it. The suggestion is read the
  same way, so it may also start on the line under `suggestion:`. Edits
  never change its lines. An `answer:`, `rephrase:`, `why:` or `options:`
  bullet indented under the suggestion is not part of it.
- A note's text goes on over deeper-indented lines too, but a deeper bullet
  is a note of its own.
- A nested `rephrase: please` bullet asks Claude to reword the question
  (see [Asking for a rephrase](#asking-for-a-rephrase)). It isn't a note.

### Making a round from its questions

An agent gives only its questions (`create_grill_round` in `slate mcp`), and
what they are about: a plan, or a Page. slate makes the round:

- The plan's next round (numbered as [a round added from
  BOARD](plans.md#adding-a-grill-round-to-a-plan)), or for a Page in no plan
  the next one in `<folder>/grill/<page name>/`.
- `page:` and `skill:` are written when the skill asking is given. It must be
  given unless the questions are the grill's own, about a plan: without it
  Send answers would grill the plan, or have nothing to continue.
- Questions are numbered `Q1`, `Q2`, … in order. Every part is one line: line
  breaks in it become spaces. `options:`, `why:` and `suggestion:` are
  written only when given; `answer:` is always there, empty.
- An intro, if given, stands above the questions. One with a task line is
  refused, since it would read as a question.

#### Example: grill-round-make

Page `projects/aeris/plans/2026-01-14-auth/plan.md`:

```markdown
---
type: plan
---
# Auth
```

After (ask two questions),
`projects/aeris/plans/2026-01-14-auth/grill/round-01.md`:

```markdown
---
type: grill-round
project: aeris
plan: 2026-01-14-auth
round: 1
status: awaiting-you
---
# Grill — round 1 (Auth)

Answer here: tick to accept the suggestion, or type your own on the
`answer:` line first, then tick.

* [ ] **Q1 — Which database?**
  * suggestion: SQLite — zero ops
  * answer:
* [ ] **Q2 — Sessions: stateless JWT or server-side?**
  * options: JWT · server-side
  * why: it decides whether a session can be ended
  * suggestion: server-side
  * answer:
```

#### Example: grill-round-make-page

Page `inbox/2026-12-25-idea.md`:

```markdown
# An idea
```

After (triage asks one question),
`inbox/grill/2026-12-25-idea/round-01.md`:

```markdown
---
type: grill-round
round: 1
page: inbox/2026-12-25-idea.md
skill: triage
status: awaiting-you
---
# Grill — round 1 (An idea)

Answer here: tick to accept the suggestion, or type your own on the
`answer:` line first, then tick.

* [ ] **Q1 — Is it still wanted?**
  * answer:
```

### The round is one task

A grill round shows as **one task**, not one per question:

- status: frontmatter `status:`; `answered` means the task is done, with
  frontmatter `done:` as its Done date (none → All only). A round without
  `status:` reads as `answered` when it has questions and every one is
  ticked, otherwise `awaiting-you` (a round with no questions yet included). The status is taken as written even when it disagrees
  with the boxes.
- title: the round's number and its open count, `round <N>: <open> of
  <total> open`, with `N` from the file name `round-NN.md` (leading zeros
  dropped). A round whose file isn't named `round-<digits>.md` uses its
  first `# ` heading instead of `round <N>`, or without one the Page's name.
- project, kind, agent: as for any task (path or frontmatter `project:`,
  `kind: grill`, `agent: claude`).

Question lines are never tasks themselves, even if they carry `[status: …]`
(see [Compatibility](compatibility.md#compatibility)).

### Answer protocol

| Box | `answer:` | Means |
|---|---|---|
| unchecked | anything | open |
| checked | empty | the suggestion is accepted |
| checked | filled | the user's own answer |

When every question is ticked, the round's frontmatter becomes `status:
answered` (and slate adds `done:`). Accepting ticks the question; answering
fills the `answer:` line, then ticks it. A question without an `answer:`
bullet gets one, added as the last nested bullet, when an answer is written.
A written answer replaces any earlier `answer:` text and its continuation
lines; further lines of a multi-line answer are indented two spaces deeper
than the `answer:` bullet. Only open questions can be answered, and a
question without a `suggestion:`, or with a blank one, can't be accepted,
only answered.

#### Example: grill-round

Page: `projects/aeris/plans/2026-01-14-auth/grill/round-01.md`

Input:

```markdown
---
type: grill-round
project: aeris
plan: 2026-01-14-auth
round: 1
status: awaiting-you
---
# Grill — round 1 (auth flow)

Answer here: tick to accept the suggestion, or type your own on the
`answer:` line first, then tick.

* [x] **Q1 — Which database?**
  * suggestion: SQLite — zero ops, fits the single-node scope
  * answer:
* [x] **Q2 — Sessions: stateless JWT or server-side?**
  * options: JWT · server-side
  * suggestion: server-side sessions — revocation is a requirement
  * answer: server-side, but keep a JWT for the mobile app
* [ ] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer:
```

Reads as:

```yaml
round:
  status: awaiting-you
  questions:
    - { id: Q1, text: "**Q1 — Which database?**", state: accepted, suggestion: "SQLite — zero ops, fits the single-node scope", answer: "" }
    - { id: Q2, text: "**Q2 — Sessions: stateless JWT or server-side?**", state: answered, suggestion: "server-side sessions — revocation is a requirement", answer: "server-side, but keep a JWT for the mobile app", notes: ["options: JWT · server-side"] }
    - { id: Q3, text: "**Q3 — Password rules?**", state: open, suggestion: "NIST 800-63B: length over complexity", answer: "" }
card:
  title: "round 1: 1 of 3 open"
  status: awaiting-you
  done: false
  project: aeris
  kind: grill
  agent: claude
cards: 1   # the round only; questions are not Cards
```

The question `id` is the `Qn` at the start of the bold text when there is
one, otherwise the question's 1-based position (`Q1`, `Q2`, …).

#### Example: grill-round-title-from-heading

A round whose file isn't named `round-NN.md` is titled by its heading.

Page: `projects/aeris/plans/2026-01-14-auth/grill/schema-questions.md`

Input:

```markdown
---
type: grill-round
status: awaiting-you
---
# Schema questions

* [ ] **Q1 — Which database?**
  * suggestion: SQLite
  * answer:
```

Reads as:

```yaml
card:
  title: "Schema questions: 1 of 1 open"
```

#### Example: grill-accept

Before:

```markdown
* [ ] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer:
```

After (accept):

```markdown
* [x] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer:
```

#### Example: grill-answer

Before:

```markdown
* [ ] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer:
```

After (answer "12 characters minimum, no other rules"):

```markdown
* [x] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer: 12 characters minimum, no other rules
```

#### Example: grill-round-answered

Today: 2026-01-15

When the last open question is ticked, the frontmatter changes too.

Before:

```markdown
---
type: grill-round
project: aeris
plan: 2026-01-14-auth
round: 1
status: awaiting-you
---
# Grill — round 1 (auth flow)

* [x] **Q1 — Which database?**
  * suggestion: SQLite
  * answer:
* [ ] **Q2 — Password rules?**
  * suggestion: NIST 800-63B
  * answer:
```

After (accept Q2):

```markdown
---
type: grill-round
project: aeris
plan: 2026-01-14-auth
round: 1
status: answered
done: 2026-01-15
---
# Grill — round 1 (auth flow)

* [x] **Q1 — Which database?**
  * suggestion: SQLite
  * answer:
* [x] **Q2 — Password rules?**
  * suggestion: NIST 800-63B
  * answer:
```

#### Example: grill-multiline-answer

Input:

```markdown
* [x] **Q1 — Which database?**
  * suggestion: SQLite
  * answer: Postgres, because:
    the reporting team already runs it
    and backups are solved
```

Reads as:

```yaml
question:
  state: answered
  answer: "Postgres, because:\nthe reporting team already runs it\nand backups are solved"
```

#### Example: grill-multiline-suggestion

Input:

```markdown
* [ ] **Q5 — Which ready-made flows should there be?**
  * suggestion: five.
    **Standard**: Grill, then Build if small.
    **Quick**: Grill, Build, never a spec.
  * why: most work fits one of them,
    and the rest can be set by hand
  * answer:
```

Reads as:

```yaml
question:
  state: open
  suggestion: "five.\n**Standard**: Grill, then Build if small.\n**Quick**: Grill, Build, never a spec."
  answer: ""
  notes: ["why: most work fits one of them,\nand the rest can be set by hand"]
```

### Reopening a question

A ticked question can be reopened: its box is unticked and its `answer:`
text is cleared (the bullet stays, empty, and continuation lines go), so an
Accept after a reopen records the suggestion, never the old answer. slate's
UI keeps the cleared text as the question's draft, to edit and answer
again. Only the box and the `answer:` line change, plus the frontmatter when
the round was answered: `status:` goes back to `awaiting-you` and `done:` is
removed. Only ticked questions can be reopened.

#### Example: grill-reopen

Before:

```markdown
---
type: grill-round
project: aeris
plan: 2026-01-14-auth
round: 1
status: answered
done: 2026-01-15
---
# Grill — round 1 (auth flow)

* [x] **Q1 — Which database?**
  * suggestion: SQLite
  * answer:
* [x] **Q2 — Password rules?**
  * suggestion: NIST 800-63B
  * answer: 12 characters minimum
```

After (reopen Q2):

```markdown
---
type: grill-round
project: aeris
plan: 2026-01-14-auth
round: 1
status: awaiting-you
---
# Grill — round 1 (auth flow)

* [x] **Q1 — Which database?**
  * suggestion: SQLite
  * answer:
* [ ] **Q2 — Password rules?**
  * suggestion: NIST 800-63B
  * answer:
```

### Asking for a rephrase

The user can ask Claude to reword an open question: slate adds a nested
`rephrase: please` bullet (with the same bullet and indentation as the
question's other nested bullets) as its last nested line. The box is never
ticked, so the question stays open. When Claude next reads the round it
rewrites the question (its text, suggestion or notes) and removes the
`rephrase:` line; until then the question reads as `rephrase: true`. Asking
again while the line is there changes nothing. Only open questions can ask
for a rephrase.

#### Example: grill-rephrase

Before:

```markdown
* [ ] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer:
```

After (rephrase Q3):

```markdown
* [ ] **Q3 — Password rules?**
  * suggestion: NIST 800-63B: length over complexity
  * answer:
  * rephrase: please
```

Reads as:

```yaml
question:
  state: open
  rephrase: true
  notes: []
```
