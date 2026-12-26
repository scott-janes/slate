---
name: jira
description: "Jira adapter for the sw skills: pull a ticket into a plan (and refresh it when the ticket changes), and create stories, bugs or subtasks only after the user confirms each one. Use when the user says 'pull ENG-123', 'refresh the ticket', or 'create subtasks/a bug/a story in Jira'."
argument-hint: "pull <KEY> | refresh | create subtasks|bug|story"
disable-model-invocation: true
---

# jira — ticket adapter

The only sw skill that names Atlassian tools. Other skills say "jira pull",
"jira refresh", "jira create" and load this file by path. Load
`../notebook/SKILL.md` first: the snapshot lives on the plan page.

## Connection

Use the connected Atlassian MCP server's Jira tools (`getJiraIssue`,
`createJiraIssue`, `getJiraProjectIssueTypesMetadata`,
`getAccessibleAtlassianResources`, `searchJiraIssuesUsingJql`). If two
Atlassian servers are connected, use the one that is **not** on the deprecated
`/v1/mcp` endpoint. Get the `cloudId` once per session with
`getAccessibleAtlassianResources` and reuse it.

No Atlassian tools → say so, and carry on without Jira: the plan keeps its
`ticket:` field and the user can paste the ticket text instead.

## pull — first fetch into a plan

Input: a key (`ENG-142`) from the skill argument, the plan's `ticket:`
frontmatter, or a `Ticket:` line in an Inbox page.

1. `getJiraIssue` with the key. Keep: summary, issue type, status, priority,
   parent key, description, acceptance criteria (a custom field or an
   "Acceptance criteria" heading in the description), labels, `updated`.
2. Write the `## Ticket` section on the plan page:

   ```markdown
   ## Ticket

   [ENG-142](https://<site>/browse/ENG-142) · Story · In Progress · parent ENG-100
   **<summary>**

   <description, converted to markdown, trimmed of boilerplate>

   **Acceptance criteria**
   - …
   ```

3. Set frontmatter `ticket`, `ticket_type`, `ticket_updated` (the `updated`
   value as returned).
4. The plan's `## Problem` starts as your one-paragraph restatement of the
   ticket from the user's perspective. The user confirms it; grilling
   sharpens it.

The ticket is input, not a decision. Nothing in `## Ticket` counts as decided
until the grill puts it in `## Decisions`.

## refresh — the ticket may have moved

Run at the start of `grill`, `build` and `pickup` for any plan with a
`ticket:`. Cheap: one `getJiraIssue` call.

1. Fetch the ticket. `updated` equal to `ticket_updated` → nothing to do,
   say nothing.
2. Changed → diff the old `## Ticket` against the new values (summary,
   type, status, description, acceptance criteria, parent). Show the user
   only what changed, in a few lines.
3. Replace `## Ticket` with the new snapshot; set `ticket_updated`.
4. Append to `## Ticket changes` (create it if missing):

   ```markdown
   - 2026-01-15 — AC added: "export must include archived items"; status To Do → In Progress
   ```

5. Check each change against `## Decisions` and the spec/tickets. A change
   that contradicts or extends a decision → say which one and ask: re-grill
   that branch, or note and continue. Never edit `## Decisions`, the spec or
   the tickets yourself on a refresh.

Status-only changes get a log line but no question.

## create — stories, bugs, subtasks (always confirmed)

Never create anything in Jira unless the user asked for it or said yes to an
offer in this session. Offer, don't act:

- `tickets` ends with a published breakdown on a plan whose `ticket_type` is
  `Story` → offer "create N subtasks under ENG-142?"
- `triage` marks an Inbox item `bug` and it has no ticket → offer a Bug.
- the user asks for a story/bug/subtask directly.

Procedure:

1. Get the project's issue types with `getJiraProjectIssueTypesMetadata`
   (project key = the prefix of the parent/plan ticket; otherwise ask).
   Subtasks use the type the project marks as subtask (often "Subtask" or
   "Sub-task"). Never guess a type name.
2. Draft every issue and show them all in one list before creating any:

   ```
   1. Subtask under ENG-142 — "Schema for archived items"
      Description: <What to build, from the ticket page>
      AC: <the ticket page's checklist>
   2. …
   ```

   Description = the sw ticket's "What to build" + acceptance criteria, in
   the user's words, plus no internal paths. Labels/assignee/sprint only if
   the user gives them.
3. Wait for an explicit yes (all, some numbers, or edits). Silence or
   "looks good?" from you is not a yes.
4. Create the confirmed ones, in order. After each: record the key on its sw
   page (`jira: ENG-150` frontmatter on a sw ticket; `ticket:` on an Inbox
   bug) and add a `## Ticket` link line.
5. Report the created keys with links. On a failure, stop, report what was
   created and what wasn't, and don't retry by yourself.

Never edit or transition existing Jira issues, add comments, or delete
anything. If the user asks for that, do it as a one-off with the same
draft → confirm → act steps.
