---
name: retro
description: "Retrospective on a coding session: find improvements to the agent's environment (navigation, checks, standards, steering files), record them in the project's notebook folder and turn accepted lessons into LESSONS.md entries."
argument-hint: "[session id or description; default: this session]"
disable-model-invocation: true
---

<!-- Forked from mattpocock/skills @ 49dd158 (plugin 1.3.1): engineering/retro. -->

The user has asked for a **retrospective**. You are suggesting improvements to the coding agent's **environment** to improve future runs.

Load `../notebook/SKILL.md` first — the retro is written to
`projects/<slug>/retros/YYYY-MM-DD.md` (same day, second session → append
`-2`, never overwrite).

## Steps

1. Load the `writing-for-agents` skill (if available) for the style guide to steering files.

2. Read the primary sources for the session the user specifies. Past sessions are Claude Code transcripts in `~/.claude/projects/<cwd with every / replaced by ->/*.jsonl`, newest by mtime; grep them for the session the user describes rather than reading them whole. If the user doesn't specify a session, default to the current one. Also read `projects/<slug>/notes/activity.md` and the specs/tickets/reviews/grill rounds touched this session — facts on disk, not the user's memory.

3. Look for candidates for improvement in these categories.

- **Navigation**: how easy was it for the agent to find the right files? Are there hidden dependencies between files? Would a **navigation pointer** make it easier? _Use when_ the session took a long time to find a piece of information.
- **Automated checks**: are there automated checks that could catch errors the agent made? Linting, typing, tests, filesystem linters? Read the repo's own check command first (its `package.json`/build-tool `lint`/`check` scripts, its CI workflow), so a check that already exists but sits unwired or silently broken is the finding, not a reinvention. A repo with no **guardrail** (no pre-commit hook and no CI job running its lint/typecheck/test command) is itself a finding: an un-linted repo is a standing missed opportunity, not a neutral default. _Use when_ the agent made a mistake an automated check could have caught, or the repo has no guardrail at all.
- **Coding standards**: should the **reviewer agent** be given a new rule to enforce? Should an existing rule be removed or clarified? Classify the violation first: a **mechanical** one (a fixed syntactic pattern, a banned API, an import shape, a file-location rule) gets a deterministic check, full stop: a custom rule in the repo's own linter, a new pre-commit hook, or a new CI job, whichever the repo's language and existing guardrail make cheapest. Default to building the check over writing the rule. Reserve `CODING_STANDARDS.md` for genuine **judgement calls** (cross-file consistency, "matches the surrounding style," anything no guardrail could ever substitute for). _Use when_ the reviewer agent failed to catch a mistake.
- **Global AGENTS.md**: are there any steering instructions that should be moved to coding standards (or automated checks) instead? _Use when_ the AGENTS.md file is particularly large - in the repo OR the user's global scope.
- **Tool economy**: did the agent make expensive tool calls that could be streamlined? Is there any custom tooling (CLI's, MCP's) that is particularly token-inefficient? _Use when_ the agent made an expensive tool call.
- **No-ops**: look for instructions in steering files that don't modify the agent's behavior. _Use when_ the steering files are large and unwieldy.
- **Information access**: look for opportunities to increase the agent's access to information. Teeing dev server logs, readonly access to third-party services. _Use when_ a crucial piece of information was not available to the agent.

4. Present these candidates to the user, in order of severity.

5. Write the retro to the notebook: `nb.write`
   `projects/<slug>/retros/YYYY-MM-DD.md` with frontmatter `type: retro`,
   `project`, `created`, structured as **Shipped / Attempted, not shipped /
   Findings / Lessons / Do differently next time** (one line per lesson,
   imperative, applicable by a future agent without this conversation).

6. **Board**: candidates the user accepts become a plain checklist on the
   retro page (`- [ ] <candidate>`) and the page gets `status: awaiting-you`
   (one card; `done` when they're all ticked). Candidates they reject get
   no line. None accepted → no `status:`. Accepted **lessons** also go one line each to
   `projects/<slug>/LESSONS.md` (`nb.append`) — that file is read by
   `build` and `check`, so a lesson that isn't written there is
   never applied. A lesson that changes how a glossary term is
   understood goes to `projects/<slug>/GLOSSARY.md` instead; one about how
   the repo tests (a command, a rule, a default seam) is offered as an edit to
   `projects/<slug>/TESTING.md` instead; a lesson that
   reverses an accepted ADR gets an offer to write a superseding ADR — never
   do either unasked.

## Reference

### Implementation vs Review

Remember that all work goes through two stages: implementation and review. The implementation agent has the most **context pressure**. They are responsible for exploration, writing code, and debugging failures.

The review agent has the least context pressure - it receives a diff, so no exploration needed. It often does not need to write code or debug.

This means that the review agent should be responsible for imposing coding standards, not the implementation agent.

### Files

You have access to several files in the repo:

- `CLAUDE.md`/`AGENTS.md`: these files are pushed to the context window of any agent working in this repo. They should be used incredibly sparingly, usually only for **navigation pointers** to other files.
- `CODING_STANDARDS.md`: this file is read during review, not implementation. Add **navigation pointers** to docs folders if the standards file gets more than 1,000 lines long.
- Docs: use docs as references files, pointed to by other files. Look for existing docs before writing new ones.
- Skills: use skills for docs (since their description goes into the agent's context window), or for user-invoked commands. Follow the advice in the `writing-for-agents` skill.

Note: the project's glossary and ADRs are not repo docs anymore — they live
in the notebook (`projects/<slug>/GLOSSARY.md`, `projects/<slug>/adrs/`).
