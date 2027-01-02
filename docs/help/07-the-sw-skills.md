# The sw skills

The `/sw:` skills are a Claude Code plugin (usable from OpenCode and T3
Code too) that takes an idea to built code through Pages in your Space.
slate runs them for you ([Running agents](08-running-agents.md)), or you
type them in your agent, opened in your repo. Any skill that takes a Page takes a path, a plan's
name, a Jira key, a topic or a `slate://` link.

## Copy for agent

`SPC c` copies the command that carries the open Page on, with its
`slate://` link, so it works on any computer with the Space and after the
Page moves. The agent finds the Page through slate's MCP server. A Page
without a `uid:` gets one. If the step runs with OpenCode or T3 Code
(Settings → Agents), it copies "Read the skill at …" instead of `/sw:`; that
names a skill file on this computer.
The run buttons run the same command.

| The Page | Copies |
|---|---|
| a plan in `draft`, `grilling` or `proposed`, or a grill round | `/sw:grill` |
| a plan still in `inbox` or `needs-triage`, in any folder | `/sw:triage` |
| a grilled plan whose folder has tickets | `/sw:build` (the next ticket) |
| a grilled plan with a spec and no tickets | `/sw:tickets` |
| a grilled plan, `size: small` | `/sw:build`, straight from its Decisions |
| a grilled plan, `size: large` | `/sw:spec` |
| a grilled plan with no size | `/sw:spec`; `/sw:build` when it has a `## Ticket` section |
| a specced plan whose folder has tickets, or a ticket | `/sw:build` |
| a specced plan with no tickets | `/sw:tickets` |
| a spec | `/sw:tickets` |
| a handoff | `/sw:pickup` |
| any other Page in the Inbox | `/sw:triage` |

The first row that fits wins: a plan's folder outranks its stage.

## The skills

- **/sw:grill** interviews you before anything is built: rounds in slate
  by default ([Grill rounds](05-grill-rounds.md)), `lite` for a small plan
  (a table in `plan.md`) or `chat` in the terminal. A plan with no project
  is moved into one first. It ends with `## Decisions`, `stage: grilled`
  and a `size:`.
- **/sw:spec** writes up what was decided as `spec/SPEC-001-<topic>.md`,
  which waits as **Approve spec**.
- **/sw:tickets** splits the spec into `tickets/TICK-NNN-<topic>.md`, each
  one PR with its `blocked_by:` and `branch:` (a branch on every flow, for
  building it in a worktree). Tickets that edit the same files wait on one
  another. You approve the order.
- **/sw:build** builds the next ready ticket (or the one you name, or a
  small plan: the fast path) test-first, through `/sw:tdd`. It moves the
  card to Doing, never pushes unless asked, and writes `## Outcome` and
  `## Follow-up` when it is done. With
  [code reviews](09-review-and-history.md#code-reviews) on, it stops at
  Awaiting you for you to read the code first, and acts on the comments you
  send back.
- **/sw:check** reviews the change two ways, against the repo's rules and
  against what was asked. Problems become a `## Fixes` list on a review
  that waits in Awaiting you; a clean review goes to Done. With code reviews
  on, what it found and build didn't fix is in the code review, for you to
  [keep or dismiss](09-review-and-history.md#what-check-found).
- **/sw:triage** sorts the Inbox: each Page gets a category and a stage,
  and the ones worth doing move into a project.
- **/sw:pickup** starts a session from the latest handoff; **/sw:handoff**
  ends one, before a long session hits its limit.
- **/sw:retro** suggests changes after a bumpy session; the lessons you
  accept go into `LESSONS.md`, which build and check read every time.
- **/sw:jira** pulls a Jira ticket into a plan, refreshes it, and drafts
  subtasks it creates only after you say yes.

## Projects and TESTING.md

`_config.md` at the Space's root maps each project to its repo, base
branch and flow. **Stacked** (the default) is one branch and PR per ticket;
**trunk** commits straight onto the base branch. A trunk ticket built in a
worktree works on its own branch instead; when it's done, build rebases it
onto the base and fast-forwards the main checkout to it. If the rebase
conflicts or the main checkout isn't clean on the base branch, it merges
nothing and the ticket waits in Awaiting you, with the reason on the
ticket. slate fills the row in the first time it runs on the project.

How a repo tests is written once, in `projects/<project>/TESTING.md`: its
commands, rules and where tests go. The first build writes it and asks you
to confirm it.

## New ideas mid-plan

An idea that doesn't change the work in hand becomes a new plan for later,
not another ticket on this one: capture it (`⌘⇧Space`) and plan it next.
