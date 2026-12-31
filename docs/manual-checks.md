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
2. **Write:** make a Page, type, close slate, open it: the text is there.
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
10. **Link:** `slate://` from **Copy link**, opened from a browser's address
    bar, opens the Page.
11. **Trash** (a day later): with Settings → Agents → **Clean up sessions
    after** at 1, a done plan's Claude sessions are in the Trash or Recycle
    Bin the next day.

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
