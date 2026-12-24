# A day with slate

One idea, from a passing thought to shipped code, swapping between slate and
Claude. The feature is made up ("a word count in the status bar"); every key
and command is real. slate is open on `chalk`, Claude is connected
([Driving from Claude](10-driving-from-claude.md)), and a terminal is in the
repo.

## Start

1. slate opens in TODAY (`SPC 5`): your todos and what is waiting on you.
   `SPC 2` shows the Board, with Awaiting you first.
2. In the terminal, `claude`, then `/sw:pickup`. It shows the latest handoff
   and what is in flight. Pick one, or carry on below.

## Catch the idea

3. In TODAY, `a`, type `Word count in the status bar`, `<cr>`. It is a todo
   in `~/chalk/todo.md`.
4. Worth a plan? `P` on it makes `inbox/Word count in the status bar.md`
   from the Plan template, ticks the todo and links it to the plan.
5. Open the plan (`SPC f f`, type `word`) and write two lines under
   `## Problem`: what you want and why. On the Board it is in To do, marked
   **Not in a project · `f` to file**.

## Grill it

6. With the plan open, `SPC c` copies
   `/sw:grill "/Users/you/chalk/inbox/Word count in the status bar.md"`
   (`G` on the todo in TODAY copies the same). Paste it into Claude.
7. Claude takes the project from the repo (or asks), moves the plan to
   `projects/slate/plans/<date>-word-count/plan.md`, and writes
   `grill/round-01.md` beside it. (A plan this small may get lite mode, a
   table in `plan.md`; add `rounds` to the command to follow along here.)
8. `SPC 2`: the round is in Awaiting you, "Grill: Word count in the status
   bar #1 · Answer 4 questions". `<cr>` opens it full screen.
   - Q1 has a good suggestion: `<C-y>`.
   - Q2 needs your view: `i`, type `words only, not characters`, `<C-s>`.
   - Q3 makes no sense: `<C-c>` asks Claude to rephrase it. It stays open.
   - `<esc>` goes back to the Board.
9. In Claude, `next` (or `gn` in the round and paste). Claude rewords Q3 and
   asks again; answer it in slate, or say "answer Q3 with: hide it in zen".
   Then `next` again.
10. When nothing is left, `plan.md` gets `## Decisions` and
    `state: grilled`, and the plan moves to To do. One PR's worth, so the
    next step is the fast path, and `SPC c` on the plan now copies
    `/sw:build`.

## Build

11. `/sw:build`. Claude reads `TESTING.md`, writes a failing test, makes it
    pass and commits. slate is a trunk project, so each acceptance criterion
    is its own commit on `main`; a stacked project gets a branch instead.
12. The plan's card is in In progress while it works.

## Review

13. Build runs `/sw:check` itself. A review with hard problems waits in
    Awaiting you with its `## Fixes`, one `Fix: …` line each. `<cr>` reads
    it. Tell Claude "fix the first two, drop the third", or fix one yourself
    and tick its line.
14. `plan.md` now ends with `## Outcome` (what shipped, commits, tests) and
    `## Follow-up`. A real follow-up is also a new line on `todo.md`, so it
    shows in TODAY.
15. With the fixes done, the review and the plan move to Done.

## Ship and wrap up

16. On a PR-based repo, say "push and open the PR"; Claude never pushes
    unless asked. On a trunk, local-only repo there is nothing to push.
17. Near your usage limit, or done for the day: `/sw:handoff word count
    follow-ups`. A "Continue: …" card waits in Awaiting you.
18. After a bumpy session, `/sw:retro`; the lessons you accept go into
    `LESSONS.md`.
19. In TODAY, `>` pushes anything left to tomorrow.

Tomorrow starts again at step 2, and `/sw:pickup` finds the handoff.

## The bigger version

If grilling shows several PRs, step 10 is different: `/sw:spec`, approve the
spec (`<cr>` then `a` on its card), then `/sw:tickets` and approve the order
in chat. Each ticket is a card in To do, built in turn with
`/sw:build TICK-001`, `/sw:build TICK-002`, … On a stacked project each is
one layer of the stack, with its own PR and its own check.
