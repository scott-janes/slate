---
name: build
description: "Build a piece of work from a grilled plan (fast path), a spec, or a ticket: branch (or trunk), test-first, commit, then review with sw:check. On a stacked flow each ticket builds on its own stacked-PR layer."
argument-hint: "[plan slug | TICK-NNN | ENG-123 | slate:// link]"
disable-model-invocation: true
---

<!-- Forked from mattpocock/skills @ 49dd158 (plugin 1.3.1): engineering/implement. Additions: fast path, branch/stack handling, Jira refresh, notebook touchpoints. -->

Load `../notebook/SKILL.md` (and its references) first. `nb.read`
`projects/<slug>/LESSONS.md` if it exists: its entries are standing warnings
for this session.

## 1. Pick the work

Argument (plan slug, `TICK-NNN`, Jira key, page path, `slate://` link →
`nb.resolve` first) → `nb.read` it. No
argument → the most recent ticket with `status: todo` whose blockers are all
`done`, else the most recent plan with `stage: grilled` and `size: small`
(or no size and no spec). Several
candidates or an ambiguous reference → list them and ask. State the title
before starting.

The plan has a `ticket:` → **jira refresh** (`../jira/SKILL.md`). A change
that touches what you're about to build → stop and ask before writing code.

What counts as the spec:

| Input | Build from |
|---|---|
| **Fast path** (the default for `size: small`): plan with `stage: grilled` and `size: small`; or no `size:`, no `spec/`, no `tickets/` and a `## Ticket` section | `## Decisions` + `## Ticket` acceptance criteria |
| Plan with `size: large` | not here: it goes through `/sw:spec` then `/sw:tickets`; say so and stop |
| Spec, no tickets | the spec |
| Ticket | the ticket page + its parent spec (or plan `## Decisions`) |

`size:` is the grill's call (frontmatter on `plan.md`, `layout.md`): `small`
builds straight from Decisions with no spec, tickets or spec approval.
Fast path sanity check: if a `small` plan is clearly more than one PR's
worth, say so and suggest setting `size: large` and running `/sw:spec` +
`/sw:tickets` instead. The user decides.

`<!-- claude: … -->` comments on the plan, spec or ticket are extra
instructions for this build (conventions.md → “Page instructions and
images”): follow them and never remove them. Criteria about how something
looks → open the Page's `assets/` images and check against them.

## 2. Branch

- Base branch and flow: from `start_run` if it gave them, else `_config.md`, else `develop` if `origin/develop`
  exists, else the default branch; flow `stacked`.
- **Flow `trunk`, in the main checkout** (a single build): no branches.
  Switch to the base branch (ask if the tree is dirty) and commit straight
  onto it; tickets go in order, each blocker first.
- **Flow `trunk`, in a worktree** (slate started this build in
  `<repo>/.worktrees/…`: `git rev-parse --git-dir` differs from
  `--git-common-dir`): work on the ticket's `branch:` there (slate checked
  it out off the base; create it off the base if it's missing; a fast-path
  plan or spec uses the branch the worktree is on), never on the base
  branch. Finishing merges it back (§5). The rest of this section is
  for `stacked`.
- **Fast path / spec**: `<type>/<REF>-<topic>` (`feat`, `fix` for bugs,
  `chore`), `REF` = the plan's Jira key, else omitted. Already on a matching
  branch → stay.
- **Ticket**: its `branch:` frontmatter. Not created yet → create it on top of
  its blocker's branch (the layer below in its stack), or on the base branch
  if it has no blockers. Use the `gh-stack` skill when it's available so the
  stack stays tracked; plain `git switch -c <branch> <below>` otherwise.
- Uncommitted changes in the way → stop and ask; never stash or discard
  them yourself.

## 3. Build it

**Keep the session small**: everything read stays in it and is paid for again
on every later step.

