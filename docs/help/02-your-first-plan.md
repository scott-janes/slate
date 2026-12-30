# Your first plan

One idea, from a passing thought to shipped code. The feature is made up
("a word count in the status bar"); every button, key and command is real.
It assumes [Start here](01-start-here.md) is done.

| Step | In slate | In the agent (terminal) | Page | Board |
|---|---|---|---|---|
| Idea | **Add todo** (`a`) in TODAY, or `⌘⇧Space` from any app | none | a line in `todo.md` | not on the Board |
| Plan | **Plan** (`P`) on the todo | none | `inbox/<the todo>.md`, `stage: draft` | Awaiting you, No project |
| Grill | **Run ▸ Grill with Claude** | `/sw:grill "<path>"` | `grill/round-01.md` in the plan's folder | Awaiting you |
| Spec | **▶ Write spec** (a large plan) | `/sw:spec` | `spec/SPEC-001-<topic>.md` | Awaiting you: Approve spec |
| Tickets | **▶ Make tickets** | `/sw:tickets` | `tickets/TICK-NNN-<topic>.md` | listed on the plan's card |
| Build | **▶ Build** | `/sw:build` | the code, then `## Outcome` on the ticket or plan | Doing |
| Check | runs after Build | `/sw:check` | `reviews/<date>-<topic>.md` | Awaiting you while it has fixes |
| Done | the skills, or `x` | none | `status: done` | Done |

Each column on the right is the Page's frontmatter `status:`; its `stage:`
says how far a plan has got (see [Pages, cards and Spaces](03-pages-cards-and-spaces.md)).

## Catch the idea

1. In TODAY, **Add todo** (`a`), type `Word count in the status bar`,
   `<cr>`. It is a line in `~/chalk/todo.md`.
2. **Plan** (`P`) on it makes `inbox/Word count in the status bar.md` from
   the Plan template, ticks the todo and links it to the plan.
3. The plan waits in Awaiting you as **Review plan**. Open it there, or
   with `⌘P` and its name, and write two lines: what you want and why.

## Grill it

4. The header's **Run ▸ Grill with Claude** (`⌘↩`), or the plan card's
   **▶ Grill** on the Board, runs `/sw:grill`. The
   plan has no project yet, so slate asks: pick one (or type a name and
   **New project**), then give its repo's folder, `~/code/my-app`. slate
   writes `project:` on the plan and the project's row in `_config.md`.
5. The agent moves the plan into `projects/my-app/plans/<date>-word-count/`
   and writes `grill/round-01.md` there. slate opens the round.
6. Answer it, one question at a time ([Grill rounds](05-grill-rounds.md)):
   - Q1 has a good suggestion: **Accept suggestion** (`<c-y>`).
   - Q2 needs your view: type `words only, not characters`, **Save** (`<c-s>`).
   - Q3 makes no sense: **Ask Claude to rephrase** (`<c-c>`; the button
     names the agent).
7. You never tell the agent you're done: it waits on slate and carries on as
   soon as the last question is answered, with another round or with the
   plan's `## Decisions`, `stage: grilled` and a size.

## Build

8. A **small** plan (one PR's worth) shows **▶ Build** on its card. Click
   it: the agent opens in a terminal, in your repo. It reads the project's
   `TESTING.md` (the first build writes it, and asks you), writes a failing
   test, makes it pass and commits.
9. A **large** plan shows **▶ Write spec** instead. Approve the spec
   (`<cr>` on its card, then **Approve**), click **▶ Make tickets**, and the
   plan's card lists its tickets with **▶ Build** on the next one.

## Check and finish

10. Build runs `/sw:check` itself. A review with problems waits in
    Awaiting you with a `## Fixes` list. Tell the agent "fix the first two,
    drop the third", or fix one yourself and tick it.
11. The plan ends with `## Outcome` (what shipped, commits, tests) and
    `## Follow-up`; a real follow-up is also a todo, so it shows in TODAY.
12. The agent never pushes unless you ask: "push and open the PR".

Near a usage limit or done for the day, `/sw:handoff word count
follow-ups`; tomorrow `/sw:pickup` carries on.

## The same from the terminal

Every step is also a command you paste into your agent, opened in your
repo: `SPC c` on the open Page copies the next one (`/sw:grill "<path>"`,
`/sw:build`, …). Without slate's MCP server the agent can't wait on slate,
so after answering a round, say `next` to it.
