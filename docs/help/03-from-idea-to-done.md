# From idea to done

The whole lifecycle on one page. Each step lists the slate key, the Claude
command, the Page it writes and the Board column it shows in. Either side can
drive any step: what slate writes, Claude reads, and the other way round.

| Step | In slate | In Claude | Page | Board |
|---|---|---|---|---|
| 1. Idea | `a` in TODAY, or `⌘⇧Space` from anywhere | none | `todo.md` or `inbox/` | not on the Board |
| 2. Inbox | `SPC 2`, **Unfiled** | `/sw:triage` | `inbox/*.md` | not on the Board |
| 3. Plan | `SPC n t` (Plan), or `P` on a todo | none | `inbox/<slug>.md`, `state: draft` | To do, Unfiled |
| 4. Grill + project | `f` files it, `<cr>` on the round answers | `/sw:grill "<path>"` | `projects/<p>/plans/<slug>/` | Awaiting you, then Done |
| 5. Spec | `<cr>` opens it to read | `/sw:spec` | `spec/SPEC-*.md` | Awaiting you |
| 6. Tickets | `SPC 2`, the Board | `/sw:tickets` | `tickets/TICK-*.md` | To do |
| 7. Build | `SPC c` on the ticket | `/sw:build TICK-NNN` | the code, and notes on the ticket | In progress |
| 8. Check | `<cr>` opens the review | `/sw:check` | `reviews/*.md`, one Fix card per problem | Awaiting you |
| 9. Done | `x` on the card | none | `state: done` | Done |

## Filing a plan to a project

A plan may stay unfiled until you grill it. There are two ways to give it a
project, and both end in `projects/<p>/plans/<slug>/`:

- **In slate:** press `f` on the plan (PLAN's sidebar, a Board card, or the
  Files list in WRITE; the palette's **File to project…** works anywhere).
  Pick a project, or **New project…**, and `<cr>` moves it. A toast says
  where it went.
- **In Claude:** `SPC c` copies `/sw:grill "<path>"`. Claude asks which
  project first, then moves the folder for you.

The plan's folder moves whole, so its grill rounds and links come with it,
and `project:` is set in its frontmatter.

## Where the Board column comes from

Each Page is one card. Its column follows its frontmatter: `draft` and
`todo` are To do; `review` and open grill rounds are Awaiting you;
`in-progress`, `blocked` and `done` map straight across. Progress is the
ticked criteria, or a round's answered questions.

Next: [The Board and Page cards](04-board-and-page-cards.md).
