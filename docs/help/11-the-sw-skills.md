# The sw skills

The `/sw:` skills are a Claude Code plugin that takes an idea to built code
through Pages in `chalk`. You type them in Claude Code, from inside the repo
you are working on. [From idea to done](03-from-idea-to-done.md) has the map;
this page has each step.

Anywhere a skill takes a Page you can give it a path, a plan slug, a Jira
key, a topic or a `slate://` link. `SPC c` in slate copies the right command
for the open Page.

## Projects and flow

`~/chalk/_config.md` maps each repo to a project **slug** (a short name such
as `slate`), a base branch and a **flow**:

| Flow | Means |
|---|---|
| `stacked` | one branch and PR per ticket, each on the branch of the ticket that blocks it (the default) |
| `trunk` | no branches or PRs: commits go straight onto the base branch, tickets in order |

A repo with no row gets its folder name as the slug. A project's Pages live
in `projects/<slug>/`, each plan in its own folder, `plans/<plan-slug>/`.

## Every session: pickup and handoff

- `/sw:pickup` (or `/sw:pickup all`) starts a session: the latest handoff,
  what waits on you, and what is in progress or blocked. Pick one and it
  loads the context.
- `/sw:handoff <what the next session is for>` ends one. It writes
  `projects/<slug>/handoffs/<date>-<time>.md`, titled "Continue: …", which
  sits in Awaiting you until a pickup takes it over. Hand off before a long
  session hits its limit, not after.

## /sw:triage

Sorts the Inbox: each Page gets a category (bug, enhancement, note, plan)
and a stage (needs-triage, needs-info, ready-for-plan, ready-for-spec,
wontfix). One that needs something from you waits in Awaiting you. The ones
worth doing move into a project's `plans/` and leave a pointer behind.
Plain words work too: "triage the Inbox", "what's waiting on me?".

## /sw:grill

The interview before anything is built: `/sw:grill ENG-123`,
`/sw:grill inbox/my idea`, `/sw:grill caching for the feed`. A plan with no project
is moved to a project first (Claude asks which). Claude reads the plan
again on every `next`, never its chat memory. It picks one of three modes and
says which; add `rounds`, `lite` or `chat` to choose yourself:

| Mode | When | Where you answer |
|---|---|---|
| rounds | the default | one Page per round, `grill/round-01.md`, answered in slate (see [Grill rounds](05-grill-rounds.md)) |
| lite | one PR's worth with fewer than about 5 open decisions | a `## Decisions needed` table in `plan.md` |
| chat | you would rather stay in the terminal | in Claude; each round is still written to its file, ticked, as the record |

**Lite.** The table sits after `## Problem` and the plan waits in Awaiting
you while it is there:

```markdown
## Decisions needed

| # | Question | Recommended | Answer |
|---|---|---|---|
| 1 | Sessions: JWT or server-side? | server-side — revocation is required | |
```

Leave Answer blank to accept the recommendation, or type your own; then say
`next`. The answers move into `## Decisions` and the table goes. A lite plan
always goes on to `/sw:build`. If it grows past one PR, grill says so and
switches to rounds.

When nothing is left to ask, `plan.md` gets `## Decisions` and
`stage: grilled`, and Claude names the next step: `/sw:build` for one PR,
`/sw:spec` for more.

## /sw:spec and /sw:tickets

For work bigger than one PR. `/sw:spec` writes up what was decided (no
interview) as `spec/SPEC-001-<topic>.md`, which waits in Awaiting you as
**Approve spec**: `<cr>` on it in slate, then `a`, or say "approved" in
Claude. Then
`/sw:tickets` splits it into `tickets/TICK-NNN-<topic>.md`, each one PR with
its `blocked_by:` and `branch:`. You approve the order in chat. For a Jira
Story it offers subtasks and creates them only after you say yes.

## /sw:build

`/sw:build` takes the next ready ticket, `/sw:build TICK-003` a given one,
and `/sw:build <plan slug>` a grilled plan with no spec or tickets (the fast
path; on a stacked project its branch is `feat/<KEY>-<topic>`). It works
test-first, moves the card to Doing, and stops to ask rather than
stash your uncommitted changes. On a trunk project it commits once per
acceptance criterion. It never pushes or opens a PR unless you ask; a
stack is submitted with `gh-stack`.

When it finishes, it writes two sections onto the ticket (or the plan):

- `## Outcome`: what shipped, the branch and commits, the tests per seam
  and their results, anything no test covers, and a link to the review.
- `## Follow-up`: loose ends, one checkbox each, or "none". Each one that
  is real work also goes on `todo.md` as a line linking back (or, if bigger,
  an Inbox note), so it shows in TODAY and in your next triage.

Then it runs `/sw:check`.

## /sw:tdd and TESTING.md

How a repo tests is written once, in `projects/<slug>/TESTING.md`: its
commands, rules, default seams (where tests go) and what may be mocked. The
first skill that needs it writes it and you confirm it. `/sw:build` works
through `/sw:tdd`; run `/sw:tdd fix the login loop` to work test-first
outside a plan.

## /sw:check

The review: `/sw:check main`, `/sw:check HEAD~3 TICK-004`. Two reviews run
side by side, **Standards** (repo rules, ADRs, `LESSONS.md`, tests) and
**Spec** (does the code do what was asked?). The report goes to the plan's
`reviews/<date>-<topic>.md`. Hard problems become a `## Fixes` checklist,
one `Fix: …` line each, and the review waits in Awaiting you until they are
ticked or you drop them. A clean review goes straight to Done.

## /sw:retro

After a bumpy session. It suggests changes to the agent's setup (how it
finds things, checks, steering files) in `projects/<slug>/retros/<date>.md`;
the ones you accept become a checklist there, and lessons go into
`LESSONS.md`, which build and check read every time.

## /sw:jira

| Type | Does |
|---|---|
| `/sw:grill ENG-123` | pulls the ticket into `plan.md` under `## Ticket` |
| `/sw:jira refresh` | reads it again; a change that clashes with a decision becomes a question |
| `/sw:jira create subtasks` (or `bug`, `story`) | shows drafts and creates nothing without your yes |

grill, build and pickup refresh the ticket by themselves.

## Instructions in a Page

A `<!-- claude: … -->` line is an instruction to the skills for that Page
(see [Links and Copy for Claude](07-links-and-copy-for-claude.md)). grill,
build and check follow them, and no skill deletes them. grill and build open
the images a plan embeds.

## Updating the skills

Claude Code runs a copy of the plugin. After changing the skills, run
`/plugin marketplace update agentic-workflow` in Claude Code and restart.

Next: [A day with slate](12-a-day-with-slate.md).
