# Manual checks

What no test covers: slate's window, and what it asks of the desktop and of
real agents. About 15 minutes per system, before a release or after a change
to `platform.rs`, `agents/terminals.rs`, `agents/apps.rs` or `launcher.rs`.

Installers: Actions → CI → Run workflow, with **Build the installers too**;
they are the run's artifacts for 7 days. They aren't signed, so Windows warns
of an unknown publisher (**More info → Run anyway**) and macOS blocks the
first start (System Settings → Privacy & Security → **Open Anyway**).

Use a spare Space, not your real one. On Linux and Windows `Ctrl` stands for
`⌘`; `?` in slate lists every key as it is there.

## Every system

1. **Start:** slate opens, makes a Space or gets it from a remote, and TODAY
   shows. Start it
   again: the same window comes to the front, no second one.
2. **Write:** make a Page, type, close slate at once (the window, then again
   with Quit), open it: the text is there, to the last word.
   Make a Page titled `Test: a?`: it opens (on Windows its file is
   `Test- a-.md`).
3. **Keys and clipboard:** the Page picker, Settings and the key list open
   with the keys they show. Paste an image into a Page. `SPC c` copies a
   command you can paste elsewhere.
4. **Quick capture:** from another app, press its shortcut; the todo is in
   `todo.md`. Then close slate and run `slate capture` in a terminal: slate
   starts with quick capture open.
5. **`slate` command:** in a new terminal, `slate mcp` waits for input
   (`Ctrl+C` ends it). If `slate` isn't found, add `~/.local/bin` to `PATH`.
6. **Connect:** Settings → Agents → Connect: every row of your agent turns
   green, using **Fix…** where it is offered.
7. **Run in a terminal:** ▶ Build on a small ticket in a scratch repo. The
   terminal opens in that repo with the agent running, the card says it is
   working, then waiting; a notification comes when it needs you, and a click
   on it opens the Page.
8. **Run in the agent's app:** Settings → Agents → open in its own app, and
   Build again: the app opens with the prompt.
9. **Sync:** a Space with a private remote: Sync pushes, and a commit made
   elsewhere is pulled.
   **My server…** with a real server: the fingerprint, then the Space is
   there; on a second computer **Get it from my server…** brings it back.
   Make a project private, sync, and it is gone from the second computer.
   On a Linux box with no desktop: the install line from the README, `slate
   get`, `slate connect`; a new agent session there sees the Space, and what
   it writes arrives here.
   Accept a change to a ticket in REVIEW, wait for its commit, sync both:
   the second computer's REVIEW and Board let it go without a restart.
   **Two computers, one ticket:** with Auto-sync on at both, Build a ticket
   on one: the other's card says **Building on** it after its next sync, and
   Build there is refused even before. **Build anyway** there takes it. With
   the network off, a Build starts after a short wait, with a notice.
10. **Link:** `slate://` from **Copy link**, opened from a browser's address
    bar, opens the Page.
11. **Trash** (a day later): with Settings → Agents → **Clean up sessions
    after** at 1, a done plan's Claude sessions are in the Trash or Recycle
    Bin the next day.
