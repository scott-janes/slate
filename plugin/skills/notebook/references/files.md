# Files mode: the ops with no slate MCP

Load this only when slate's MCP tools aren't connected. You then write with
your own file tools on `SPACE` what slate would have written; the result on
disk is the same.

| Op | How |
|---|---|
| `nb.read` `nb.write` `nb.edit` | Read, Write, Edit (exact-match replace) |
| `nb.append(page, text)` | Read → Edit (Write if missing) |
| `nb.pages(filter)` | Grep frontmatter `status:` (and `stage:`) of plans, specs, tickets, grill rounds, `status:` Pages; column per conventions.md |
| `nb.status(page, column, reason?)` | Edit the frontmatter `status:` line (an old `state:` line → `status:`/`stage:`, conventions.md); add it as the last key if missing; done → also `done: <today>`, leaving Done → remove `done:`; when the column changes, also set `since: <today>` (in place, or as the last key); blocked with a reason → `blocked_reason: <reason>`, leaving Blocked → remove `blocked_reason:`; leaving Doing → remove `building:` |
| `nb.stage(page, word)` | Edit the `stage:` line (add it after `status:` if missing) |
| `nb.tasks(filter)` | Grep `^\s*[*-] \[[ x]\] .*\[status: ` in `SPACE` + every line of `todo.md` |
| `nb.tick(task)` | Edit `[ ]` → `[x]`, append `[done: YYYY-MM-DD]` |
| `nb.answer(round, Qn, text?)` | tick the question, fill `answer:`; all ticked → `status: answered` + `done: <today>` |
| `nb.wait_answers(round)` | none: end the turn and let the user say `next` |
| `nb.resolve(ref)` | below |
| `nb.tickets`, `nb.ask` | below |

Resolving a link: `uid` → Grep `^uid: <uid>$` in the Space's frontmatter; a Space other
than `chalk` → its folder from `~/.config/slate/config.toml` (`[[space]]`
`name`/`path`). Several matches → ask.

## `nb.tickets(plan, tickets, spec?)`

One Page per ticket, `<plan folder>/tickets/TICK-NNN-<topic>.md`, `NNN` from
the plan's highest number + 1 in the order given (layout.md → “ID
allocation”):

```markdown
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
created: 2026-01-14
---
# TICK-001: <title>

**What to build:** <what>

**Blocked by:** [[…/tickets/TICK-001-…]] or "None (can start immediately)."

**Branch:** `feat/ENG-142-01-schema`

Spec: [[…/spec/SPEC-001-…]]

- [ ] <criterion>
```

Branch: `<type>/<REF>-<NN>-<topic>` — `type` is `feat`, `fix` or `chore`;
`REF` the plan's Jira key, else the plan slug without its date; `NN` the
ticket's number.

Then append `- [[<ticket>]] — `branch`` per ticket under `## Tickets` on the
spec (on `plan.md` without one; add the section at the end if missing), and
`nb.stage(spec, ready)`, `nb.status(spec, done)`, `nb.stage(plan, specced)`.

## `nb.ask(about, questions, skill?, title?, intro?)`

The next `round-NN.md` in the plan's `grill/`, or for a Page in no plan in
`<folder>/grill/<page name>/`. With a `skill`, add `page: <Space path of
what it is about>` and `skill: <name>` to the frontmatter.

```markdown
---
type: grill-round
project: aeris
plan: PROJ-142-auth-flow
round: 1
status: awaiting-you
---
# Grill — round 1 (auth flow)

Answer in slate: **accept the suggestion**, or type your own answer, per
question.

* [ ] **Q1 — Which database?**
  * suggestion: SQLite — zero ops, fits the single-node scope
  * answer:
* [ ] **Q2 — Sessions: stateless JWT or server-side?**
  * options: JWT · server-side
  * suggestion: server-side sessions — revocation is a requirement you stated
  * answer:
```
