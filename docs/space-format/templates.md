# Templates and images

Part of [the Space format](index.md).

## Templates

A template makes a new Page with a known shape.

- slate has built-in templates: **Plan**, **Grill round**, **Spec**,
  **Ticket**, **Review**, **Retro**, **Handoff**, **ADR**, shared by every
  Space.
- A Space's own templates are Pages in its `templates/` folder with
  frontmatter `type: template`. The template's name is its file name without
  `.md` (`templates/Spec.md` → `Spec`). Pages in `templates/` without
  `type: template` are ordinary Pages.
- A Space template with the same name as a built-in (compared ignoring case)
  overrides the built-in in that Space.
- `page_type:` in the template's frontmatter is the `type:` of Pages made
  from it. On create, the new Page's frontmatter is the template's, with
  `type:` set to `page_type`'s value and `page_type` removed. Without
  `page_type`, the `type:` line is removed.
- Placeholders are `{{name}}`, filled on create in the frontmatter and body.
  slate always fills `{{title}}`, `{{date}}` (today, `YYYY-MM-DD`) and
  `{{project}}` (empty if none); others come from the caller. A placeholder
  with no value is left as it is.
- New Pages go to the Space's Inbox by default: `inbox/`, or `Inbox/` when
  only that exists (folder names compared exactly, though macOS ignores
  case). The file is `<title>.md`, with `/` and `\` in the title turned
  into `-`. The caller may give a `.md` path instead, or a folder to put
  `<title>.md` in. Creating never replaces an existing Page.
- Only Pages directly in `templates/` are templates (not subfolders).
  Templates are listed built-ins first, in the order above (an override
  keeps the built-in's name), then the Space's others by name.

#### Example: template-page

Page: `templates/Decision.md`

Input:

```markdown
---
type: template
page_type: note
project: "{{project}}"
created: "{{date}}"
---
# {{title}}

* [ ] Decide {{title}} [status: awaiting-you]

## Options
```

#### Example: template-create

Today: 2026-01-14

Created from `template-page` with title `Cache layer`, project `aeris`, at
`Inbox/Cache layer.md`:

```markdown
---
type: note
project: "aeris"
created: "2026-01-14"
---
# Cache layer

* [ ] Decide Cache layer [status: awaiting-you]

## Options
```

#### Example: template-override

Page: `templates/spec.md` with frontmatter `type: template`

Reads as:

```yaml
templates:
  Spec: space   # overrides the built-in Spec in this Space
  Plan: built-in
```

### Making a template

"New template" makes a Space template: `templates/<name>.md` (the name made
a file name as titles are), with `type: template` and a starter body using
the placeholders. It never replaces an existing Page; the empty name is
refused.

#### Example: template-new

New template `Meeting`, at `templates/Meeting.md`:

```markdown
---
type: template
created: "{{date}}"
---
# {{title}}

```

### Built-in templates

The built-ins make Pages in the sw shapes, with tasks in the lean format
(only `[status: …]`; project, kind and agent are inferred). Besides
`{{title}}`, `{{date}}` and `{{project}}` they use these placeholders, which
the caller fills (unfilled ones stay as written, for the user to fill):

| Template | Makes `type:` | Other placeholders | Task |
|---|---|---|---|
| Plan | `plan` (`status: awaiting-you`, `stage: draft`) | | `Grill {{title}}` |
| Grill round | `grill-round` (`status: awaiting-you`) | `{{plan}}`, `{{round}}` | the round itself, one empty `Q1` |
| Spec | `spec` (`status: awaiting-you`, `stage: draft`) | `{{plan}}`, `{{id}}` | `Review {{id}}` |
| Ticket | `ticket` (`status: todo`, `blocked_by: []`) | `{{plan}}`, `{{id}}`, `{{spec}}`, `{{branch}}` | `Build {{id}}` |
| Review | `review` | `{{plan}}` | `Read the review of {{title}}` |
| Retro | `retro` | | none |
| Handoff | `handoff` | | none |
| ADR | `adr` (`stage: proposed`) | | none |

Every task the built-ins add has `[status: awaiting-you]`. Every built-in but
Grill round sets `created: {{date}}`.

### Agent instructions in templates

A template (like any Page) may carry instructions for an agent in HTML
comments that start with `claude:`: `<!-- claude: … -->`, on one line or
over several. They are ordinary text to slate:

- A Page made from a template keeps them as written, placeholders inside
  them filled like any others.
- slate's preview doesn't show them; its editor shows them dimmed.
- Agents read them as part of the Page's text (`read`); the sw skills
  follow them when they fill the Page in.
- One inside a fenced code block is code, shown as written.

#### Example: template-claude-comment

Page: `templates/Decision.md`

Input:

```markdown
---
type: template
page_type: note
---
# {{title}}

