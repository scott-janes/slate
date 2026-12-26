---
name: handoff
description: "Compact the current conversation into a handoff document in the project's notebook folder, so /sw:pickup can continue it in a fresh session."
argument-hint: "What will the next session be used for?"
disable-model-invocation: true
---

<!-- Forked from mattpocock/skills @ 49dd158 (plugin 1.3.1): productivity/handoff. -->

Load `../notebook/SKILL.md` first.

Write a handoff document summarising the current conversation so a fresh agent can continue the work. Save it with `nb.write` to `projects/<slug>/handoffs/YYYY-MM-DD-HHMM.md` (frontmatter `type: handoff`, `project`, `created`, `status: awaiting-you`) — the notebook, not the temporary directory, so it syncs and shows up for the next session.

Start the document with the date and time you wrote it, and tell the next agent that every claim was true then but may have moved on: check any state (branches, PRs, issues) before acting on it.

Include a "suggested skills" section in the document, naming which skills the next agent should load (`/sw:grill`, `/sw:spec`, `/sw:tickets`, `/sw:build`, `/sw:check`, `/sw:retro`), and the exact next command to run (e.g. `/sw:build TICK-003`). Record the current repo root, branch and plan slug.

Do not duplicate content already captured in other artifacts (specs, plans, ADRs, tickets, commits, diffs). Reference them by page path (`projects/<slug>/plans/<plan>/spec/SPEC-001-…`) or repo path instead.

Redact any sensitive information, such as API keys, passwords, or personally identifiable information.

If the user passed arguments, treat them as a description of what the next session will focus on and tailor the doc accordingly.

## Notebook additions

- `status: awaiting-you` makes the handoff a card in slate's Board, titled
  by its first heading: make that `# Continue: <one-line focus>`.
  `/sw:pickup` sets it `done` when the next session takes it over.
- Snapshot the open state by reference, not by copy: which tickets are
  `doing`/`blocked`, which grill rounds are `awaiting-you`, which specs
  are `stage: draft` — one line each pointing at the page.
