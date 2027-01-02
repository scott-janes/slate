# Changelog

All notable changes to slate, newest first. Versions are the workspace
version (`make version V=…` sets it everywhere).

## Unreleased

- **Code review in slate:** with `on` in a project's `Code review` column in
  `_config.md`, a build ends in Awaiting you instead of Done, and its card
  opens the code it wrote in REVIEW: the files that changed and their diffs,
  in colour, inline or side by side (`SPC g d`), by file or commit by commit
  (`gc`). **Hunks**, which it opens in, shows one change at a time: `a` fine,
  `c` comment, `s` skip, and a summary at the end. **Tour** goes step by step
  through what the agent wrote of its change, why before what, and a big one
  opens in it. Settings → Agents → Steps → **Tour** has another, cheaper model
  write it, which is sent the code. `1` `2` `3` go from one to another (Settings → Agents → Code
  review).
  Comment on a line, a file or all of it, reply, resolve, and tick the files
  you have viewed. **Approve** moves the ticket to Done, listing any open
  comments first; a comment marked **Nit** (`NBD:`) is only a suggestion and
  never holds it up. **Request changes** sends your comments to the agent
  session that built it, which fixes or answers each one and hands the ticket
  back. The next round opens on what changed since your last review, with your
  comments at their lines' new places. What `/sw:check` found and build didn't
  fix is there as dimmed comments to **Keep** or **Dismiss**, with a link to its
  report. Rest the mouse on a name to see its type and docs, from the language
  server installed for that language (Settings → Agents → Code review),
  and cmd-click it (Ctrl on Linux and Windows) to read the file it is defined
  in, and come back. When the repo isn't at the reviewed commit, slate makes a
  worktree for that, and removes it when you approve.
  The comments are on a Page in the plan's `reviews` folder. Off unless you turn it on.

## 0.4.0 — 2026-12-31

- **slate updates itself:** it looks for a new version when it opens and once
  a day, and says when there is one, with **Restart to update** and what's
  new. Nothing is installed until you choose it, and it says first if an
  agent run would stop. Settings → Updates has the version you run, **Check
  for updates** and a switch. On Windows, macOS and the Linux AppImage; a
  `.deb` links to the download. Every update is checked against slate's
  signing key. This version still has to be installed by hand.
- **`slate update`** does the same on a server with no desktop
  (`slate update --check` only looks). There `slate mcp` also installs a new
  version in the background, for the next session, unless
  `install_without_app = false` is under `[updates]` in `config.toml`.
- **slate on a server with no desktop:** one static `slate` for Linux (x64
  and arm64) with an install line (`install-server.sh`), for the machine your
  agents run on. It has the commands and no app.
- **`slate get <space>`** brings a Space to a computer from a terminal: from
  slate's Forgejo on the same machine, your server at an address, or any git
  remote. It syncs by itself from then on.
- **`slate connect`** gives slate to the Claude Code, T3 Code and OpenCode on
  a computer, as Settings → Agents → Connect does. `slate --version` says
  which slate it is.
- **Builds in T3 Code can use the shell:** a T3 Code run was told, as Claude
  Code's background runs are, to use no shell, which a build needs. It now
  gets a note of its own: ask through a question round, so it shows in slate,
  and use its tools as usual.
- **T3 Code's models in Settings:** the model pickers list every provider set
  up in T3 Code with its models ("Claude → Opus 5.6"), instead of asking you
  to type the id. Each step keeps its own provider, so one can run on Codex
  and another on Claude.
- **Settings in a narrow window:** a row's wide controls go below its text
  instead of squashing it, notes sit under their row, and no tab scrolls
  sideways.
- **Reviewed on one computer, reviewed on all:** in a Space with a remote,
  what you accept or revert in REVIEW is shared with the Space's other
  computers at the next sync, and stops holding their Board cards. What waits
  on one waits on all, a new computer too. slate keeps it in hidden files in
  the Space (`.slate/reviewed/`), committed as `slate: reviewed 3 pages`. An
  older slate ignores them, so update each computer.
- **Fixed: a change synced late was taken as reviewed.** One committed on
  another computer before you reviewed the Page here, but synced after, now
  shows in REVIEW.
- **Fixed: Pages with names like `Café.md` or `计划.md`** were missing from
  REVIEW once committed, and from the Space's History.
- **Nothing to review in a Space new to a computer:** REVIEW no longer lists
  the last week's changes in a Space you have just cloned or got from your
  server: what it held when it came counts as reviewed, until the computer
  the Space began on has shared its reviews. Clones made before this update
  are put right too.

## 0.3.1 — 2026-12-31

- **Changes on two computers are put together:** a sync merges what changed
  here and elsewhere since the last one, unless it is the same lines, which
  are refused as before, now naming the Page.
- **Syncing without the app:** with `[history] sync_without_app` on, for a
  server, `slate mcp` syncs the auto-sync Spaces in the background while an
  agent works. It never waits for a remote, and elsewhere never asks one.
