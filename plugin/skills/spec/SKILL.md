---
name: spec
description: "Turn the current conversation (or a grilled plan) into a spec in the plan folder: no interview, just synthesis of what's already been decided. For work bigger than one PR (the grill wrote `size: large`); `size: small` work skips this and goes grill → build."
argument-hint: "[plan slug | ENG-123 | slate:// link]"
disable-model-invocation: true
---

<!-- Forked from mattpocock/skills @ 49dd158 (plugin 1.3.1): engineering/to-spec. -->

This skill takes the current conversation context and codebase understanding and produces a spec. Do NOT interview the user; just synthesize what you already know.

Load `../notebook/SKILL.md` (and its references) first — the spec is published to the notebook, not an issue tracker. Spec path, frontmatter and ID allocation: `../notebook/references/layout.md`.

## Process

1. Find the plan: argument (`slate://` link → `nb.resolve` first), else the plan this conversation grilled, else ask. `nb.read` its `plan.md` — `## Decisions` and `## Ticket` are your main inputs (run **jira refresh** from `../jira/SKILL.md` first if it has a `ticket:`). Explore the repo to understand the current state of the codebase, if you haven't already. Read `projects/<slug>/GLOSSARY.md` and the ADRs in the area you're touching (both live in the notebook), and use that glossary vocabulary throughout the spec.

2. Read the repo's test profile, `projects/<slug>/TESTING.md` (missing → build it first, per `../tdd/SKILL.md`); its Default seams are already agreed. Sketch out only where this feature needs seams beyond or instead of those. Existing seams should be preferred to new ones. Use the highest seam possible. If new seams are needed, propose them at the highest point you can. The fewer seams across the codebase, the better - the ideal number is one.

Check with the user that these seams match their expectations (in a slate panel run, as a question round: notebook → “slate panel runs”).

3. Write the spec using the template below, then publish it to the notebook with `nb.write`. Specs live in the plan folder: `projects/<slug>/plans/<plan-slug>/spec/SPEC-NNN-<topic>.md` (allocate NNNN per plan per the layout reference). No plan yet for this work → derive/confirm a plan slug and create the folder with a stub `plan.md` first. Frontmatter `status: awaiting-you` + `stage: draft` puts it in the Board's "Awaiting you" column: that is the approval request, no card line needed.

4. Tell the user it is waiting in slate's Board under "Awaiting you". When they approve in chat, `nb.status(spec, todo)` and `nb.stage(spec, ready)`, then `nb.stage(plan, specced)`. Approve on the Board sets only the spec; the tickets skill moves the plan to `specced`.

<spec-template>

## Problem Statement

The problem that the user is facing, from the user's perspective.

## Solution

The solution to the problem, from the user's perspective.

## User Stories

A numbered list of user stories, one per distinct behaviour (usually 5–15; no near-duplicates). Each user story should be in the format of:

1. As an <actor>, I want a <feature>, so that <benefit>

<user-story-example>
1. As a mobile bank customer, I want to see balance on my accounts, so that I can make better informed decisions about my spending
</user-story-example>

Cover every behaviour the tickets will build, and nothing more. Keep the whole spec readable in one sitting: aim for under ~150 lines.

## Differs from Decisions

Everything in this spec that adds to, changes or contradicts the plan's `## Decisions`, one bullet each, with why. "None" is a valid answer. This is what the user reads to approve the spec.

## Implementation Decisions

A list of implementation decisions that were made. This can include:

- The modules that will be built/modified
- The interfaces of those modules that will be modified
- Technical clarifications from the developer
- Architectural decisions
- Schema changes
- API contracts
- Specific interactions

Do NOT include specific file paths or code snippets. They may end up being outdated very quickly.

Exception: if a prototype produced a snippet that encodes a decision more precisely than prose can (state machine, reducer, schema, type shape), inline it within the relevant decision and note briefly that it came from a prototype. Trim to the decision-rich parts, not a working demo, just the important bits.

## Testing Decisions

A list of testing decisions that were made. Include:

- A description of what makes a good test (only test external behavior, not implementation details)
- Which modules will be tested
- Prior art for the tests (i.e. similar types of tests in the codebase)
- Seams: "profile defaults" plus any additions/overrides agreed in step 2, each with what it catches and misses (`build` and `check` read this section; don't restate the profile)

## Out of Scope

A description of the things that are out of scope for this spec.

## Further Notes

Any further notes about the feature.

</spec-template>

Link the new spec from the plan's `## Decisions` section (`nb.edit`), and suggest `/sw:tickets` as the next step.
