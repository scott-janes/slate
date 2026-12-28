---
name: triage
description: Move dictated Inbox items through a state machine (needs-triage → needs-info / ready-for-plan / ready-for-spec / wontfix), categorise, verify, grill if needed, and promote what matters into plan folders. Use when the user says 'triage', 'show me what needs attention', or the Inbox has piled up.
disable-model-invocation: true
---

<!-- Forked from mattpocock/skills @ 49dd158 (plugin 1.3.1): engineering/triage. -->

# Triage

Move pages in `inbox/` through a small state machine of triage stages.
Adapted from Matt Pocock's `triage`: the issue tracker is replaced by the
notebook's Inbox, labels are replaced by frontmatter fields, and nothing is
ever posted outside the space.

Load `../notebook/SKILL.md` (and its references) first. In a slate panel run
(notebook → “slate panel runs”) every question and “wait for direction”
below is a question round, never chat.

## States

Two **category** values (frontmatter `category:`):

- `bug`: something is broken
- `enhancement`: new feature or improvement
- plus `note` (informational) and `plan` (already a plan draft)

Five **stage** values (frontmatter `stage:`; an older page's `state:` line
is replaced by `stage:` when you touch it, never written):

- `needs-triage`: never evaluated
- `needs-info`: waiting on the user for more information
- `ready-for-plan`: promote to a plan folder and grill it
- `ready-for-spec`: fleshed out enough — go straight to `/sw:spec` (or `/sw:build` if it's one PR)
- `wontfix`: will not be actioned

Every Inbox item carries exactly one category and one stage. Conflicting or
missing values → flag and ask before doing anything else. Transitions:
untouched items start `needs-triage`; from there → `needs-info`,
`ready-for-plan`, `ready-for-spec`, or `wontfix`; `needs-info` returns to
`needs-triage` once the user answers. The user can override any transition at
any time.

## Invocation

The user invokes `/sw:triage` and describes what they want in natural
language. Interpret and act. Examples:

- "Show me anything that needs my attention"
- "Triage the Inbox"
- "Move the auth plan to ready-for-plan"
- "What's waiting on me?"

## Show what needs attention

`nb.list("inbox/")` + read frontmatter (skip `cards.md`: Board-added cards, and grill rounds under `inbox/grill/`: not triage items), present three buckets, oldest first:

1. **`needs-triage`**: never evaluated.
2. **`needs-info`**: questions outstanding — did the user answer anywhere
   since (check recent grill rounds / chat)?
3. **stale `inbox`**: template output never triaged.

This is the Inbox view. For everything waiting on the user across plans
(grill rounds, specs, reviews, handoffs) point them at `/sw:pickup`. Show counts and a one-line summary per
item. Let the user pick.

## Triage a specific item

1. **Gather context.** `nb.read` the full item (body, frontmatter, prior
   triage notes — don't re-ask resolved questions). Explore the codebase
   using the project's glossary (`projects/<slug>/GLOSSARY.md`), respecting
   ADRs. Run two checks: (a) **redundancy** — search for an existing
   implementation of the requested behaviour by domain concept, not just the
   request's wording; report where you looked. If found, it's an
   already-implemented `wontfix`. (b) **prior rejection** — read
   `projects/<slug>/out-of-scope.md` (lazily created) and surface any entry
   that resembles this request.

2. **Recommend.** State your category + stage recommendation with reasoning,
   plus a brief codebase summary (including whether it's already
   implemented). Wait for direction.

3. **Verify the claim.** Before grilling, check the claim holds up. Bug →
   reproduce it from the steps given. Enhancement → confirm the codebase
   state it assumes. Report: confirmed (with code path), failed, or
   insufficient detail (a strong `needs-info` signal).

4. **Grill (if needed).** If the request needs fleshing out, run
   `../grill/SKILL.md`: promote the Inbox item to its plan folder first (slug rules
   in layout.md; **Promoting** below), then grill it round by round, sharpening domain terms and
   updating the glossary/ADRs inline as decisions land.

5. **Apply the outcome** (frontmatter changes via `nb.edit`):
   - `ready-for-plan` → promoted to `projects/<slug>/plans/<plan-slug>/plan.md`
     (**Promoting** below; ask which project if the repo doesn't say) with `stage: draft` and
     `status: awaiting-you` (its Board card shows in Awaiting you until
     grilled).
   - `ready-for-spec` → hand to `../spec/SKILL.md`.
   - `needs-info` → write triage notes into the item (template below) +
     frontmatter `status: awaiting-you`; back to `needs-triage` → drop
     `status:`.
   - `wontfix` → set the stage (drop any `status:`), and depending on why:
     - **already implemented**: point at where it lives; do NOT write to
       `out-of-scope.md` (that's for rejected requests, not built ones).
     - **rejected**: one-line rationale, then `out-of-scope.md` entry linking
       back to the item.
   - `needs-triage`: just apply the stage, note partial progress.
   - a confirmed `bug` with no `ticket:` → offer to raise it in Jira
     (**create** in `../jira/SKILL.md`: draft, confirm, then create). With a
     `ticket:` → **jira pull** it into the plan when promoting.

## Promoting

An Inbox item becomes `projects/<slug>/plans/<plan-slug>/plan.md`, and its
question rounds go with it. For each round under `inbox/grill/<page-name>/`
(`<page-name>` is the item's file name without `.md`):

1. `nb.read` it, then `nb.write` it to the plan's `grill/` under the same
   name (`inbox/grill/<page-name>/round-01.md` →
   `projects/<slug>/plans/<plan-slug>/grill/round-01.md`). It is the plan's
   round now: drop its `page:` and `skill:` and set `plan: <plan-slug>` and
   `project: <slug>` (so Send answers grills the plan); everything else,
   answers included, as it was.
2. `nb.delete` the old round once the new one is written.

No rounds → nothing to move. A name already taken in the plan's `grill/` →
stop and ask; never overwrite a round.

## Quick stage override

If the user says "move the auth plan to ready-for-spec", trust them and apply
the stage directly. Confirm what you're about to do, then act. Skip grilling.

## Needs-info template

```markdown
## Triage Notes

**Established so far:**

- point 1

**Still needed from you:**

- question 1   ← specific and actionable, never "please provide more info"
```

Capture everything resolved during grilling under "established so far" so
the work isn't lost.

## Resuming

If triage notes exist on an item, read them, check whether the user has
answered the outstanding questions (round files, chat), present an updated
picture, continue. Never re-ask resolved questions.