- Finding where something lives, across more than a few files → a sub-agent
  with a fresh context, told to change nothing and to answer with
  `file:line` pointers and a line on each, not file contents. Then read the
  parts you need yourself: always read code before you change it, and don't
  build on a pointer you haven't opened.
- Search first, then read the part of a large file that matters. Don't
  re-read what is already here and hasn't changed.

Load `../tdd/SKILL.md` and follow it for every change: red → green, one
slice at a time. It reads the repo's test profile (`projects/<slug>/TESTING.md`)
first — commands, rules, default seams — and builds it once if it's missing.
Seams = the profile's defaults, plus or overridden by the plan's `Seams:`
decision or the spec's `## Testing Decisions`.

Run the profile's typecheck and single-file test commands regularly, the full
suite once at the end. A check that takes more than a couple of minutes: run
it in the background with its output in a file, and wait for it once (until
you're told it ended, when your agent does that; else one wait as long as
your shell tool allows), rather than looking every minute or starting it
again. Then go by its exit code, and read the failures and the final counts,
not the whole log.

Names in the code follow `projects/<slug>/GLOSSARY.md`; a contradiction
is a modelling question — surface it, don't silently rename.

Before committing, re-check `LESSONS.md`; a lesson that applies to what you
wrote goes in the report. Commit to the branch, message prefixed with the Jira
key when there is one (`ENG-142: …`). On `trunk` flow, commit once per
acceptance criterion as it passes, so each one is its own commit.

## 4. Review

Load `../check/SKILL.md` and review everything committed this session against
the same input (plan Decisions / spec / ticket). Commit fixes on top. Don't
push or open PRs unless the user asks; then for a stack, submit it with
`gh-stack` so each ticket gets its own PR. Trunk flow never opens PRs.

## 5. Trunk worktree: merge back

Only for a trunk ticket built in a worktree (§2), once review fixes are
committed and before the ticket goes to `done`:

1. In the worktree: `git rebase <base>` (the local base branch, not
   `origin/<base>`). A conflict → `git rebase --abort`, merge nothing.
2. In the main checkout (`git worktree list`: the first entry), check it is
   on the base branch with a clean tree (`git status --porcelain` empty).
   Dirty, or on another branch → merge nothing.
3. There: `git merge --ff-only <branch>`. Not a fast-forward (the base
   moved since step 1) → steps 1–3 once more, then give up (`base kept
   moving`).
4. Merged → the ticket can go to `done`; its `## Outcome` lists the
   commits as they landed on the base (the rebase changed their shas).
   slate removes the worktree and the merged branch; don't remove them
   yourself.

Anything that merged nothing → leave the commits on the branch, don't
touch the main checkout, `nb.append` a `## Merge-back` section to the
ticket with the reason in one line (`rebase conflict in <files>`, `main
checkout dirty`, `main checkout on <branch>`) and what to do (merge it by
hand, or clean the main checkout and run build again), then
`nb.status(ticket, awaiting-you)`; say so in the report. Never stash, reset
or force anything in the main checkout.

## New requirements mid-flow

When the user adds something while a plan is being built, decide which
kind it is before doing anything:

