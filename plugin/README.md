# sw: the workflow skills slate ships

The Claude Code plugin **`sw`** (also usable from OpenCode and T3 Code):
workflow skills (forks of
[mattpocock/skills](https://github.com/mattpocock/skills)) that grill, spec,
ticket, build and review work, keeping every plan, grill round, spec, ticket
and review as markdown in a notebook.

Install it with slate's **Settings → Agents → Connect** for any of the three
agents (Claude Code, OpenCode, T3 Code); slate copies the plugin to its data
folder and points the agent at it.

It lives in slate's repo as `plugin/` (`skills/`, `hooks/`, `.claude-plugin/`), and
the slate app bundle carries it. The skills are **forks of
[mattpocock/skills](https://github.com/mattpocock/skills)** (MIT, © 2026 Matt
Pocock), adapted to write a slate Space; each forked skill's `SKILL.md`
records the upstream commit it came from (`49dd158`, plugin 1.3.1). `sw`'s
MIT license and Matt's are compatible, and Matt's copyright notice travels
with the copies (see `plugin/LICENSE.mattpocock`).
the slate app bundle carries it. The notes live in **`~/chalk`**, a local
git repo that is slate's default Space, where the Board, grill forms and
Today view show them. How to use the two together is in slate's Help
(`SPC ?`: Driving from Claude, The sw skills, A day with slate).

```
workflow skills (pickup, triage, grill, spec, tickets, build, check, …)
        │  speak only: nb.read / nb.edit / nb.state / "jira pull"
        ▼
skills/notebook/   ← only place that knows paths, frontmatter, slate tools
skills/jira/       ← only place that knows Atlassian tools
        │
        ▼
~/chalk (slate Space)  ──  slate MCP when connected, plain files otherwise
```

`hooks/hooks.json` tells slate what Claude is doing: `UserPromptSubmit`,
`Stop` and `SessionEnd` each run `slate hook <event>`, so a card says
**Claude · working** mid-turn, **Claude · waiting** once the turn ends, and
nothing once the session closes. They can't fail Claude (`|| true`), and do
nothing for a session slate didn't start.

## Install

slate installs it: Settings → Agents → **Connect** → **sw skills
available** → **Fix…** → **Run it**. It registers slate's own copy of
this folder (in slate's data folder, `.plugin`, kept at slate's version)
as the `slate` marketplace, installs `sw@slate` from it, and removes an
old `sw@agentic-workflow` so the commands don't show up twice. Restart
open Claude sessions; the skills show up as `/sw:<name>`.

Don't register this repo folder by hand: Connect would repoint the
`slate` marketplace to its copy anyway.

Then, once:

- **slate MCP** (the skills use it when connected, files otherwise):

  ```bash
  claude mcp add --scope user slate -- slate mcp
  ```

- **Let the skills write the notes from any repo** without a prompt each
  time: add `~/chalk` to `permissions.additionalDirectories` in
  `~/.claude/settings.json`.
- **Notes somewhere else?** `export SW_SPACE=/path/to/space`.
- **Jira**: connect the Atlassian connector (claude.ai → Connectors). Without
  it the skills still work; you paste ticket text instead.
- **Matt's plugin**: disable `mattpocock-skills`, or keep it only for skills
  sw doesn't fork (`diagnosing-bugs`, `prototype`, `codebase-design`).
  sw has its own `tdd`.

### Changing a skill

Installed plugins are a **copy** in `~/.claude/plugins/cache`, so editing
`skills/` doesn't change the running skills until you update:

```bash
make check                         # in slate: runs scripts/plugin-check.sh
git commit …
/plugin marketplace update slate   # in Claude Code, then restart
```

For a quick test without reinstalling: `claude --plugin-dir ~/git/personal/slate/plugin`.

`plugin.json`'s `version` is slate's version; slate's tests fail when they
differ.

## The skills

| Skill | Does |
|---|---|
| `/sw:pickup` | **start here**: what's waiting on you / in flight for this repo, latest handoff, changed Jira tickets; loads the one you pick |
| `/sw:triage` | state machine over the inbox: categorise, verify, promote into a project or reject; offers a Jira bug |
| `/sw:grill` | design-tree interview in grill-round Pages you answer in slate (small plans: `lite`, a Decisions table inline in the plan); pulls the Jira ticket; glossary + ADRs as terms land |
| `/sw:spec` | conversation/plan → spec, no interview (multi-PR work only) |
| `/sw:tickets` | spec → tracer-bullet tickets, stacked PRs or trunk order per project; offers Jira subtasks for Stories |
| `/sw:build` | grilled plan (fast path), spec or ticket → branch or trunk, test-first via `tdd`, commit, then `check`; writes `## Outcome` + `## Follow-up` (follow-ups also to `todo.md`) |
| `/sw:tdd` | red → green at agreed seams, good-test rules, mock only at boundaries; owns the project's `TESTING.md` profile |
| `/sw:check` | two-axis review (Standards incl. tests / Spec) in parallel sub-agents, written to `reviews/` |
| `/sw:retro` | environment retrospective; accepted lessons → `LESSONS.md` |
| `/sw:handoff` | compact the session for `/sw:pickup` next time |
| `/sw:jira` | pull / refresh a ticket; create stories, bugs, subtasks **only after you confirm** |
| `notebook` | storage adapter, loaded by the others (not for direct use) |

All are manual (`disable-model-invocation`). Any skill that takes a plan,
page or ticket also takes a `slate://` link (slate's Copy link). Each forked
skill records the upstream commit it came from at the top; diff against that
before pulling in Matt's changes.

```
fast path (one PR):     ENG-123 ─▶ /sw:grill ─▶ /sw:build ─▶ (auto) check
multi-PR:               ENG-123 ─▶ /sw:grill ─▶ /sw:spec ─▶ /sw:tickets ─▶ /sw:build per ticket
from the inbox:         inbox ─▶ /sw:triage (or /sw:grill) ─▶ one of the above
every session:          /sw:pickup … /sw:handoff
```

Where things go in `~/chalk`, the frontmatter states that drive slate's
Board, and the per-project `flow: trunk | stacked` in `_config.md`:
`skills/notebook/references/`.

## Safety rules

- Skills write only inside the Space (`~/chalk`), and change existing pages
  with targeted edits so what you do in slate mid-session isn't overwritten.
- A workflow skill never edits slate's `plugin/` unless the plan it is
  building is about the skills. Even if one did, the running plugin is a
  cached copy that only changes when it is installed or updated again.
- Nothing is created in Jira without an explicit yes.

## Troubleshooting

- **`/sw:…` not found** → `/plugin` → check `sw@slate` is
  installed and enabled; restart the session after installing or updating.
- **Old skill behaviour after an edit** → you edited `skills/` but didn't run
  `/plugin marketplace update slate`.
- **Permission prompt on every notebook write** → `additionalDirectories`
  (Install), or connect the slate MCP.
