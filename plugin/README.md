# agentic-workflow

The Claude Code plugin **`sw`**: workflow skills (forks of
[mattpocock/skills](https://github.com/mattpocock/skills)) that grill, spec,
ticket, build and review work, keeping every plan, grill round, spec, ticket
and review as markdown in a notebook.

This repo holds only the plugin: `skills/`, `scripts/`, `.claude-plugin/`.
The notes live in **`~/chalk`**, a local git repo that is the default Space of
slate (`~/git/personal/slate`), where the Board, grill forms and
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

## Install

```bash
# in Claude Code
/plugin marketplace add ~/git/personal/agentic-workflow
/plugin install sw@agentic-workflow
```

Restart the session; the skills show up as `/sw:<name>`.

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
./scripts/check.sh                          # also runs as the pre-commit hook
git commit …
/plugin marketplace update agentic-workflow # in Claude Code, then restart
```

For a quick test without reinstalling: `claude --plugin-dir ~/git/personal/agentic-workflow`.

The hook lives in `.githooks/`; on a fresh clone run
`git config core.hooksPath .githooks`.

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

## Git

Remote: `git@github.com:scott-janes/agentic-workflow.git` (private, SSH).
`~/chalk` is a separate, local-only repo.

```bash
git pull --rebase && git push
```

## Safety rules

- Skills write only inside the Space (`~/chalk`), and change existing pages
  with targeted edits so what you do in slate mid-session isn't overwritten.
- Skills never edit this repo. Even if one did, the running plugin is a
  cached copy that only changes on `/plugin marketplace update`.
- Nothing is created in Jira without an explicit yes.

## Troubleshooting

- **`/sw:…` not found** → `/plugin` → check `sw@agentic-workflow` is
  installed and enabled; restart the session after installing or updating.
- **Old skill behaviour after an edit** → you edited `skills/` but didn't run
  `/plugin marketplace update agentic-workflow`.
- **Permission prompt on every notebook write** → `additionalDirectories`
  (Install), or connect the slate MCP.