- **Spaces cloned with `git clone` on Windows:** their Pages, which git
  writes there with Windows line endings, no longer show as changed, stop a
  sync, or commit whole when one line was edited.
- **Connecting a computer to your server later:** it no longer has to be
  slate's first screen. An empty Space takes the notes the server has from
  **Settings → Spaces → Sync → My server…**, and your server's `ssh://…` link
  asks for the server's login wherever it is typed (the first screen, Test,
  Sync now, Clone) instead of failing with "Host key verification failed".

## 0.3.0 — 2026-12-31

- **Sync a Space with a remote:** core `fetch`, `ahead_behind` and
  fast-forward `pull` (refuses a diverged branch), `SPC g s` and the
  status bar's `↑ahead ↓behind` badge, Sync in REVIEW's History list and
  the branch menu; **Settings → Spaces → Sync** sets a Space's remote URL
  (Test with `git ls-remote`, Set, Sync now) and **Clone a Space from a
  remote**; **auto-sync**, per Space and off until you turn it on
  (`[history] auto_sync_spaces`), pushes each commit and pulls at start and
  every five minutes. Push-only `P` in
  History stays.
- **Set up my server:** give slate the address and login of a server with
  Docker (**Settings → Spaces → Sync → My server…**), and it starts a private
  git server (Forgejo) there, uploads the Space and keeps it synced. The
  password is used once and never saved.
- **A project's repo per computer:** in a synced Space, a repo that is
  somewhere else on this computer than `_config.md` says is remembered here
  only, and Settings → Agents shows which projects aren't on this computer.
- **Private projects:** Settings → Spaces keeps a project on this computer,
  out of everything the Space syncs, with its own local history.
- **Your Space on a new computer:** slate's first screen can get it from
  your server or any git remote, besides making an empty one.
- **Fixed: caches and data in the wrong folder.** With `XDG_CACHE_HOME` or
  `XDG_DATA_HOME` set, and always on Windows, 0.2.0 wrote straight into that
  folder rather than into `slate` in it. What it left there is moved in.
- **Open in the agent's app:** Settings → Agents chooses whether Claude
  Code and OpenCode open in a terminal or in their desktop app, for builds
  and for Open in terminal. In the app the prompt is typed in; you send it.
- **T3 Code:** "Open in terminal" opens the thread in T3 Code instead (it
  has no terminal) and no longer stops slate following the run; a few
  failed polls (T3 Code updating itself) don't end a run; starting a run
  doesn't freeze the windows.
- **Search models:** settings changed while a model downloads are kept, and
  its progress no longer counts the models already there.
- **CI:** Linux, UI and Windows checks run side by side on pull requests
  (Windows only when Rust changed, none for developer docs alone), macOS
  weekly and on tags. A version tag must match slate's version, and puts the
  `.deb`, AppImage, Windows installer and `.dmg` on a GitHub release. Rust is
  pinned in `rust-toolchain.toml`.
- **Linux and Windows:** slate is built for all three systems. Shortcuts
  use Ctrl for ⌘ and are shown that way, in Help too; agent runs open in
  your desktop's terminal, Windows Terminal or PowerShell (WezTerm and
  Ghostty as before); CLIs are found where npm, WinGet, Scoop and snap put
  them; cleaned-up sessions go to the system's Trash or Recycle Bin; and the
  packages are a `.deb`, an AppImage and a Windows installer. On Wayland,
  where an app often can't take a system-wide shortcut, bind the new `slate
  capture` in the desktop's keyboard settings.
- **The `slate` command:** an AppImage, the Windows installer and a dragged
  `.app` put `slate` in `~/.local/bin` themselves, so Claude Code's hooks
  find it and cards show the agent working or waiting.
- **Icon:** a new one, an S carved in slate, on all three systems.
- **Docs:** README and Help speak of agents generally (Claude Code,
  OpenCode, T3 Code); MIT `LICENSE`; `plugin/README.md` notes the plugin
  works from all three agents.

## 0.2.0 — 2026-12-30

- **T3 Code agent:** `AgentKind::T3` with live (polling) or final-reply
  output, Connect support, model discovery, and a background-only run mode
  (no terminal).
- **Per-step agents and models:** a different agent and model per step of
  the flow (`[agents].steps`), with a Settings UI, plus model pickers for
  Claude Code, OpenCode and T3 Code.
- **Embedder catalog:** six local ONNX search models to download and delete
  from Settings → Search; `core/src/embedding.rs` replaces the single
  MiniLM embedder.
- **Parallel ticket runs:** run a plan's tickets in parallel or in order,
  each in its own git worktree; merged worktrees and old sessions cleaned
  up automatically.
- **Review gate and fulfilment checks:** a spec or ticket an agent changed
  can't be built until accepted in Review; `/sw:build` ends each plan by
  checking the work against what it asked for.
- **v1.2 polish:** title and frontmatter search, backlinks and unlinked
  mentions, pill pickers in the header, and sessions on any Page.
