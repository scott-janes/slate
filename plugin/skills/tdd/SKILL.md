---
name: tdd
description: "Test-driven development reference for sw:build: red → green at agreed seams, what a good test is, where mocks are allowed, the anti-patterns. Run directly to build or fix something test-first outside the plan flow."
argument-hint: "[what to build or fix]"
disable-model-invocation: true
---

<!-- Forked from mattpocock/skills @ 49dd158 (plugin 1.3.1): engineering/tdd (SKILL.md, tests.md, mocking.md). Additions: per-project TESTING.md profile (commands, rules, default seams), plan/spec seam overrides, notebook glossary. -->

# Test-Driven Development

TDD is the red → green loop. This skill is the reference that makes the loop
produce tests worth keeping: what a good test is, where tests go, the
anti-patterns, and the rules of the loop. Every section applies on every
cycle: consult them before and during the loop, not after.

Test names and interface vocabulary follow the project's glossary
(`projects/<slug>/GLOSSARY.md` via `../notebook/SKILL.md`, when the space is
available); respect ADRs in the area you're touching.

## The repo's test profile comes first

How a repo tests is a property of the repo, not of a plan, so it's written
down once: `projects/<slug>/TESTING.md` in the notebook (one `## <repo>`
section per repo when several repos share a project). Every skill that
tests or reviews tests reads it **first** and doesn't rediscover what's in it.

**It exists** → `nb.read` it and follow it over anything below. Load any
repo testing skill it names. If what you see in the repo contradicts it (a
command fails, tests moved), say so and offer a one-line fix to the profile;
don't silently work around it.

**It's missing** (or has no section for this repo) → build it once:

1. Look it up (facts are your job): `CLAUDE.md` / `AGENTS.md` test rules, a
   repo testing skill or rules file (`.claude/skills/*test*`,
   `.cursor/rules/*test*`, `CONTRIBUTING.md`), `package.json`/Makefile/CI
   for the commands, and the existing tests for runner, location, naming,
   fixtures and helpers.
2. Draft the profile below and show it. The user confirms or corrects it
   (one round, suggestions pre-filled, like a grill round).
3. `nb.write` it, then continue.

```markdown
---
type: testing
project: <slug>
updated: 2026-01-14
---
# Testing — <slug>

## <repo basename>

**Commands**
- all tests: `npm test` · single file: `npm test -- <path>`
- typecheck: `npx tsc --noEmit` · lint: `npm run lint`
- e2e: `npm run test:e2e` (needs `npm run docker:up`)

**Layout** — unit tests beside the code as `*.spec.ts`; e2e in `test/`;
helpers in `test/utils/`.

**Rules** (from the repo — hard in review)
- every service method gets a unit test
- every new GET endpoint gets at least one e2e test

**Default seams** — where tests go unless a plan says otherwise
- HTTP endpoint (e2e through the controller) — catches wiring, guards,
  validation; misses edge cases in services
- service public methods (unit, repositories faked at the boundary) —
  catches business logic; misses wiring

**Mock at** — Firebase auth, external HTTP APIs, time. Never: our own
services or repositories (use the emulators / test DB).

**Skill** — load `nestjs-testing` before writing tests.
```

Repo rules win: where the profile requires a test this skill wouldn't (a
per-method unit test, say), write it anyway.

## What a good test is

Tests verify behaviour through public interfaces, not implementation
details. Code can change entirely; tests shouldn't. A good test reads like a
specification: "user can checkout with valid cart" tells you exactly what
capability exists, and it survives refactors because it doesn't care about
internal structure.

See [tests.md](tests.md) for examples and [mocking.md](mocking.md) for when
mocks are allowed (system boundaries only).

## Seams: where tests go

A **seam** is the public boundary you test at: the interface where you
observe behaviour without reaching inside. Tests live at seams, never against
internals.

**Test only at agreed seams.** Agreed means one of:

- the profile's **Default seams** — agreed once for the repo, never
  re-asked;
- a plan or spec that adds or overrides seams for this feature (the plan's
  `Seams:` decision, or the spec's `## Testing Decisions`) — those win for
  that work.

Need a seam that's in neither (a new module with no natural default) →
propose it with a one-line note on what it catches and misses, and wait for a
yes. No test at an unconfirmed seam. If the new seam is one future work will
reuse, offer to add it to the profile's Default seams.

You can't test everything; agreeing seams up front puts the effort on the
critical paths and complex logic instead of every edge case. When the shape
of the interface itself is in question (how deep the module is, where the
seam belongs), use the `codebase-design` skill's vocabulary if it's
available.

## Anti-patterns

- **Implementation-coupled**: mocks internal collaborators, tests private
  methods, or verifies through a side channel (querying the database instead
  of using the interface). The tell: the test breaks on a refactor when
  behaviour hasn't changed.
- **Tautological**: the expected value is recomputed the way the code
  computes it (`expect(add(a, b)).toBe(a + b)`, a hand-derived snapshot, a
  constant asserted equal to itself), so it passes by construction. Expected
  values come from an independent source: a known literal, a worked example,
  the spec or ticket's acceptance criteria.
- **Horizontal slicing**: all tests first, then all implementation. Bulk
  tests verify _imagined_ behaviour and lock in structure before you
  understand the implementation. Work in **vertical slices**: one test → one
  implementation → repeat, each a tracer bullet informed by the last cycle.

## Rules of the loop

- **Red before green.** Write the failing test, run it, and see it fail for
  the right reason (the assertion, not a typo or missing import). Then only
  enough code to pass it. No speculative features.
- **One slice at a time.** One seam, one test, one minimal implementation per
  cycle.
- **Acceptance criteria drive the slices.** Each criterion in the ticket or
  plan `## Ticket` should end up covered by at least one test at a seam; note
  any you deliberately leave uncovered and why.
- **Refactoring is not part of the loop.** It belongs to review (`check`),
  not the red → green cycle.
