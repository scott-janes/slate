# Reference: extras

## Pipeline and stack

`i` on a plan card (or any card of the plan) shows its **pipeline**: Idea →
Grill → Spec → Tickets → Build → Check → Done, each stage with its state
and the Pages it holds. `s` shows its **stack**: the tickets in the order
they build, each after the ones in its `blocked_by`, with its wave and its
repo status; `o` opens a ticket's PR. `<esc>` goes back to the Board. A
ticket's own header shows its wave as a pill too.

## Repo status on tickets

Ticket cards show where their code is, from the project's row in
`_config.md`:

- **Stacked**: the ticket's `branch:`, commits ahead of and behind the
  base branch, uncommitted files while it is checked out, the last commit,
  and its PR and CI from GitHub's `gh` (`PR #12 open`, `CI failing`).
- **Trunk**: the commits on the base branch whose subject starts
  `TICK-NNN:`.

slate asks `git` and `gh` in the background and keeps each answer about 20
seconds, so the Board never waits.

## Jira badge

A plan with a `ticket:` in its frontmatter shows the Jira key and
`ticket_type:`; a click opens the issue. slate never calls Jira: the jira
skill writes these.

## INSIGHTS

`SPC t i`, **Insights** in the palette, or Settings → Insights. Every
number comes from your Spaces and their git history; INSIGHTS writes
nothing but the weekly review.

| Tile | Counts |
|---|---|
| Done per day | cards and tasks done in the range, a bar a day |
| Cycle time | days from Doing to Done: median, p90, the last six weeks |
| Grill rounds answered | rounds answered and open, suggestions accepted, time to answer |
| Blocked by reason | the cards Blocked now, grouped by their `blocked_reason:` (`no reason` for none) |
| Stale work | open cards and tasks unchanged for 7 days or more |
| Per project | open, in progress, blocked and done, per project |

Work here is the agent's, not your todos; grill rounds count only in their
own tile. A Space that isn't a git repository has no cycle time or edits.

**The weekly review** (`SPC t w`) writes
`reviews/weekly/<YYYY>-W<NN>.md` once: the week's work done, rounds
answered, Pages made and lines changed, then **Notes** for you. Running it
again opens the Page as it is.

## slate's MCP tools

`make install` and Connect give Claude Code slate's MCP server (`slate
mcp`), so you can ask Claude in plain words. Every tool takes an optional
`space` (the default Space when left out); a Page is a path, a `uid:` or a
`slate://` link.

| Tool | Does |
|---|---|
| `spaces` | the Spaces, their folders and which are read-only |
| `read` `write` `edit` | read a Page; write a whole one; replace one exact piece |
| `cards` | the Board's cards |
| `set_page` | moves a card to a column, sets its priority or ticks it Done |
| `tasks` `set_task` | your todos and tasks; tick one or set its priority |
| `create_tickets` | a plan's tickets in one call, from what each says: slate numbers, links and lists them |
| `create_grill_round` | asks you questions: a round made from them |
| `answer_grill` | accepts a suggestion or writes an answer |
| `wait_for_answers` | waits until a round is answered in slate |
| `start_run` | starts a step slate sent to this computer, once the ticket is there |
| `search` | full-text or semantic search |
| `resolve` | finds a Page; `copy_link` gives its `slate://` link |
| `templates` `create_from_template` | the templates; a Page from one |

An agent can't `write` over a Page it hasn't read, or one that changed since
it last read it (you typed in it, a sync brought a newer one): nothing is
written, and it is told what changed so it can read the Page again.

Edits change only their own lines, and a read-only Space refuses every
write.

## Migrations

- `slate migrate-status <space>` rewrites an old `state:` line as
  `status:` and `stage:` (`--dry-run` lists them first).
- `slate migrate-sessions <space>` moves old `agent_session:` lines into
  slate's data folder.
- Both refuse to start while a Page they would change has uncommitted
  edits; commit or stash those first.
