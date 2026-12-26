---
name: pickup
description: "Start-of-session: show what's waiting on you and what's in flight for this repo's project (latest handoff, open grill rounds, doing and blocked tickets), refresh changed Jira tickets, and load the context to continue the one you pick."
argument-hint: "[plan slug | ENG-123 | slate:// link | all]"
disable-model-invocation: true
---

# pickup — the way into a session

`handoff` ends a session; this starts one. Load `../notebook/SKILL.md` (and
its references) first, resolve the project from the current repo (argument
`all` → every project).

## 1. Gather (read-only, quick)

In parallel:

- **Board**: `nb.pages` for this project (plus open `nb.tasks`) → group by
  column (Awaiting you, Doing, Blocked), `priority:` 1 first.
- **Latest handoff**: newest `projects/<slug>/handoffs/*.md` still
  `status: awaiting-you`.
- **Git**: current branch, uncommitted changes, and whether the branch
  matches a ticket's `branch:` or a plan's Jira key.
- **Jira**: for each open plan (not `done`) with a `ticket:`, **jira refresh**
  (`../jira/SKILL.md`). Only report plans whose ticket changed.

## 2. Show — short

```
<project> · on <branch> (<clean | N uncommitted>)

Continue: <handoff focus> — <handoff page>          ← if any
Doing: TICK-002 export (feat/ENG-142-02-export) · …
Waiting on you: grill round 03 (4 Qs) · spec review SPEC-001 · …
Blocked: TICK-004 — <reason>
Ticket changed: ENG-142 — AC added "…"
```

At most ~10 lines. Then one recommendation: the current branch's work if it
matches something, else the handoff, else the top-priority `awaiting-you`.
Ask which to continue.

## 3. Load what they pick

- **Handoff** → read it in full, verify any state it claims (branches, PRs)
  before trusting it, `nb.status(handoff, done)`, then follow its "next
  command".
- **Grill round** → hand over to `../grill/SKILL.md` (it resumes from the
  round file).
- **Ticket / plan in progress** → hand over to `../build/SKILL.md` with that
  reference; switch to its branch first if the tree is clean (ask if not).
- **Spec / review awaiting you** → open it, summarise what needs deciding,
  wait.

Don't change any state in steps 1–2; only the work you pick up moves.