<!-- claude: list two or three options for {{title}} with their costs;
don't pick one, the user decides -->
## Options

<!-- claude: keep this short --> Write the decision here.
```

#### Example: template-claude-comment-create

Created from `template-claude-comment` with title `Cache layer`, at
`Inbox/Cache layer.md`:

```markdown
---
type: note
---
# Cache layer

<!-- claude: list two or three options for Cache layer with their costs;
don't pick one, the user decides -->
## Options

<!-- claude: keep this short --> Write the decision here.
```

## Images

A Page shows an image with markdown image syntax, its path relative to the
Page's folder: `![diagram](assets/cache-layer-1.png)`.

- Pasting or dropping an image into a Page in slate saves it as
  `assets/<page-slug>-<n>.<ext>` in the Page's folder and inserts
  `![](assets/<page-slug>-<n>.<ext>)`. `<page-slug>` is the Page's file
  name without `.md`, lowercased, each run of characters other than ASCII
  letters and digits made one `-`, with no `-` at either end (`page` if
  nothing is left); `<n>` is the lowest number from 1 that no
  `<page-slug>-<n>.*` file there has yet, whatever its kind. An existing file is never replaced. `<ext>` is `png`, `jpg`,
  `jpeg`, `gif` or `webp`; others are refused. The `assets/` folder is made
  if needed and must stay inside the Space.
- A Page's **images** are its `![…](…)` links outside fenced code whose
  target is a relative path to a file inside the Space, as Space-relative
  paths in the order they appear, each once. A target in `<…>` may hold
  spaces; `%XX` escapes are decoded; a `"title"` after the target is
  ignored. Links with a scheme (`https:`, `data:`, `slate:` …), absolute
  paths, paths leading out of the Space and files that aren't there are
  not images of the Page. `read` (MCP) lists them, with their absolute
  paths, after the Page's text, so an agent can open them.

#### Example: image-save

Page: `projects/aeris/plans/2026-01-14-auth/plan.md`, with
`projects/aeris/plans/2026-01-14-auth/assets/plan-1.png` already there; a
PNG pasted:

```yaml
saved: projects/aeris/plans/2026-01-14-auth/assets/plan-2.png
inserted: "![](assets/plan-2.png)"
```

#### Example: image-slug

```yaml
"plan.md": plan
"Cache layer.md": cache-layer
"TICK-024: Agent context.md": tick-024-agent-context
"---.md": page
```

#### Example: page-images

Page: `notes/Cache layer.md`, with `notes/assets/cache-layer-1.png` and
`shared/flow chart.png` there, and no `notes/assets/gone.png`

Input:

````markdown
# Cache layer

![diagram](assets/cache-layer-1.png) and again ![](assets/cache-layer-1.png)
![remote](https://example.com/x.png) ![inline](data:image/png;base64,AAAA)
See ![flow](<../shared/flow chart.png> "Flow") or ![](../shared/flow%20chart.png).
![missing](assets/gone.png) ![out](../../etc/passwd.png) ![abs](/tmp/x.png)

```markdown
![in code](assets/cache-layer-1.png)
```
````

Reads as:

```yaml
images:
  - notes/assets/cache-layer-1.png
  - shared/flow chart.png
```