- **A bug in what this plan built, or a change that massively impacts
  the current work** (it changes what a ticket in flight builds, or the
  plan can't be called done without it) → it stays in this plan, as a fix
  on the current ticket or a new ticket under it.
- **Anything else** (a new feature, a redesign, polish, an idea that
  doesn't change the current work) → a new plan, not a ticket on this
  one. Write
  `inbox/<date>-<topic>.md` (`type: plan`, `status: todo`, `stage: inbox`,
  `project: <slug>`, `after: <current plan-slug>`) with the request in the
  user's words and a link back. Tell the user it's queued for after this
  plan; it's grilled (lite) once this plan is done.

If you're unsure which kind it is, ask in one line: "fix for this plan, or
a new plan for later?". Don't grow the current plan without the user
saying so: a plan that keeps taking on tickets never finishes.

## Notebook touchpoints

- **Start**: `nb.status` the ticket → `doing` (fast path: the plan →
  `doing`); append `- <ts> — claude — started <id or plan-slug> on
  <branch>` to `projects/<slug>/notes/activity.md`. It may be in `doing`
  already, with a `building:` line: slate claimed it for this run, so go on
  and leave that line.
- **Blocked** (missing credential, decision needed): `nb.status` →
  `blocked` with the reason in one line (`nb.status(ticket, blocked,
  "<why>")`: the Board shows "blocked 3d: <why>"), say why, stop. A decision you need from the user in a slate
  panel run is a question round (notebook → “slate panel runs”).
- **Needs the user** (manual check, a decision after the fact): `nb.status`
  → `awaiting-you`.
- **Done**: tick the acceptance criteria met, then `nb.edit` onto the
  ticket (fast path: the plan) — this replaces any separate `## Built`
  section:

  ```markdown
  ## Outcome

  Shipped: <one or two lines> · Branch: <branch> · Commits: <sha> <subject>, …
  Tests per seam: <seam> — <tests>; … · Results: <suite: pass/fail counts>
  Not covered by a test: <criterion — why>, or none · Review: [[<review page>]]

  ## Follow-up

  - [ ] <loose end, one line>
  ```

  Each follow-up that's real work also goes on the Space's `todo.md` as one
  line linking back (`- [ ] <it> — [[<ticket or plan path>]]`, `nb.append`);
  bigger than a line → an inbox note (`inbox/<date>-<topic>.md`, `type:
  note`, `stage: inbox`, linking back) instead. Nothing loose →
  `## Follow-up` says none.
  Then (on a trunk worktree build, only once §5 merged it; else it stays
  `awaiting-you` with the reason on the ticket) `nb.status` the ticket →
  `done` (fast path: the plan → `done`, so it
  leaves Doing and offers no Build); a spec fully delivered → `done` too.
  Append the activity line. When that was the plan's last open ticket (or
  the fast path just finished), don't mark the plan `done` yet: run the
  fulfilment check below first.
- **Plan finished: fulfilment check.** Before the plan goes to `done`,
  check that it did what was decided:
  1. Give steps 1 and 2 to a sub-agent with a fresh context (none available
     → do them here): it reads a whole plan, and didn't build it. Pass it
     absolute paths, not contents, the plan's first commit, and step 2's
     rules. It changes nothing and returns one line per decision. It reads
     the plan's `## Decisions` (and `## Ticket` acceptance criteria, if any)
     and its grill rounds (`grill/round-NN.md`: the answers behind each
     decision), with tickets each one's `## Outcome`, and the diff since the
     plan's first commit.
  2. Judge each decision on its own: **met** (shipped as decided),
     **partly** (shipped, but short of what was decided) or **missed**
     (not shipped, or shipped differently without the user agreeing). A
     decision the user changed later (a later round, a spec's "Differs from
     Decisions", a review fix they asked for) is judged against the change:
     tell the sub-agent of any made only in this chat. Look into each
     **partly** or **missed** yourself before you write it down.
  3. `nb.write` `reviews/YYYY-MM-DD-plan-fulfilment.md` in the plan folder:
     frontmatter `type: review`, `project`, `plan: <plan-slug>`, `created`;
     `# Plan fulfilment: <plan title>`; one line per decision,
     `- **met** — <decision, short> · <where it shipped: ticket or commit>`
     (or **partly** / **missed** with the reason); then a one-line
     summary (`N met, N partly, N missed`).
  4. Anything **partly** or **missed** → the review gets `status:
     awaiting-you` and a `## Fixes` checklist (one `- [ ] <what's
     missing>` per line); the plan stays `doing` and the report says what
     is missing. All **met** → the review `status: done` (with `done:`),
     then `nb.status` the plan → `done`.
- **Report**: a short version of `## Outcome` and `## Follow-up`, plus
  anything deliberately left and the next ticket (in the stack, or in order
  on trunk).