12. **Code review:** `on` in a project's `Code review` column, then Build a
    small ticket: it ends in Awaiting you, its card opens the code in
    REVIEW, and the diff is the ticket's commits. A change of a few hundred
    files opens and scrolls without a pause, and nothing jumps, also while the
    code gets its colours. `SPC g d` puts old and new side by side with the line
    in hand staying where it is; long lines scroll sideways in both halves
    together, and a selection in one takes nothing of the other. Comment on a
    line, then ask Claude to reply on the review's Page: the answer shows
    under the line while the review is open, and a comment you are typing
    meanwhile stays. **Approve** with that comment open lists it; Approve
    anyway moves the card to Done, and a parallel run starts the next ticket.
    On another ticket close the build's terminal, comment, then **Request
    changes**: a terminal resumes that session (with Claude Code and with
    OpenCode; T3 Code's thread gets the message), fixes or answers each comment,
    and the ticket is back in Awaiting you with the new commit in the diff.
    It opens on Since my last review: what the agent fixed is outdated in the
    file's header, comments on lines that moved are beside them, and Whole and
    back stays at the same line. **By commit** lists the ticket's commits, opens
    the one with the line in hand, and shows each comment in the commit that
    changed its line; comment on a line there, and By file has it at the same
    line. It opens that way next time. What check found and build left is
    dimmed at the right lines, and the count under the files opens its report:
    keep one and dismiss one, and only the kept one goes to the agent. Narrow the window to 700 px: every button
    at the top is still there. Reply to one, and send it a second time.
    With the build's terminal still open, the prompt to paste comes up and no
    terminal opens.
    **Hunks**, which it opens in: go over a ticket with `a`, `s`, `c` and `n`
    alone. Each hunk starts at its first changed line, a long one scrolls with
    `j`, and `e` keeps the line in hand on screen. The squares are told apart in
    a dark and a light theme, and with a few hundred the strip scrolls with the
    one in hand in view. `1` and `2` stay at the hunk, also one far down a big
    change or in a folded file.
    **Tour** (`3`), on a ticket whose build wrote one: read it with `j` alone.
    What a step says is beside its changes, above them in a narrow window, and
    each step starts at its top. `1`, `2` and `3` stay at the change. Have a
    real build write one and check that it says why, that **Not in the tour** is
    empty, and after Request changes that only the steps it touched are new.
    **By another model**: pick Claude Code and Haiku in Settings → Agents →
    Steps → Tour, and build a ticket. The build writes `## Notes` and no tour;
    open the review at once: it is in Hunks and says the tour is being written,
    and a comment being typed stays when it comes. `ps` shows one `claude -p`
    with `--tools ""`, its folder empty (`ls /proc/<pid>/cwd` on Linux); quit
    slate meanwhile and it is gone. Read the tour: its reasons are in the ticket
    or the notes. Type a model that doesn't exist: the next review opens in
    Hunks with a toast that says so, and **Write the tour** in Tour works once
    the model is right. Request changes: the builder's session goes on, not the
    writer's.
13. **Hover in a code review**, on each system, with the real language servers
    (no test has them): for Rust, TypeScript, Svelte, Go and Python, install
    the server as Help says, open a code review with such a file and rest the
    mouse on a name: its type shows beside it, in colour, inside the window,
    also inline and side by side and after `é` or an emoji in the line. Select
    text in it; scroll, and it goes. Settings → Agents → Language servers
    lists it as found when slate was started from the desktop, not a terminal.
    Uninstall or rename one: one toast names it, on the first review only.
    While a server runs (`ps`, the Task Manager), close the review, then quit
    with one open: it and what it started (`node`, `cargo`) are gone. Check out
    another commit in the repo and open the review again: hover still works,
    from `.worktrees/review-…` in the repo. Approve with a second window on the
    same review: that folder is gone and the servers with it (on Windows too,
    where a running one would hold it). With End idle sessions after at 1, leave
    a review open two minutes: its servers are gone, and the next hover starts
    them.
14. **Go to definition in a code review**, with the same servers: hold cmd
    (Ctrl on Linux and Windows) and click a name defined in another file: that
    file opens at the line, in the middle and marked, and a long one scrolls
    smoothly. Go on from a name in it, then Back twice: the change is scrolled
    to where it was, with what was folded and a half-written comment as they
    were. Point at a name on the line in hand and press `gd`: the same. A name
    from the standard library, and in TypeScript one from `node_modules`, says
    it is outside the repo's code.

## Updating

Needs two releases, the second newer than the first, both signed
(`docs/releasing.md`). Nothing but a real update proves this, so do it on
each system with the first two releases that can, and after a change to
`update.rs`, `updates.rs` or the workflow. A slate from before updates has to
be installed by hand once.

1. Install the older release. Open two windows on Pages, type in one and
   start a headless run (a grill).
2. Within a few seconds a notice says the newer one is ready; Settings →
   Updates shows it too. **What's new** opens its release page. Nothing is
   installed yet: quit, start again, and it is still the old one.
3. **Restart to update**: it warns about the run. **Restart anyway**: slate
   closes and comes back by itself with both windows; what you typed is
   there; Settings → Updates and `slate --version` say the new version.
4. Settings → Agents → Connect is still green, and a new agent session has
   slate's tools.
5. **Check for updates** now says it is the newest. With the network off it
   says it couldn't look; starting slate offline says nothing.
6. Turn the switch off, start slate again: no notice.

By system:

- **Windows:** keep an agent session open while you update. slate says an
  agent is using it; the installer then closes that `slate mcp`, and the
  session has no slate until it is restarted. The installer must show only
  its progress, and no window may be left asking to close slate.
- **macOS:** slate is replaced where it was, and `~/.local/bin/slate` still
  works. An agent session open meanwhile keeps the old slate. See whether
  macOS blocks the first start or asks for folders again: slate has no
  Apple certificate, so it may. Then write down here what it did.
- **Linux AppImage:** the same file is the new version. Once more with the
  AppImage in a folder you can't write to: it links to the download.
- **Linux `.deb`:** the notice has **Download**, not Restart.
- **A server:** install the older release (`install-server.sh` from that
  release's page, with its tarball in `SLATE_TARBALL`). `slate update --check`
  names the newer one; `slate update` installs it. Go back to the older one,
  delete `~/.cache/slate/.update-looked` and start an agent session: the
  session has slate's tools at once and still the old version; a minute later
  `slate --version` says the new one. With `install_without_app = false`
  nothing changes.

## Linux

- Both packages start: the `.deb`, and the AppImage (`chmod +x` first). After
  the AppImage has started once, `~/.local/bin/slate` links to it.
- On Wayland: bind `slate capture` to a key in the desktop's keyboard
  settings and use it from another app.
- The terminal that opens is your desktop's.

## Windows

- After the first start `%USERPROFILE%\.local\bin` holds `slate` and
  `slate.cmd`.
- No console window flashes up when slate starts, or while it runs git.
- The agent opens in Windows Terminal, or PowerShell without it.
- Step 7's *working* and *waiting* need Claude Code's hooks, which run in Git
  Bash: check them first if the card never changes.
- Uninstall from Settings → Apps: slate is gone, the Space is still there.
