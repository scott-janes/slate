---
name: grill
description: "Relentless interview to sharpen a plan or design, asked through notebook round files (one file per round, checkbox answers), or inline in the plan for small work (lite). Pulls the Jira ticket in, and sharpens the glossary and ADRs as terms and hard decisions land."
argument-hint: "<ENG-123 | inbox page | plan slug | slate:// link | local file | topic> [chat | lite | rounds]"
disable-model-invocation: true
---

<!-- Forked from mattpocock/skills @ 49dd158 (plugin 1.3.1): productivity/grilling + engineering/grill-with-docs + engineering/domain-modeling. Diff against upstream before pulling changes in. -->

Load `../notebook/SKILL.md` (and its references) first. If the plan has a
ticket, also load `../jira/SKILL.md`.

## 1. Locate the plan

Everything for a plan lives in ONE folder, `projects/<slug>/plans/<plan-slug>/`
with `plan.md` inside. Derive the plan slug per `layout.md` → “Plan slug
rules” and confirm it once.

- **Jira key** (`ENG-123`) → existing plan folder whose `ticket:` matches →
  resume it. None → create `plans/<KEY>-<topic>/plan.md` and **jira pull**
  into it.
- **Page path or `slate://` link** → `nb.resolve` it first.
- **Inbox page or inbox plan folder** (a plan with no project yet) → promote
  it into the project (layout.md → “Inbox → promotion”; asks which project
  when the repo doesn't say). `Ticket:` line → jira pull.
- **Local file** outside the space → create the folder; `plan.md` carries
  `source: <absolute path>`.
- **Topic only** → create `plan.md` with a one-paragraph `## Problem` the user
  confirms.
- **Existing plan** with `ticket:` → **jira refresh** before anything else.

Rounds exist in `grill/` → you are **resuming**: read the latest round,
parse answers (below), continue. Never restart from round 1. `plan.md` has
a `## Decisions needed` table → resuming **lite** (§3).

Once it is located, `nb.stage(plan, grilling)` (the plan's own `status:`
stays: rounds are their own cards).

`<!-- claude: … -->` comments on the plan (or the inbox page it came from)
are instructions for this grill (conventions.md → “Page instructions and
images”): follow them, e.g. ask for a repro first on a bug. Never remove
them. Open any `assets/` images the plan embeds.

## 2. The interview

Interview the user relentlessly until you reach a shared understanding. Map
it as a **design tree**: every decision branches into the decisions that hang
off it.

Work the tree in **rounds**. The **frontier** is every decision whose
prerequisites are settled: what you can ask _now_ without guessing at answers
you haven't heard. Ask the whole frontier in one round, numbered, each with
your recommended answer, worded so "yes" accepts it. A question that depends
on another still open this round belongs to a later round.

Finding _facts_ is your job, never the user's. When a question needs a fact
from the code, the ticket or the environment, dispatch a sub-agent with a
fresh context to find it (told to answer in a few lines with where it found
it, `file:line` or page, not file contents); don't ask for anything you could look up. The
_decisions_ are the user's: put each to them and wait.

**Push back on scope.** An answer that grows the work a lot ("include
everything", "all the suggestions", a new feature mid-grill) gets challenged
before it's recorded. In the next round, ask one follow-up question that
names the cost (roughly how many more tickets or PRs) and recommends the
smallest version that still solves the Problem. Put the rest in a `## Later`
list on the plan instead of in Decisions. If the user confirms the big
version, record it with the cost noted; don't ask again. Once the plan
is being built, new asks follow `../build/SKILL.md` → "New requirements
mid-flow": unless they massively impact the current work, they become a
new plan.

**Testing is a branch of the tree, usually a short one.** Read the repo's
test profile, `projects/<slug>/TESTING.md` (missing → build it first, per
`../tdd/SKILL.md` → “The repo's test profile comes first”). Once the
behaviour is settled, ask about testing only where this feature departs
from the profile's Default seams: a new module with no natural seam, a
behaviour the defaults would miss, or a reason to skip one. Each question has
a one-line note on what the seam catches and misses. Nothing departs → ask
nothing; the defaults apply.

Done when the frontier is empty: every branch visited (testing included),
every fact looked up, nothing silently assumed. Don't act on it until the user confirms shared
understanding.

## 3. Round files (default), lite, or chat

**Lite** (small plans): the first frontier is 5 decisions or fewer → skip
round files and ask inline in `plan.md`. Arg `lite` forces it, `rounds`
forces round files. Say which you picked. `nb.edit` a table in
after `## Problem` (or `## Ticket`):

```markdown
## Decisions needed

Fill in Answer; leave it blank to accept the recommendation. Say `next`
when done.

| # | Question | Recommended | Answer |
|---|---|---|---|
| 1 | Sessions: JWT or server-side? | server-side — revocation is required | |
```

`nb.status(plan, awaiting-you)` and end the turn. **On resume**
re-read `plan.md`: a blank Answer = recommendation accepted, filled = the
user's answer verbatim. Append each row to `## Decisions` (§5, citing
"lite"), then `nb.edit` the table out and `nb.status(plan, doing)`. A new
frontier appears → a fresh table, same way. It grows past lite (more than
one PR, many new branches) → say so and switch to rounds.

**Notebook mode** (default): each round is `grill/round-NN.md` (zero-padded),
in the format from `conventions.md` → “Grill rounds”: frontmatter
`status: awaiting-you`, one top-level task per question (no attributes) with
nested `suggestion:` and empty `answer:`. The round is one card on slate's
Board. Then:

- **slate MCP available** (`nb.wait_answers` has an MCP op; always in a
  slate panel run, which never uses chat mode: notebook → “slate panel
  runs”): say
  "Round NN is in slate (Board → Awaiting you) — I'll pick it up as soon as
  it's answered." and call `nb.wait_answers(round)`, again after each
  `timeout`. It returns when every question is answered (go on to **On
  resume** below with the answers it gives) or a question asks for a
  rephrase (reword it as below, then wait again). Nobody has to type `next`.
- **File fallback**: end the turn with:

> Round NN is in slate (Board → Awaiting you) — accept a suggestion or type
> your own answer per question. Say `next` when done (or answer here).

**On resume** re-read the round file — never trust chat memory for answers:
checked + empty `answer:` = suggestion accepted; checked + filled = user's
answer verbatim; unchecked = still open (re-ask, or take a chat answer and
record it with `nb.answer`). All ticked → the round is `status: answered`
(`nb.answer` sets it; `nb.edit` its `status:` line if the user ticked by
hand and it still says `awaiting-you`).
Unchecked with a nested `rephrase: please` bullet = the user asked you to
reword it: rewrite its text, suggestion and options more clearly, delete the
`rephrase:` line, and leave it open.

**Chat mode** (arg `chat`, or the user answers in chat): ask in chat, in this
shape, and still write each round to its file afterwards, ticked, as the
record:

```
❓ **Q1** - **<title>**: <body, may include options>

➡️ <recommended answer>
```

## 4. Domain model, as you go

Glossary and ADRs live in the notebook: `projects/<slug>/GLOSSARY.md`,
`projects/<slug>/adrs/NNNN-<slug>.md`. Create them lazily, only when you have
something to write.

- **Challenge against the glossary.** A term that conflicts with an existing
  entry → call it out immediately: "Your glossary defines X as …, you seem
  to mean …. Which is it?"
- **Sharpen fuzzy language.** Vague or overloaded term → propose one canonical
  term. Qualify generic nouns (action, event, status, type) with their owner
  when they'd mean two things in one context: **Message Action**, not
  **Action**.
- **Concrete scenarios.** Stress-test relationships with invented edge cases
  that force the boundary between concepts.
- **Cross-reference with code.** The user's claim vs what the code does →
  surface the contradiction.
- **Glossary inline.** A term resolves → `nb.append` it right then:

  ```markdown
  ## <canonical term>

  <one-line definition, no implementation details>
  *Synonyms: … · Conflicts with: …*
  ```

  Glossary only — never a spec or scratch pad.
- **ADRs sparingly.** Offer one only when the decision is hard to reverse,
  surprising without context, AND the result of a real trade-off. Format
  `# NNNN — <title>` / `## Context` / `## Decision` / `## Consequences`,
  frontmatter `type: adr`, `project`, `stage: proposed`, `status:
  awaiting-you`; `stage: accepted` + `status: done` only once the user
  accepts.

## 5. Finish

1. Append settled decisions to `plan.md` → `## Decisions` (one bullet each,
   linking the round where it was settled, or `(lite)`). Only if testing
   departs from the profile, add one bullet
   `Seams: <seam> — <what it covers>; …` (overrides/additions only).
2. Size it: `nb.edit` the plan's frontmatter to add (or replace)
   `size: small` when the Decisions fit **one PR** (always for lite), else
   `size: large`. slate reads it: a grilled
   `small` plan's next step is Build, a `large` one's Write spec. Then
   `nb.stage(plan, grilled)` and `nb.status(plan, todo)`; a plan that
   already has a spec (a re-grill) goes back to `nb.stage(plan, specced)`
   instead (the spec is still its next step's input).
3. Anything still waiting on the user stays `awaiting-you`.
4. Recommend the next step, one line:
   - `size: small` → fast path: `/sw:build <plan-slug>` builds straight
     from `## Decisions` (no spec, no tickets, no spec approval);
   - `size: large` → `/sw:spec`, then `/sw:tickets` (one ticket per PR, or
     per commit series on a `trunk` flow project).
