---
name: check
description: "Two-axis review of changes since a fixed point: Standards (repo standards, ADRs, lessons, smell baseline) and Spec (does it do what the plan/spec/ticket asked?), in parallel sub-agents, written back to the plan folder. Called by sw:build; run directly to review a branch."
argument-hint: "<fixed point: main | develop | SHA | HEAD~3> [TICK-NNN | plan slug]"
disable-model-invocation: true
---

<!-- Forked from mattpocock/skills @ 49dd158 (plugin 1.3.1): engineering/code-review. Additions: notebook spec lookup, ADR/LESSONS sources, write-back. -->

Two-axis review of the changes since a fixed point the user supplies:

- **Standards**: does the code conform to this repo's documented coding standards?
- **Spec**: does the code faithfully implement the originating spec?

Both axes run as **parallel sub-agents** so they don't pollute each other's context, then this skill aggregates their findings. Start every sub-agent with a fresh context window.

Load `../notebook/SKILL.md` (and its references) first — the spec lives in the notebook (`projects/<slug>/plans/<plan>/…`), and the findings are written back there. If the space isn't available, run the review anyway from whatever spec the user gives, report in chat only, and say the write-back was skipped.

## Process

### 1. Pin the fixed point

Whatever the user said is the fixed point (a commit SHA, branch name, tag, `main`, `HEAD~5`, etc.). Not specified: on a stacked ticket branch, the branch below it in the stack; on a `trunk` flow project, the commit before this session's (or ticket's) first commit; otherwise the project's base branch (`_config.md`, else `develop` if `origin/develop` exists, else the default branch). Say which you picked.

The diff is `git diff --merge-base <fixed-point>` plus the untracked files (`git ls-files --others --exclude-standard`). List the commits with `git log <fixed-point>..HEAD --oneline`.

Before going further, confirm the fixed point resolves (`git rev-parse <fixed-point>`) and the diff is non-empty. A bad ref or empty diff should fail here, not inside two parallel sub-agents.

### 2. Identify the spec source

Look for the originating spec, in this order:

1. Passed as an argument (ticket, spec, plan slug, page path or `slate://` link → `nb.resolve`), or handed over by `build` → `nb.read` it, plus its parent spec or plan.
2. A Jira key in the branch name or commit messages → the plan whose `ticket:` matches; use its ticket for this branch (`branch:` frontmatter), else its spec, else its `## Decisions` (fast path).
3. The most recent spec in this project with `stage: ready` (or `status: doing`) (`nb.list("projects/<slug>/plans/")`, paths containing `/spec/SPEC-`); ambiguous → ask.
4. If nothing is found, ask the user where the spec is. If they say there isn't one, the **Spec** sub-agent will skip and report "no spec available".

### 3. Identify the standards sources

Search the repo for every file that documents how code should be written. When `CODING_STANDARDS.md` or `CONTRIBUTING.md` exists, it must be on the list. Also `nb.read` `projects/<slug>/GLOSSARY.md`, the ADRs in the touched area (a change that violates an accepted ADR is a **hard** Standards finding), and `projects/<slug>/LESSONS.md` — past retro lessons are findings you are expected to catch.

On top of whatever the repo documents, the Standards axis always carries the **smell baseline** below: a fixed set of Fowler code smells (_Refactoring_, ch.3) that applies even when a repo documents nothing. Two rules bind it:

- **The repo overrides.** A documented repo standard always wins; where it endorses something the baseline would flag, suppress the smell.
- **Always a judgement call.** Each smell is a labelled heuristic ("possible Feature Envy"), never a hard violation. Like any standard here, skip anything tooling already enforces.

Each smell reads *what it is* → *how to fix*; match it against the diff:

- **Mysterious Name**: a function, variable, or type whose name doesn't reveal what it does or holds. → rename it; if no honest name comes, the design's murky.
- **Duplicated Code**: the same logic shape appears in more than one hunk or file in the change. → extract the shared shape, call it from both.
- **Feature Envy**: a method that reaches into another object's data more than its own. → move the method onto the data it envies.
- **Data Clumps**: the same few fields or params keep travelling together (a type wanting to be born). → bundle them into one type, pass that.
- **Primitive Obsession**: a primitive or string standing in for a domain concept that deserves its own type. → give the concept its own small type.
- **Repeated Switches**: the same `switch`/`if`-cascade on the same type recurs across the change. → replace with polymorphism, or one map both sites share.
- **Shotgun Surgery**: one logical change forces scattered edits across many files in the diff. → gather what changes together into one module.
- **Divergent Change**: one file or module is edited for several unrelated reasons. → split so each module changes for one reason.
- **Speculative Generality**: abstraction, parameters, or hooks added for needs the spec doesn't have. → delete it; inline back until a real need shows.
- **Message Chains**: long `a.b().c().d()` navigation the caller shouldn't depend on. → hide the walk behind one method on the first object.
- **Middle Man**: a class or function that mostly just delegates onward. → cut it, call the real target direct.
- **Refused Bequest**: a subclass or implementer that ignores or overrides most of what it inherits. → drop the inheritance, use composition.

