# Links

Part of [the Space format](index.md).

## Wiki links

`[[<page name>]]` links to a Page by its Space-relative name without `.md`.
`[[<page name>|<text>]]` shows `<text>`. A link to a Page that doesn't exist
is allowed (it is shown as missing). Wiki links are never rewritten when a
Page moves; `slate://` page links are the stable kind.

#### Example: wiki-links

Input:

```markdown
See [[Projects/slate/GLOSSARY]] and [[projects/aeris/plans/2026-01-14-auth/plan|the auth plan]].
```

Reads as:

```yaml
links:
  - { target: Projects/slate/GLOSSARY, text: null }
  - { target: projects/aeris/plans/2026-01-14-auth/plan, text: the auth plan }
```

A wiki link's target may end in `#<heading>`, which is ignored when
finding the Page (`[[plans/v1/plan#Goals]]` links to `plans/v1/plan`). A
trailing `.md` is accepted. Wiki links inside fenced code blocks or inline
code aren't links.

#### Example: wiki-links-in-code

Input:

````markdown
[[Inbox/ideas#Later]] and `[[not/a/link]]`

```text
[[also/not/a/link]]
```
````

Reads as:

```yaml
links:
  - { target: Inbox/ideas, text: null }
```

### Backlinks

A Page's backlinks are the Pages linking to it, by a wiki link to its name
or by a markdown link to its `.md` file relative to the linking Page's
folder (`[the plan](../plan.md)`; a link with a scheme such as `https:` or
`slate:`, or starting with `/`, isn't relative). Links in code don't count, nor
do links that leave the Space. Each backlink is the linking Page and the
1-based line the link is on, by path then line; a Page linking to itself
isn't listed. Each carries the linking Page's title: its first `# `
heading, else its file name without `.md`.

### Unlinked mentions

A Page's unlinked mentions are the places another Page names its title
(its first `# ` heading; a Page without one has none) without linking it:
the title in any case, on word boundaries (no letter, digit or `_` either
side), outside wiki and markdown links, inline and fenced code, and the
frontmatter. Every occurrence counts. "link it" rewrites one to
`[[<path without .md>|<the text as written>]]`, so it becomes a backlink.
A link is a wiki link, a markdown link or image (`[text](dest)`, no `]`
inside the text), an autolink (`<https://…>`) or a bare `http(s)://` URL.

#### Example: unlinked-mentions

The mentions of a Page titled `Login flow` in one other Page. Each line
of the output is the line number and the text as written.

Input:

````markdown
---
topic: login flow
---
# Notes

The Login flow changed; the login flowchart didn't.
See [[plans/auth|the login flow]], [login flow](auth.md) and `login flow`.
Café login flow, <https://x.com/login flow> and ![login flow](a.png).
[a note] then login flow [x](y)

```
login flow
```
````

Reads as:

```text
6: Login flow
8: login flow
9: login flow
```

#### Example: link-targets

The Page each link names, from the Page it is on. slate-core's links graph
and the UI's preview and `gd` follow the same rule. Each line is the linking
Page, the link and the Page it names (`none`: not a link to a Page), split
by ` → `.

Input:

```text
plans/v1/tickets/TICK-001.md → [the plan](../plan.md) → plans/v1/plan.md
Inbox/x.md → [a](auth%20flow.md#top) → Inbox/auth flow.md
a.md → [c](./b/c.md) → b/c.md
a.md → [c](<b/c d.md>) → b/c d.md
a.md → [x](https://e.com/x.md) → none
a.md → [x](slate://notes/open/x.md) → none
a.md → [x](/x.md) → none
a.md → [x](x.png) → none
b/a.md → [x](../../x.md) → none
a.md → [[Projects/slate/GLOSSARY]] → Projects/slate/GLOSSARY.md
a.md → [[plans/v1/plan#Goals|the plan]] → plans/v1/plan.md
a.md → [[notes/idea.md]] → notes/idea.md
a.md → [[ |x]] → none
```

#### Example: backlinks

Input (`plans/v1/plan.md`):

```markdown
# v1
```

Input (`plans/v1/tickets/TICK-001.md`):

```markdown
# TICK-001

Part of [the plan](../plan.md).
```

Input (`Inbox/ideas.md`):

```markdown
See [[plans/v1/plan|the v1 plan]].
Also [[plans/v1/plan]] again.
```

Reads as:

```yaml
backlinks of plans/v1/plan.md:
  - { path: Inbox/ideas.md, line: 1 }
  - { path: Inbox/ideas.md, line: 2 }
  - { path: plans/v1/tickets/TICK-001.md, line: 3 }
```

## slate:// links

Three forms. `<space>` is a Space name from the Spaces config.

| Form | Resolves to |
|---|---|
| `slate://<space>/page/<uid>` | the Page with that `uid` in that Space |
| `slate://page/<uid>` | the Page with that `uid`, searching every Space (default Space first); more than one match is an error naming them |
| `slate://<space>/open/<path>` | the Page at that path in that Space (fallback for Pages without a UID) |

- `<path>` is the Page name (no `.md`; a trailing `.md` is accepted), each
  segment percent-encoded (a space is `%20`).
- Space names are lowercase letters, digits and `-`, starting with a letter
  or digit. `page` and `open` are reserved and can't be Space names, so
  `slate://page/<uid>` is never read as a Space called `page`.
- "Copy link" always produces the first form, adding a `uid` if the Page has
  none.
- Wherever slate takes a Page (the `slate mcp` tools), it accepts a
  Space-relative path (`plans/v1/plan.md`, or `plans/v1/plan` without the
  `.md`, as links name Pages), a bare Page UID (`k3f9x2qa`) or any of these
  links. A bare name that looks like a UID (`scratch1`) is a UID when a Page
  has it, else the Page of that name. A link that names a Space uses that Space; a bare UID
  or `slate://page/<uid>` with no Space given is searched in every Space.
  A link naming a different Space from the one the caller gave is an error.

#### Example: page-address

Space `notes` holds `plans/v1/plan.md` and `other.md` (with `uid: k3f9x2qa`);
there is no `scratch1.md` yet. Each address on its own line:

Input:

```text
plans/v1/plan.md
plans/v1/plan
k3f9x2qa
scratch1
slate://notes/open/plans/v1/plan
slate://notes/page/k3f9x2qa
```

`scratch1` is where a write would create it.

Reads as (address → the Page's path):

```yaml
plans/v1/plan.md: plans/v1/plan.md
plans/v1/plan: plans/v1/plan.md
k3f9x2qa: other.md
scratch1: scratch1.md
slate://notes/open/plans/v1/plan: plans/v1/plan.md
slate://notes/page/k3f9x2qa: other.md
```

#### Example: link-space-page

Input:

```text
slate://chalk/page/k3f9x2qa
```

Reads as:

```yaml
link: { space: chalk, uid: k3f9x2qa }
```

#### Example: link-page-any-space

Input:

```text
slate://page/k3f9x2qa
```

Reads as:

```yaml
link: { space: null, uid: k3f9x2qa }
```

#### Example: link-open-path

Input:

```text
slate://work/open/Inbox/auth%20flow
```

Reads as:

```yaml
link: { space: work, path: Inbox/auth flow }
```
