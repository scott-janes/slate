# From idea to done

The whole lifecycle on one page. Each step lists the slate key, the Claude
command, the Page it writes and the Board column it shows in. Either side can
drive any step: what slate writes, Claude reads, and the other way round.

| Step | In slate | In Claude | Page | Board |
|---|---|---|---|---|
| 1. Idea | `a` in TODAY, or `⌘⇧Space` from anywhere | none | `todo.md` or `inbox/` | not on the Board |
| 2. Inbox | `SPC 2`, **No project** | `/sw:triage` | `inbox/*.md` | not on the Board |
| 3. Plan | `SPC n t` (Plan), or `P` on a todo | none | `inbox/<slug>.md`, `status: awaiting-you`, `stage: draft` | Awaiting you, No project |
| 4. Grill + project | `f` moves it, `<cr>` on the round answers | `/sw:grill "<path>"` | `projects/<p>/plans/<slug>/` | Awaiting you, then Done |
| 5. Spec | `<cr>` opens it to read | `/sw:spec` | `spec/SPEC-*.md` | Awaiting you |
| 6. Tickets | `SPC 2`, the Board | `/sw:tickets` | `tickets/TICK-*.md` | To do |
| 7. Build | `SPC c` on the ticket | `/sw:build TICK-NNN` | the code, and notes on the ticket | Doing |
| 8. Check | `<cr>` opens the review | `/sw:check` | `reviews/*.md`, one Fix card per problem | Awaiting you |
| 9. Done | `x` on the card | none | `status: done` | Done |

## Moving a plan to a project

A plan may stay with no project until you grill it. There are two ways to give it a
project, and both end in `projects/<p>/plans/<slug>/`:

- **In slate:** press `f` on the plan (PLAN's sidebar, a Board card, or the
  Files list in WRITE; the palette's **Move to project…** works anywhere).
  Pick a project, or **New project…**, and `<cr>` moves it. A toast says
  where it went.
- **In Claude:** `SPC c` copies `/sw:grill "<path>"`. Claude asks which
  project first, then moves the folder for you.

The plan's folder moves whole, so its grill rounds and links come with it,
and `project:` is set in its frontmatter.

## Where the Board column comes from

Each Page is one card. Its column is its frontmatter `status:`, one word
per column and the same words on every type: `awaiting-you`, `todo`,
`doing`, `blocked`, `done` (an open grill round is Awaiting you, an
answered one Done). No `status:` is To do.

A plan's or spec's `stage:` says where it is in its lifecycle: a plan goes
`draft` → `grilling` → `grilled` → `specced`, a spec `draft` → `ready`.
The card shows it as a pill and it picks the card's action and next step,
but it never decides the column.

Pages written before this carry `state:` instead. slate still reads it for
now, through one table, and never writes it: moving such a card rewrites
the line. `slate migrate-status <space> --dry-run` lists every Page it
would change; without `--dry-run` it rewrites them in place (only the
`state:`/`status:`/`stage:` lines) and commits `slate: migrate status`.

Progress is the ticked criteria, or a round's answered questions.

Next: [The Board and cards](04-board-and-cards.md).
