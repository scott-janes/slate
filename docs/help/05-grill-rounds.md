# Grill rounds

`/sw:grill` interviews you before anything is built. Each round is a Page
(`grill/round-01.md`) of questions, each with a `suggestion:` and an empty
`answer:`. The round is one card on the Board, in Awaiting you until every
question is answered.

## Answering in slate

`<cr>` on the round's card ("Grill: CSV import #2 · Answer 3 questions")
opens it full screen: the questions down the left (a tick when answered, a
dot while open; click one to go to it), and one question at a time on the
right. Claude's suggestion sits under **Claude suggests**, with its reason
beneath it. When Claude wrote an `options:` line the options are numbered
rows: `1`–`3` (or a click) takes one as your answer, on an empty answer box
or off it. Under the answer box, on one line: **Save and next** (`ctrl-s`),
**Accept suggestion** (`ctrl-y`), **Skip** (`]q`) and **Ask Claude to
rephrase** (`ctrl-c`). A round opened in WRITE shows the same questions one
under another (the **Raw markdown** toggle shows the file). There an
answered question folds to one line, the question and its answer, so a
whole round fits on screen: click the line to open it up, and `<cr>` on an
answered question reopens it.

| Key | Does |
|---|---|
| `]q` `[q` | next and previous question |
| `1` `2` `3` | take that option as your answer |
| `i` | write your answer |
| `<C-s>` | save the answer, tick the question, go to the next open one |
| `<C-y>` | accept the suggestion |
| `o` | reopen an answered question (in WRITE, `<cr>` on it too) |
| `<C-c>` | ask Claude to rephrase the question |
| `gn` | copy the next command for Claude |
| `<C-enter>` | Send answers: when every question is answered, the plan's agent carries on (see [Agents](13-agents.md)) |
| `<esc>` | back to the Board |

## What an answer means

| You do | It means |
|---|---|
| tick it, `answer:` empty | you accept the suggestion |
| type an answer, then tick | your own answer |
| leave it unticked | still open: it is asked again |

When the last question is answered, say `next` in Claude (or press `gn` and
paste). If the grill runs through slate's `wait_for_answers`, Claude
notices on its own; if slate ran it (`SPC a a`), press Send answers. Claude reads the file again and writes the next round, or, when
nothing is left to ask, writes the plan's `## Decisions` and sets
`stage: grilled` (and `status: todo`).

A small plan may skip round files (lite mode: a table in `plan.md`), and
`chat` answers in the terminal; see [The sw skills](11-the-sw-skills.md).

Next: [Todos and TODAY](06-todos-and-today.md).
