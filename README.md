<div align="center">

<img src="docs/images/icon.png" width="96" height="96" alt="slate">

# slate

**Plan with an agent. Build with an agent. Keep every word as markdown you own.**

A local-first markdown notes app and kanban board for spec-driven development
with AI coding agents. Your ideas turn into grilled plans, specs, tickets and
shipped code, with your agent doing the work and you holding the pen.

![Platforms](https://img.shields.io/badge/macOS%20%C2%B7%20Linux%20%C2%B7%20Windows-000000)
![Rust](https://img.shields.io/badge/Rust-edition%202024-b7410e?logo=rust&logoColor=white)
![Tauri](https://img.shields.io/badge/Tauri-v2-24c8db?logo=tauri&logoColor=white)
![Svelte](https://img.shields.io/badge/Svelte-5-ff3e00?logo=svelte&logoColor=white)
![MCP](https://img.shields.io/badge/MCP-server-7c3aed)
![License](https://img.shields.io/badge/license-MIT-green)
![CI](https://github.com/scott-janes/slate/actions/workflows/ci.yml/badge.svg?branch=main)

[Website](https://scott-janes.github.io/slate/) · [Help](https://scott-janes.github.io/slate/help/index.html) · [Features](#features) · [How it works](#how-it-works) · [Quick start](#quick-start) · [Agent and MCP integration](#agent-and-mcp-integration) · [Roadmap](#roadmap) · [Contributing](CONTRIBUTING.md)

</div>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/board-light.png">
  <img alt="The Board: plans, specs, tickets and grill rounds in Awaiting you, To do, Doing, Blocked and Done columns, each card with its branch, PR and a Build button" src="docs/images/board-dark.png">
</picture>

## Why slate?

Working with coding agents produces a lot of words: plans, decisions,
specs, tickets, reviews. They usually end up scattered across chat
history and terminal scrollback. slate keeps all of it in one folder of
plain markdown, in git, and gives you a proper app over it:

- **Your files, always.** A Space is a folder of `.md` files. Open it in any
  editor, grep it, sync it. Nothing is locked inside slate.
- **One place to see what's going on.** The Board shows every plan, spec,
  ticket and question, and which ones are waiting on you.
- **Agents work in the same files.** slate is also an MCP server, so
  Claude Code, OpenCode or T3 Code reads and edits your notes directly, and
  the app updates live.
- **You stay in control.** Every outside change shows up in Review, where
  you keep or undo it one hunk at a time.

## Features

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🗂️ The Board</h3>
      Every plan, spec, ticket and grill round as a card, in columns from
      their frontmatter: <b>Awaiting you</b>, To do, Doing, Blocked, Done.
      Cards show the ticket's branch, its PR and CI, criteria progress, and
      a <b>▶</b> button that runs the next step.
    </td>
    <td width="50%" valign="top">
      <h3>🔥 Grill rounds</h3>
      Before anything is built, the agent interviews you about the plan. Its
      questions open as a form in slate, each with a suggested answer:
      accept it with <code>⌃Y</code> or write your own. The agent carries on
      by itself once the last one is answered.
    </td>
  </tr>
  <tr>
    <td><img alt="A grill round: Claude's question, its suggested answer and the options to pick from" src="docs/images/grill.jpg"></td>
    <td><img alt="Write: the file tree, a plan in the Vim editor and its rendered preview side by side" src="docs/images/write.jpg"></td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🔍 Review</h3>
      Anything changed outside slate (an agent, another editor, a
      <code>git pull</code>) lands here as a diff. Accept or revert it hunk
      by hunk, side by side or inline, with the file's git history
      underneath. slate auto-commits your own edits.
    </td>
    <td width="50%" valign="top">
      <h3>✍️ Write</h3>
      CodeMirror 6 with real Vim keys, a live preview with Mermaid diagrams
      and Shiki highlighting, wiki links, backlinks and unlinked mentions,
      pinned Pages, and status pills you can click. Everything works from
      the keyboard, and from the mouse too.
    </td>
  </tr>
  <tr>
    <td><img alt="Review: a Page Claude changed, as a side-by-side diff with Accept and Revert for each hunk" src="docs/images/review.jpg"></td>
    <td><img alt="Today: the day's todos beside what is awaiting you and what is being built" src="docs/images/today.jpg"></td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🤖 Agents that run themselves</h3>
      One click runs an agent on the next step: Claude Code, OpenCode or
      T3 Code, with a different agent and model per step of the flow.
      Grilling and reviews run in the background, builds in your terminal;
      T3 Code runs every step in the background. Build a ticket in its own
      git worktree, or run a whole plan's tickets in parallel or in order.
      Read any session's transcript from inside slate.
    </td>
    <td width="50%" valign="top">
      <h3>☀️ Today</h3>
      Your todos for the day next to everything awaiting you and everything
      being built, across all your Spaces. <code>⌘⇧Space</code> captures
      an idea from any app, and <b>Plan it</b> turns a todo into a plan.
    </td>
  </tr>
</table>

**And more:** full-text search (tantivy) with optional on-device semantic
search (six embedder models to pick from), a window per Space, Tokyo Night,
Catppuccin and slate's own themes in dark and light, a command palette,
which-key hints for leader keys, weekly Insights, notifications, and
`slate://` links that open a Page from anywhere.

## How it works

slate ships the workflow skills **`sw`** (a Claude Code plugin, and usable
from OpenCode and T3 Code too), which take an idea all the way to merged
code. Every step writes a markdown Page, and every Page is a card on the
Board.

Idea → Plan → Grill → Spec → Tickets → Build → Check.

```mermaid
flowchart LR
    idea([💡 Idea]) --> plan[Plan]
    plan --> grill[🔥 Grill]
    grill --> spec[Spec]
    spec --> tickets[Tickets]
    tickets --> build[▶ Build<br/>test-first]
    build --> check[Check<br/>review]
    check -->|fixes| build
    check --> done([✅ Done])
```

| Step | In slate | In a terminal (agent skill) | Writes |
| --- | --- | --- | --- |
| Idea | **Add todo** in Today, or `⌘⇧Space` anywhere | | a line in `todo.md` |
| Plan | **Plan it** on the todo | | `inbox/<idea>.md` |
| Grill | **▶ Grill** | `/sw:grill` | `grill/round-01.md` |
| Spec | **▶ Write spec** | `/sw:spec` | `spec/SPEC-001-<topic>.md` |
| Tickets | **▶ Make tickets** | `/sw:tickets` | `tickets/TICK-NNN-<topic>.md` |
| Build | **▶ Build** | `/sw:build` | the code, test-first, one branch per ticket |
| Check | runs after Build | `/sw:check` | `reviews/<date>-<topic>.md` |

Drive it from the app, from the terminal, or both: `SPC c` copies the next
`/sw:` command for any card.

**Which agent runs what.** slate runs **Claude Code**, **OpenCode** or
**T3 Code** — one default, and optionally a different agent and model per
step in Settings → Agents.

| Agent | Background steps (grill, spec, tickets, check) | Terminal steps (build, pickup) | Live output |
| --- | --- | --- | --- |
| Claude Code | headless, in the Agent panel | a terminal window (WezTerm, Ghostty, iTerm or the system's own), or the Claude app | transcript |
| OpenCode | headless, in the Agent panel | a terminal window, or the OpenCode app | transcript |
| T3 Code | background thread in T3 Code, in the Agent panel | background thread (T3 Code has no terminal) | live or final reply |

## Quick start

**Installers** for each version are on the
[releases page](https://github.com/scott-janes/slate/releases): a `.dmg` for
macOS, a `.deb` or an AppImage for Linux, and an `.exe` for Windows. They
aren't signed yet, so the first start warns you. On Windows choose **More info
→ Run anyway**; on macOS, System Settings → Privacy & Security → **Open
Anyway**.

slate says when there is a new version. **Restart to update** installs it
(Windows, macOS and the AppImage; for the `.deb` it links to the download).
It asks GitHub once a day and sends nothing about you; the switch is in
Settings → Updates.

**From source**, you'll need Rust (edition 2024), Node 22+ and [pnpm](https://pnpm.io), and
on Linux and Windows what [Tauri needs](https://tauri.app/start/prerequisites/).

```sh
git clone https://github.com/scott-janes/slate.git
cd slate
make install    # macOS: builds a release into /Applications, links `slate` into ~/.local/bin
make release    # Linux, Windows: builds the package into target/release/bundle/
```

On Linux install the `.deb` or run the AppImage; on Windows run the
installer in `nsis/`. Shortcuts written with `⌘` here are Ctrl there.

Open slate. It offers to create your first Space, `~/chalk`, as a git repo.
Then connect an agent in **Settings (`⌘,`) → Agents → Connect**: slate
adds its MCP server and installs the `sw` skills for you. Or add the server
by hand:

```sh
claude mcp add --scope user slate -- slate mcp
```

The in-app Help (`SPC ?`) starts with a five-minute walkthrough, and `?`
lists every key.

<details>
<summary>Install options</summary>

`APP_DIR` and `BIN_DIR` choose where things go:

```sh
make install APP_DIR=~/Applications BIN_DIR=/usr/local/bin
make uninstall APP_DIR=~/Applications BIN_DIR=/usr/local/bin
```

Neither touches a `slate` in `BIN_DIR` that isn't its own link, or a
`slate.app` that isn't slate's (bundle id `dev.slate.app`). Make sure
`BIN_DIR` is on your `PATH`.

</details>

## Syncing a Space

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/sync-light.jpg">
  <img alt="Settings → Spaces: the Space's remote with Test, Set, Sync now and My server…, Clone a Space from a remote, Auto-sync, and Private projects with homelab kept on this computer" src="docs/images/sync-dark.jpg">
</picture>

Have a server or NAS with Docker? **Settings (`⌘,`) → Spaces → Sync → My
server…** asks for its address and your login, and does the rest: it starts a
private git server ([Forgejo](https://forgejo.org)) in Docker there, uploads
the Space and keeps it synced. The password is used once and never saved. On
your next computer, slate's first screen gets it back: **Get it from my
server…** (or **a remote…** for any other git remote). The server's port 2222
must be reachable from your computers.

Underneath, a Space is a git repository, so any git remote works too: a bare
repo over SSH, or GitHub/Gitea. **Settings (`⌘,`) →
Spaces → Sync** sets each Space's remote URL (Test checks it with
`git ls-remote`), runs **Sync now** (pull, then push) and
**Clone a Space from a remote** into a folder. Offline is free — the local
repo is the source of truth; `SPC g s` syncs from anywhere, the status bar
shows `↑ahead ↓behind`, and what changed on two computers is put together
unless it is the same lines (merge those by hand with `git`, then sync again). **Auto-sync** is off until you
turn it on for a Space; then slate syncs it after each commit, at start and
every five minutes. It pushes the whole branch, so think twice in a Space
that lives inside a code repository.

**On a server your agents run on**, with no desktop (a Linux box you SSH into):

```sh
curl -fsSL https://github.com/scott-janes/slate/releases/latest/download/install-server.sh | sh
slate get chalk     # your Space's name; add --from <address> if your slate server is another box
slate connect       # gives slate to Claude Code, T3 Code and OpenCode there
```

Agents there work on that box's own copy, so nothing waits for the network,
and `slate mcp` syncs it in the background while an agent uses slate. That
slate keeps itself up to date too; `slate update` does it now.

**Private projects.** Settings → Spaces → **Private projects** keeps a
project on this computer only: nothing in its folder syncs from then on, and
it gets a local history of its own (REVIEW and restore work as before). It
isn't backed up or encrypted, so lean on the computer's own backups.

**A project's repo on each computer.** A project's code repository can live
in a different folder on each computer, or not be there at all: slate
remembers where it is per computer, and Settings → Agents shows the projects
that aren't on this one.

## Agent and MCP integration

`slate mcp` is a stdio MCP server over your Spaces: it works with any MCP
client, and slate runs Claude Code, OpenCode and T3 Code itself. Edits touch
only their own lines, and a Space can be made read-only for agents.

| Tool | What it does |
| --- | --- |
| `spaces` | lists your Spaces |
| `read` · `write` · `edit` | read a Page, write a whole one, or replace one exact piece |
| `search` | full-text or semantic search |
| `resolve` | finds a Page and its `slate://` link |
| `cards` · `set_page` | the Board's cards; move one, set its priority, mark it done |
| `tasks` · `set_task` | todos and task lines across Spaces |
| `answer_grill` · `wait_for_answers` | answer a grill question, or wait while you answer in slate |
| `start_run` | starts a step slate sent to this computer |
| `templates` · `create_from_template` | make a Page from a template |

The `sw` skills: `pickup`, `triage`, `grill`, `spec`, `tickets`, `build`,
`tdd`, `check`, `retro`, `handoff`, `jira` and the `notebook` storage
adapter. They are **forks of Matt Pocock's**
[`mattpocock/skills`](https://github.com/mattpocock/skills) (MIT, © 2026 Matt
Pocock), adapted to write a slate Space; each forked skill records the
upstream commit it came from. See [`plugin/README.md`](plugin/README.md).

## Roadmap

slate is planned in slate: every item below is a plan on its own Board,
grilled with an agent before it's built. As of December 2026:

### 🚧 Up next

Grilled and ready to build.

- **👀 Code review in slate.** A code review screen inside Review for each
  ticket once it's built: an inline or split diff with syntax highlighting,
  viewed by file or by commit. Leave comments on lines, then **Approve** or
  **Request changes**. Request changes sends the comments back to the
  ticket's agent session, which fixes each one and ticks it, or replies when
  it disagrees. Comments starting `NBD:` are suggestions. `/sw:check`'s
  findings show up as comments you keep or dismiss, and LSP gives hover and
  go-to-definition. Off by default, switched on per project. *11 tickets.*
- **📈 Deeper Insights.** How long each card has waited on you, how often
  the grill suggestions get accepted (per plan, over time), snooze and
  due dates on cards, a funnel of plans by stage with the stuck ones called
  out, a work-in-progress limit, and more in the weekly review.

### 🧭 Being planned

Drafts waiting for their grill round.

- **Plan overview page.** One page per plan: a pipeline across the top
  (Grill → Spec → Tickets → Shipped) with a Run button for the next step,
  and every round, spec, ticket and review in the plan with its status,
  age and blocker.
- **New wizard and plan types.** One **New** button that asks what you're
  making (a plan, a todo, a project) and walks you through it: the project,
  a Jira ticket, a template, and a type such as bug, feature, epic or a
  document-only discussion that needs a grill but no code.
- **Hardening from persona reviews.** Six personas went over slate and came
  back with 31 suggestions. First on the list is keeping your notes safe:
  MCP writes that refuse to overwrite a Page changed since an agent read it,
  fsync before every rename, and auto-commit failures shown as toasts.
  Then a smoother first run, less friction in the pipeline, and better
  views across plans.
- **Follow-ups.** The loose ends from recent plans, bundled to be built
  together: getting the Board build back under its 200 ms budget on a 10k-Page
  Space, every notice as a toast, and the review gate and ticket waves
  in MCP `cards`.

### ✅ Recently shipped

- **Your own sync server and private projects:** "Set up my server" starts
  Forgejo on your server or NAS and keeps a Space synced with it; a new
  computer gets the Space back from slate's first screen; a project can stay
  on one computer, and its repo can sit anywhere on each.
- **Open in the agent's app:** builds open Claude Code or OpenCode in their
  desktop app instead of a terminal, if you'd rather.
- **T3 Code, per-step agents and models, embedder catalog:** a third agent
  kind with live/final output modes, a different agent and model per step
  of the flow, and six semantic-search embedder models to download and
  delete.
- **Space sync:** a Space synced with a git remote from Settings, the branch
  menu or `SPC g s`, by hand or after each commit.
- **Linux and Windows:** keys, terminals and packages for all three systems,
  checked by GitHub Actions; a version tag publishes the installers.

Older releases are in [`CHANGELOG.md`](CHANGELOG.md).

## Credits

- [`mattpocock/skills`](https://github.com/mattpocock/skills) — the upstream
  for most of the `sw` workflow skills (MIT, © 2026 Matt Pocock).

## Built with

[Rust](https://www.rust-lang.org) ·
[Tauri v2](https://tauri.app) ·
[Svelte 5](https://svelte.dev) ·
[CodeMirror 6](https://codemirror.net) ·
[Tailwind v4](https://tailwindcss.com) ·
[tantivy](https://github.com/quickwit-oss/tantivy) ·
[rmcp](https://github.com/modelcontextprotocol/rust-sdk) ·
[fastembed](https://github.com/Anush008/fastembed-rs) ·
[Mermaid](https://mermaid.js.org) ·
[Shiki](https://shiki.style)

## Contributing

[**CONTRIBUTING.md**](CONTRIBUTING.md) covers the layout, setup, commands,
house rules and how branches and PRs work. In short:

```sh
make check   # everything: fmt, clippy, Rust tests, svelte-check, UI tests
make dev     # the app with hot reload
```

<sub>Screenshots come from `make shots`, which renders the UI over the test fakes.</sub>

## License

[MIT](LICENSE) © 2026 Scott Janes.