**Tests** are part of Standards too. Read the repo's test profile `projects/<slug>/TESTING.md` (its Rules, Default seams and Mock at). Pass the sub-agent these checks, the profile, `../tdd/tests.md` and `../tdd/mocking.md` pasted in full, and any plan/spec seam overrides (plan `Seams:` decision or spec `## Testing Decisions`). No profile → derive rules from the repo docs as above and suggest `/sw:tdd` to write one; don't build it from inside a review.

- **Missing test**: behaviour changed at an agreed seam, or an acceptance criterion, with no test exercising it. **Hard** when the profile's Rules require the test (e.g. "new GET endpoints need an e2e test"); otherwise a judgement call.
- **Off-seam test**: a test written against internals instead of an agreed seam.
- **Implementation-coupled**: mocks internal collaborators, tests private methods, asserts call counts/order, or verifies through a side channel (DB query instead of the interface).
- **Tautological**: the expected value is recomputed the way the code computes it, so it can't fail.
- **Mock past the boundary**: mocks something outside the profile's "Mock at" list (or, without a profile, something the repo owns rather than an external API, time or randomness).

### 4. Spawn both sub-agents in parallel

Issue both sub-agent calls together, in the foreground, and aggregate the reports they return.

**Standards sub-agent prompt** should include:

- Both diff commands and the commit list.
- The list of standards-source files you found in step 3, **plus the smell baseline and the test checks from step 3** pasted in full, with the test profile, `../tdd/tests.md`, `../tdd/mocking.md` and any seam overrides (the sub-agent has no other access to them).
- The brief: "Report, per file/hunk where relevant, (a) every place the diff violates a documented standard: cite the standard (file + the rule); and (b) any baseline smell you spot: name it and quote the hunk. Distinguish hard violations from judgement calls: documented-standard breaches and ADR violations can be hard, but baseline smells are always judgement calls, and a documented repo standard overrides the baseline. Give each finding its `file:line`. Skip anything tooling enforces. Report test findings under their own `### Tests` sub-heading."

**Spec sub-agent prompt** should include:

- Both diff commands and the commit list.
- The path or fetched contents of the spec, its `<!-- claude: … -->` instructions, and the paths of any `assets/` images it embeds (open them when a requirement is about how something looks).
- The brief: "Report: (a) requirements the spec asked for that are missing or partial; (b) behaviour in the diff that wasn't asked for (scope creep); (c) requirements that look implemented but where the implementation looks wrong. Quote the spec line for each finding, and give its `file:line` when it has one."

If the spec is missing, skip the Spec sub-agent and note this in the final report.

### 5. Aggregate

Present the two reports under `## Standards` and `## Spec` headings, verbatim or lightly cleaned. Do **not** merge or rerank findings, because the two axes are deliberately separate (see _Why two axes_).

End with a one-line summary: total findings per axis, and the worst issue _within each axis_ (if any). Don't pick a single winner across axes: that's the reranking the separation exists to prevent.

### 6. Write back to the notebook

1. `nb.write` the full report to `projects/<slug>/plans/<plan-slug>/reviews/YYYY-MM-DD-<topic>.md`
   (frontmatter `type: review`, `project`, `plan`, `created`, `spec:` or `ticket:` when there is one, and
   the number of findings as `hard: <n>` and `soft: <n>`, which slate shows with a code review). **Hard**: hard
   Standards violations, and spec requirements missing, partial or wrong. **Soft**: everything else.
2. **Board**: hard violations → a `## Fixes` checklist on the review page, one plain `- [ ] Fix: <one-line finding>` each, and frontmatter `status: awaiting-you` (the review is one card; its progress counts the fixes). Judgement-call smells get no line. Zero hard violations → `status: done` + `done:`, say so. When every fix is ticked, `nb.status(review, done)`.
3. If invoked from `build`, return the report so fixes can be committed on top; re-run this skill after fixes.

### 7. Findings on the code review page

Only when the project's `_config.md` row has `Code review` `on`, and what was reviewed is a ticket, or a plan built
without tickets, that has a code review page (`type: code-review`, its `page:` is that ticket or plan). Called from
`build`, leave this step to it: the page comes later, and `build` does this step then (its §6).

Each finding that isn't fixed, hard or soft, becomes a comment there for the user to decide on, at the end of
`## Comments`, one `nb.edit` each:

```markdown
- [ ] `src/a.ts:12` check: soft: What is wrong and what you'd do, in one or two sentences.
  > the line it is on
  at: <review_head, as a full sha>
```

- The mark is exactly `check: hard:` or `check: soft:`, after the location, with the text on the same line.
- The line number is the one in `review_head` (`git show <review_head>:src/a.ts`), and the `>` line what it says there.
  A removed line is `` `src/a.ts:-7` ``, with `at:` the full `review_base`. About no one line → `` `src/a.ts` ``, or no
  location for the whole change, and no `>`.
- One that is there already, ticked or not, with its `check:` or without (the user kept it), isn't written again,
  also when its line has moved.
- Never tick, reword or remove a comment that is there. The user keeps a finding, which makes it their comment,
  or dismisses it.

## Why two axes

A change can pass one axis and fail the other:

- Code that follows every standard but implements the wrong thing → **Standards pass, Spec fail.**
- Code that does exactly what the issue asked but breaks the project's conventions → **Spec pass, Standards fail.**

Reporting them separately stops one axis from masking the other.
