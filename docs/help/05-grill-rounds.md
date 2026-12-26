# Grill rounds

`/sw:grill` interviews you before anything is built. Each round is a Page,
`grill/round-01.md`, of questions, each with Claude's suggestion and an
empty answer. The round is a card in Awaiting you until every question is
answered.

## Answering

A round opens full screen: the questions down the left, one at a time on
the right, with **Claude suggests** and its reason. When Claude offers
options they are numbered rows: click one to take it.

- **Accept suggestion** (`<c-y>`) takes Claude's suggestion.
- Type your own answer, then **Save and next** (`<c-s>`).
- **Ask Claude to rephrase** (`<c-c>`) when a question makes no sense; it
  stays open until Claude rewrites it.
- **Skip** leaves it open, to come back to.
- `<esc>` goes back to where you came from.

## What an answer means

| You do | It means |
|---|---|
| accept the suggestion | Claude's suggestion is the answer |
| type an answer and save | your own answer |
| leave it open | still open: it is asked again |

## The loop

There is one loop. While you answer, Claude waits on slate (its
`wait_for_answers` tool). When the last question is answered it carries on
by itself: it reads the file again and writes the next round, or, with
nothing left to ask, writes the plan's `## Decisions` and sets
`stage: grilled`. Nobody types `next`.

Two fallbacks, for when nothing is waiting:

- The run ended, or was stopped: **Send answers** (`<c-cr>`) in the
  round's header starts the agent again on your answers, in the session
  that asked.
- Claude has no slate MCP server (Connect in
  [Reference: settings and files](13-reference-settings-and-files.md)):
  say `next` in Claude Code.

## Questions from other skills

When a skill runs in the Agent panel (triage, spec, tickets), it can't ask
you in chat, so it asks with a round too, and waits the same way. Triage on
an Inbox item puts its round next to the item, such as
`inbox/grill/2026-12-25-idea/round-01.md`. Answer it like any round; the
skill carries on.

## Other ways to answer

- **Lite**: a small plan may get a `## Decisions needed` table in
  `plan.md` instead. Leave an answer blank to accept the recommendation.
- **Chat**: add `chat` to `/sw:grill` and answer in the terminal; each
  round is still written to its file, as the record.
- Tell Claude: "accept Q1 and Q3, answer Q2 with server-side".
