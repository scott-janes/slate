# Pages, frontmatter and UIDs

Part of [the Space format](index.md).

## Pages and paths

- A Page is a UTF-8 markdown file ending in `.md` anywhere inside the Space
  folder. Its name is its path relative to the Space root, with `/`
  separators and without `.md`: `projects/aeris/plans/2026-01-14-auth/plan`.
- Paths never contain `..` and never leave the Space, not even through a
  symlink: slate neither reads nor writes a Page whose file (or, for a new
  Page, the folder it goes in) resolves outside the Space folder, and
  doesn't list such Pages. Symlinked folders aren't walked into.
- Hidden files and folders (names starting with `.`, such as `.git/`) are not
  Pages. One of them is slate's own: `.slate/`, the lists of
  [reviewed Pages](reviewed.md).
- slate keeps a file's line endings (`\n` or `\r\n`) and its trailing newline
  as it found them when it edits a line.

#### Example: page-name

Page: `projects/aeris/plans/2026-01-14-auth/spec/SPEC-001-auth.md`

Reads as:

```yaml
name: projects/aeris/plans/2026-01-14-auth/spec/SPEC-001-auth
```

## Frontmatter

A Page may start with YAML frontmatter: a first line of exactly `---`, YAML
lines, and a closing line of exactly `---`. Anything else at the top of the
file means the Page has no frontmatter.

slate reads every key and keeps every key. When slate changes a key it
rewrites only that key's line, keeps the other keys in their order, and adds
a new key as the last line of the frontmatter. It never reformats the
frontmatter as a whole.

#### Example: frontmatter-basic

Input:

```markdown
---
type: spec
project: aeris
plan: 2026-01-14-auth
id: SPEC-001
stage: draft
created: 2026-01-14
---
# SPEC-001 — Auth flow
```

Reads as:

```yaml
frontmatter:
  type: spec
  project: aeris
  plan: 2026-01-14-auth
  id: SPEC-001
  stage: draft
  created: 2026-01-14
```

#### Example: frontmatter-none

Input:

```markdown
# Scratch

No frontmatter here.
```

Reads as:

```yaml
frontmatter: {}
```

#### Example: frontmatter-not-at-top

The `---` block is not on the first line, so it is a thematic break and a
paragraph, not frontmatter.

Input:

```markdown

---
type: note
---
```

Reads as:

```yaml
frontmatter: {}
```

### Keys

