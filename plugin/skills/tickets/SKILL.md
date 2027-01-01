---
name: tickets
description: "Break a spec, plan or the current conversation into tracer-bullet tickets with blocking edges, one notebook page each, each with a branch: one layer of a stacked PR, or on a trunk-flow project a short-lived branch for a worktree build (built in order). Offers Jira subtasks when the plan's ticket is a Story."
argument-hint: "[plan slug | SPEC-NNN | ENG-123 | slate:// link]"
disable-model-invocation: true
---

<!-- Forked from mattpocock/skills @ 49dd158 (plugin 1.3.1): engineering/to-tickets. Additions: stacked-PR mapping, Jira subtask offer. -->

# Tickets

Break a plan, spec, or conversation into **tickets**: tracer-bullet vertical
slices, each declaring the tickets that **block** it, each shipped as **one
PR in a stack** (flow `stacked`, the default) or as commits onto the base
branch, in blocker order (flow `trunk`, from `_config.md`; built in a
worktree, on the ticket's own branch, fast-forwarded back).

Load `../notebook/SKILL.md` (and its references) first.

## 1. Gather context

Work from the conversation. Argument given → `nb.read` it (`slate://` link →
`nb.resolve` first; a bare `SPEC-NNN` is unique only inside a plan:
`nb.search` or ask). Read the plan's
`## Decisions` and `## Ticket`; with a `ticket:`, run **jira refresh**
(`../jira/SKILL.md`) first.

## 2. Explore the codebase (optional)

If you haven't, explore the current code: for a wide search, through a
sub-agent with a fresh context that answers with what it found and where
(`file:line`), not file contents. Ticket titles use the glossary
vocabulary (`projects/<slug>/GLOSSARY.md`) and respect ADRs in the area.

Look for prefactoring that makes the work easier: "Make the change easy,
then make the easy change."

## 3. Draft vertical slices

<vertical-slice-rules>

- Each slice cuts a narrow but COMPLETE path through every layer (schema,
  API, UI, tests): vertical, NOT a horizontal slice of one layer
- A completed slice is demoable or verifiable on its own
- Each slice fits in a single fresh context window, and in one reviewable PR
- Any prefactoring comes first

</vertical-slice-rules>

Give each ticket its **blocking edges**: the tickets that must complete
before it can start. No blockers → can start immediately.

**Same files → a blocker.** Two tickets that will edit the same files get a
`blocked_by` between them (the later one waits on the earlier), even when
neither needs the other's behaviour: tickets with no edge between them may
be built at once in separate worktrees, and two branches editing the same
files would collide when they merge.

**Wide refactors are the exception.** One mechanical change whose blast
radius fans across the codebase (rename a column, retype a shared symbol)
can't land green as a vertical slice. Sequence it as **expand–contract**:
expand (new form beside the old), migrate call sites in batches sized by blast
radius (each batch a ticket blocked by the expand), then contract (delete the
old form, blocked by every batch). If even batches can't stay green alone,
let them share an integration branch that blocks a final integrate-and-verify
ticket.

## 4. Map to a stack

Every ticket gets a **branch**, in every flow: a worktree build checks it
out. Order the tickets so every ticket sits above all of its blockers; on
flow `trunk` that order is the build order and each branch is short-lived,
off the base branch and fast-forwarded back into it when the ticket is done
(no PRs). Otherwise each ticket is one branch and one PR:

- **Linear chain** → one stack, bottom = first ticket.
- **Independent branches of the graph** (no edge between them) → separate
  stacks off the base branch; say so, they can ship in parallel.
- Branch name, every flow: `<type>/<REF>-<NN>-<topic>` — `type` = `feat`, `fix` (bug
  tickets) or `chore` (prefactors); `REF` = the plan's Jira key, else the
  plan slug's date-less topic; `NN` = ticket number. If a ticket later gets
  its own Jira subtask key, the branch keeps its name.
- Base branch: from `start_run` if it gave one, else `_config.md`, else `develop` if `origin/develop`
  exists, else the default branch.

## 5. Quiz the user

Present the breakdown as a numbered list, bottom of the stack first:

- **Title**
- **Blocked by**
- **Branch** (and which stack, if more than one, when stacked)
- **What it delivers**: the end-to-end behaviour it makes work

Ask: granularity right (too coarse / too fine)? Blocking edges right? Merge or
split any? Iterate until approved. In a slate panel run, put the list in the
round's intro and ask these as a question round (notebook → “slate panel
runs”).

## 6. Publish to the notebook

One page per ticket, `projects/<slug>/plans/<plan-slug>/tickets/TICK-NNN-<topic>.md`
(numbers per plan, blockers get lower numbers), frontmatter per `layout.md`
including `blocked_by`, `branch` (every flow) and `status: todo`, then:

<ticket-template>

# TICK-NNN: <title>

**What to build:** the end-to-end behaviour, from the user's perspective —
not a layer-by-layer list.

**Blocked by:** [[…/TICK-001-…]] or "None (can start immediately)".

**Branch:** `feat/ENG-142-02-export` (stacked: stack <name>, layer 2 of 4)

- [ ] Acceptance criterion 1
- [ ] Acceptance criterion 2

</ticket-template>

No file paths or code snippets: they go stale. Exception: a prototype snippet
that encodes a decision (state machine, schema, type shape) more precisely
than prose — trim to the decision, note it came from a prototype.

Then append a `## Tickets` list to the parent spec/plan (`nb.edit`), in stack
order, each line a link + its branch. Don't touch the rest of
that page.

Don't create the branches yet: on trunk, slate checks each out when it
starts the ticket in a worktree (`build` creates it if it's missing);
stacked, `build` creates each layer when it starts that ticket (with the `gh-stack` skill
when it's available, plain `git` otherwise). A trunk ticket built in the
main checkout commits straight onto the base and never uses its branch.

## 7. Board

Each ticket Page is its own card (`status: todo` → To do); no card lines.
The order was approved in step 5. The parent spec is ticketed now, so it
leaves the Board's open columns: `nb.stage(spec, ready)` if it isn't
already, then `nb.status(spec, done)` (with `done:` today). The plan →
`nb.stage(plan, specced)`. A spec left in To do would offer "Make tickets"
again on the Board.

## 8. Jira subtasks (offer only)

If the plan's `ticket_type` is `Story` (or the user asks), offer once:

> Create N Jira subtasks under ENG-142, one per ticket?

Yes → follow **create** in `../jira/SKILL.md` (it drafts all, waits for
confirmation, records each key in the ticket's `jira:` frontmatter). No →
drop it, don't ask again this session.
