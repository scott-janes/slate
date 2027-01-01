# The Space format

This document (this index and the files it lists) is the contract for the
files in a slate **Space**. slate's
parser and writer (`slate-core`), the `slate mcp` tools and the sw skills'
file fallback all follow it. When they disagree, this document wins and the
code is fixed.

Vocabulary: **Space** (a folder of markdown files), **Page** (one `.md` file,
named by its Space-relative path without `.md`), **Page UID** (frontmatter
`uid:`), **task** (a task line with `[status: …]`, or any task line in a
Space's `todo.md`: see [Tasks](tasks.md#tasks)), **card** (a whole Page on
the agent Board, its column from its frontmatter: see
[Cards](cards.md#cards)), **No project** (an Inbox Page no project holds yet), **todo** (a personal task: see [Todos](tasks.md#todos-todomd)),
**Done date** (`[done: YYYY-MM-DD]`), **due date** (`[due: YYYY-MM-DD]`).

The format is a superset of the sw format the skills write today (full
explicit attributes on every task, attributes on every grill question).
Pages in that format parse and edit without being rewritten; see
[Compatibility](compatibility.md#compatibility).

## How examples are written

Every rule has at least one example under a heading of the form
`#### Example: <id>`. The id is stable: tests refer to it, so never rename one
(add a new example instead). Inside an example, each fenced block is labelled
by the line just before it:

- `Page:` (inline, not a block): the Page's Space-relative path, when the
  rule depends on it.
- `Today:` (inline): the date slate uses for the example, when it matters.
- `Input:` a whole Page, or the lines of one.
- `Reads as:` what slate reads from the input, as YAML. Only the fields the
  rule is about are listed.
- `Before:` / `After:` a Page before and after an edit. Lines not shown in
  `After:` as changed are byte-identical.

Tests use these blocks verbatim as fixtures and expected values.

## The files

- [Pages, frontmatter and UIDs](pages.md): paths and names, the frontmatter keys, Page UIDs.
- [Tasks and todos](tasks.md): task lines and their attributes, `todo.md`, done and due dates, capture.
- [Grill rounds](grill-rounds.md): a round of questions, the answer protocol, reopening and rephrasing.
- [Plans](plans.md): plans, tickets, acceptance criteria, a plan's agent session, where a run starts.
- [Code reviews](code-reviews.md): which Pages wait for one, and the Page its comments are on.
- [Cards and the Board](cards.md): status and stage, old `state:`, what a card shows, the Board rule, moving cards.
- [Pipeline, stack, repo status and Insights](pipeline.md): a plan's pipeline and stack, a ticket's repo status, Insights and the weekly review.
- [Reviewed Pages](reviewed.md): the hidden lists of what each computer has reviewed.
- [Links](links.md): wiki links, backlinks, unlinked mentions and `slate://` links.
- [Templates and images](templates.md): templates and their placeholders, images beside a Page.
- [Compatibility and config](compatibility.md): the older sw format, the Spaces config, what slate keeps outside a Space.