| Key | On | Meaning |
|---|---|---|
| `type` | every artifact | what the Page is: `plan`, `grill-round`, `spec`, `ticket`, `review`, `code-review`, `retro`, `handoff`, `adr`, `note`, `testing`, `template`. Drives a task's inferred `kind`. |
| `project` | most | the project slug. Used for a task's project when the path doesn't give one. |
| `uid` | any Page | the **Page UID** (see [Page UIDs](#page-uids)). Added by slate. |
| `id` | spec, ticket | the artifact ID, e.g. `SPEC-001`, `TICK-003`. **Not** a Page UID. |
| `status` | grill-round, any card | its Board column, the same words on every Page type: `awaiting-you\|todo\|doing\|blocked\|done` (a grill round's `answered` reads as `done`). See [Status and stage](cards.md#status-and-stage). |
| `stage` | plan, spec, adr, inbox page | where it is in its lifecycle, shown as a pill and never its column: plan `draft\|grilling\|grilled\|specced\|moved`; spec `draft\|ready`; adr `proposed\|accepted\|superseded`; inbox `inbox\|needs-triage\|needs-info\|ready-for-plan\|ready-for-spec\|wontfix\|moved`. |
| `state` | older Pages | read for one release through [the old `state:` table](cards.md#old-state) and rewritten by `slate migrate-status`; slate never writes it. |
| `done` | grill-round, any card | the Done date, `YYYY-MM-DD`: set by slate with a round's `status: answered`, or when a card moves to Done. |
| `priority` | any card | `1`, `2` or `3`: the card's priority. |
| `round` | grill-round | the round number. |
| `plan` | grill-round, spec, ticket | the plan folder's slug. |
| `spec` | ticket | the parent spec's `id`. |
| `blocked_by` | ticket | list of ticket `id`s in the same plan, `[]` if none. |
| `branch` | ticket | the ticket's branch, on every flow (on trunk, the short-lived branch a worktree build uses; a build in the main checkout commits onto the base). |
| `review_base`, `review_head` | ticket, plan | the commit before the build's first, and its last: what its [code review](code-reviews.md#code-reviews) shows. Written by build when the project has Code review on. |
| `page`, `base`, `head`, `viewed` | code-review | the Page it is the review of, and how far that has come: see [The code review Page](code-reviews.md#the-code-review-page). |
| `jira` | ticket | a Jira subtask key. |
| `ticket`, `ticket_type`, `ticket_updated` | plan | Jira key, issue type and last pull time. |
| `source` | plan | absolute path of an external plan file. |
| `size` | plan | `small\|large`, set by the grill: a grilled `small` plan (one PR) goes straight to Build from its `## Decisions`, a `large` one to Write spec. Without it, a grilled plan is specced unless it has a `## Ticket` section. Either way the plan folder comes first: with tickets a grilled plan's next step is Build, with a spec and no tickets Make tickets; a spec whose plan has tickets has none. |
| `category` | inbox page | `bug\|enhancement\|note\|plan`. |
| `created`, `updated` | any | dates, `YYYY-MM-DD`. |
| `page_type` | template | the `type` of Pages made from this template. |

Any other key is allowed and kept.

#### Example: frontmatter-ticket

Input:

```markdown
---
type: ticket
project: slate
plan: 2026-12-24-v1
id: TICK-002
spec: SPEC-001
blocked_by: [TICK-001]
branch: main
status: todo
created: 2026-12-24
---
# TICK-002: Pages
```

Reads as:

```yaml
frontmatter:
  type: ticket
  project: slate
  plan: 2026-12-24-v1
  id: TICK-002
  spec: SPEC-001
  blocked_by: [TICK-001]
  branch: main
  status: todo
  created: 2026-12-24
```

#### Example: frontmatter-set-key

Changing one key rewrites that line only; a new key goes last.

Before:

```markdown
---
type: grill-round
project: aeris
round: 1
status: awaiting-you
---
# Grill — round 1
```

After (set `status: answered`, add `done: 2026-01-15`):

```markdown
---
type: grill-round
project: aeris
round: 1
status: answered
done: 2026-01-15
---
# Grill — round 1
```

## Writing a Page

slate writes a Page whole (a hidden `.<name>.<random>.partial` beside it,
synced to the disk, then a rename), and a change made from an older text of it is refused, not written
over the newer one: the app shows a conflict, and MCP `write` refuses a Page
that its session never read, or that changed (more than its line endings),
moved or was deleted since it read or wrote it. MCP `edit` applies to the Page
as it is now.

## Page UIDs

A Page UID is a short random ID in frontmatter `uid:` that `slate://` links
resolve to, so a link keeps working when the Page is renamed or moved.

- It is 8 characters from `0-9a-z`, unique within the Space.
- slate adds it the **first time a link to the Page is copied** (in the app or
  through MCP), never before, so Pages nobody links stay untouched. If the
  Page has no frontmatter, slate adds a frontmatter block holding only `uid:`.
- Once set it never changes. Moving or renaming the Page keeps it.
  Rewriting a whole Page (MCP `write`) keeps it too: if the new text has no
  `uid:`, slate adds the Page's uid back (as the last frontmatter key, or in
  a new frontmatter block); new text with a different `uid:` is refused. An
  exact-replace edit (MCP `edit`) that changes or removes the `uid:` line is
  refused.
- `uid:` and `id:` are different things: `id: SPEC-001` names the artifact
  and is only unique inside a plan; `uid:` names the file across the Space.
  Never use one for the other.
- If two Pages share a `uid` (a copied file), links to it are ambiguous and
  resolving one is an error that names both Pages. slate does not fix it by
  itself.

#### Example: uid-added-to-frontmatter

Before:

```markdown
---
type: spec
project: aeris
id: SPEC-001
---
# SPEC-001 — Auth flow
```

After (first "Copy link"; the uid is random):

```markdown
---
type: spec
project: aeris
id: SPEC-001
uid: k3f9x2qa
---
# SPEC-001 — Auth flow
```

#### Example: uid-added-without-frontmatter

Before:

```markdown
# Scratch
```

After:

```markdown
---
uid: 7m2p0zcd
---
# Scratch
```
