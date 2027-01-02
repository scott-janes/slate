# Changelog

All notable changes to slate, newest first. Versions are the workspace
version (`make version V=…` sets it everywhere).

## 0.5.1 — 2027-01-02

- **Sync** and **Push** send everything now: they first commit what
  auto-commit hasn't come to (or never does, when it is off), and save what
  you have just typed. Images in `assets/` folders go too, which auto-commit
  leaves out.
- **`slate pull` and `slate push`** on a server: take in what your other
  computers sent, or commit everything there and send it, without waiting for
  an agent's session to sync.

## 0.5.0 — 2027-01-02

- **Code review in slate:** read the code an agent built before it counts as
  done. Write `on` in a project's `Code review` column in `_config.md`, and its
  builds end in Awaiting you; the card opens the change in REVIEW.
  - Three ways to read it, on `1` `2` `3`: **Diff** has the files and all that
    changed in them, **Hunks** one change at a time, and **Tour** the steps in
    which the agent explains it (or another, cheaper model you pick in Settings,
    which is sent the code). By file or commit by commit, inline or side by
    side.
  - Comment on a line, a file or all of it; a **Nit** never holds the ticket up.
    What `/sw:check` found and build left is there to keep or dismiss.
  - **Approve** moves the ticket to Done. **Request changes** sends your
    comments to the session that built it, and the next round opens on what is
    new since. With Auto-sync on it takes the ticket for this computer first, as
    a Build does.
  - Rest the mouse on a name for its type and docs, and cmd-click it (Ctrl on
    Linux and Windows) to see where it is defined, if the language's server is
    installed.

  Off unless you turn it on. Help → Review and history has the rest.
- **Agents write less to make tickets and ask questions:** two new MCP tools,
  `create_tickets` (all of a plan's tickets in one call) and
  `create_grill_round`, take only what each ticket or question says. slate
  adds the numbers, paths, links, branch names and checkboxes, lists the
  tickets on the spec and moves the spec and plan on. The sw skills use them,
  and load less: how to write the files by hand is read only when slate isn't
  connected. Update the skills in Settings → Agents → Connect.
- The old MCP names `page_cards` and `set_card` are gone, as announced: use
  `cards` and `set_task`. `cards` no longer takes a task's filters (`agent`,
  `priority`, `done`, `personal`): use `tasks`.
- **Copy for agent** is the new name of Copy for Claude, and it copies the
  Page's `slate://` link, not its path on this computer: the command works
  on your other computers and after the Page moves. A Page without a `uid:`
  gets one. It is worded for the agent the step runs with (Settings →
  Agents). A todo's **Grill with Claude** and a grill round's **Copy next** do the
  same. Your own key for it stays.
- **A grill suggestion over several lines is kept whole:** only its first
  line was shown, and only that line went back to the agent when you
  accepted it. Notes such as `why:` keep their further lines too.
- **Settings → Agents → Steps** says what kind of model suits each step
  (strong reasoning, strong coding, mid-range, or fast and cheap).
- **The sw skills use fewer tokens:** `check` gives its reviewers files to
  read instead of copying them into the prompt, and writes its report once,
  on the review page, with a short version in chat. `build` runs slow checks
  in the background, looks things up through a sub-agent that answers with
  pointers, and has a fresh one judge whether a finished plan did what was
  decided. Update the skills in Settings → Agents → Connect.
- On the Board, a held **Build** no longer covers the card's last line (its
  agent and age).

## 0.4.1 — 2027-01-01

- **One ticket, one computer:** in a Space with Auto-sync on, a Build first
  takes its ticket for all your computers, and its card says **Building on
  Laptop** on each. **Build anyway** takes it over. With your Git server out
  of reach a Build still starts, and says so. The name is in Settings →
  Agents. An older slate takes no notice, so update each computer.
  A Space inside a bigger repository can't claim, and a Build there says so.
- Typing in a Page while slate changes it (a Build being started from it)
  no longer repeats what was saved meanwhile, or asks about a conflict.
- **A sync no longer loses what you type meanwhile:** text saved in the
  moment a sync changed the files, or committed while it merged, could be
  replaced by the older text. A save now waits for that moment, and a merge
  that can't be finished leaves everything as it was. Other editors don't
  wait for slate, so for them a very small chance is left.
- Deleting a Page that was changed since it was read is refused, so its copy
  in the trash is always the whole text.
- **`start_run` in `slate mcp`:** a step can be sent to an agent on another
  computer: the agent asks slate there where the ticket, the skill and the
  project's repo are, and slate answers once the newest ticket has arrived.
  Nothing in slate sends one yet.
- **An agent no longer writes over your changes:** MCP `write` replaces an
  existing Page only if it still reads as it did when that agent last read
  or wrote it. If you, a sync or another agent changed it since, nothing is
  written and the agent is told what changed and to read it again. The same
  goes for a Page it never read. Edits to one part of a Page work as before.
- **A save survives a power cut:** slate waits until the text is really on the
  disk before it replaces the old one, so a Page holds the old text or the
  new, never half of it or nothing. Your settings, reviews, trash and pasted
  images are kept the same way. On a slow disk the save takes longer, but
  typing, opening another Page and the rest of slate don't wait for it.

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
