# Grill rounds

`/sw:grill` interviews you before anything is built. Each round is a Page
(`grill/round-01.md`) of questions, each with a `suggestion:` and an empty
`answer:`. The round is one card on the Board, in Awaiting you until every
question is answered.

## Answering in slate

`<cr>` on the round's card opens it full screen: the questions down the
left (a tick when answered, a dot while open; click one to go to it), and
one question at a time on the right, with its suggestion, its options as
numbered rows when Claude wrote an `options:` line (click one to take it as
your answer), and the answer box. **Save and next** saves and moves to the
next open question; **Skip** moves on without answering. A round opened in
WRITE shows the same questions one under another (the **Raw markdown**
toggle shows the file).

| Key | Does |
|---|---|
| `]q` `[q` | next and previous question |
| `i` | write your answer |
| `<C-s>` | save the answer, tick the question, go to the next open one |
| `<C-y>` | accept the suggestion |
| `o` | reopen an answered question |
| `<C-c>` | ask Claude to rephrase the question |
| `gn` | copy the next command for Claude |
| `<esc>` | back to the Board |

## What an answer means

| You do | It means |
|---|---|
| tick it, `answer:` empty | you accept the suggestion |
| type an answer, then tick | your own answer |
| leave it unticked | still open: it is asked again |

When the last question is answered, say `next` in Claude (or press `gn` and
paste). Claude reads the file again and writes the next round, or, when
nothing is left to ask, writes the plan's `## Decisions` and sets
`state: grilled`.

Next: [Todos and TODAY](06-todos-and-today.md).
