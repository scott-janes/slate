# REVIEW and history

slate keeps each Space's history in git without you thinking about it.
REVIEW shows what changed outside slate (an agent, another editor, a `git
pull`), so you can keep or undo it a hunk at a time.

## Auto-commit

Once nothing has changed for 60 seconds, slate commits the Pages that
changed: `slate: 3 pages`. An agent's writes through slate are committed
as `slate (claude): …`, and changes from other apps as `slate (outside): …`.
Nothing else you staged is touched, and slate only pushes when you ask, or
with Auto-sync on. Can't wait? **Sync** commits and sends everything now.

A Space that isn't a git repository is never committed: REVIEW offers
**Make it a repository (git init)**.

## REVIEW

The sidebar's **Changed** list holds the Pages changed outside slate this
week. A change that only moves a card (its `status:`, `stage:`, `done:`,
`priority:` and the like) isn't listed. The list is grouped by plan, with
**Other** for Pages in no plan; a plan done more than a week ago drops
out.

A spec or ticket not yet done that changed outside slate (an agent,
another editor, a commit) waits for you here: until you accept its change,
its Board card (and its plan's) says **Review first** and it can't be
built or ticketed. Click **Review first** to open the change
here; on a plan's card, its first pending ticket or spec. A done ticket's
change (the Outcome a build writes; the code was reviewed in the build) is
listed here to read but holds nothing. A project turns this off with `off` in its `Review gate` column
in `_config.md`. The view shows a Page's diff, side by side or inline, against what
you last reviewed. The buttons above it, and a small float by the hunk in
hand, show these keys:

| Key | Does |
|---|---|
| `]c` | the next hunk |
| `ga` | accept it: the Page stays as it is |
| `gr` | revert it: slate writes the old lines back |
| `gm` | on a ticket in review: **Mark done** |

When every hunk is accepted or reverted, REVIEW moves to the next Page. If
the Page changes again later it comes back, diffed against what you
accepted.

### Code reviews

To read the code an agent built before it counts as done, write **on** in the
project's `Code review` column in `_config.md` (add the column if the table
has none). From then on:

1. A build ends in **Awaiting you** instead of Done, and notes which commits
   it made on the ticket (on the plan, if it has no tickets).
2. Its card says **Review TICK-001's code**. Click it, or the row marked
   **Code** under its plan in REVIEW's sidebar.
3. It opens on the first change, one at a time: see
   [One change at a time](#one-change-at-a-time). Or choose **Diff** at the
   top: the files that changed are on the left, their diffs on the right. The
   buttons above step through the files and the changes. Only the lines
   around a change show: **Show 40 unchanged lines** opens a gap, **Whole
   file** the rest. Deleted files and very large diffs start folded. The
   columns button at the top puts the old code beside the new.
   Slide sideways over long lines to read the rest of them.
   **By commit** shows the same change one commit at a time: see
   [One commit at a time](#one-commit-at-a-time).
4. Say what you think of it: see [Comments on the code](#comments-on-the-code).
5. Tick **Viewed** on a file you have read: it folds, and the list
   counts it.
6. Happy with it? **Approve** moves the ticket (or the plan) to Done, so the
   tickets waiting on it can be built. It doesn't merge or push anything.
   **Back** returns to the changed Pages without approving.
7. Want something changed? **Request changes**: see
   [Sending it back](#sending-it-back).

With comments still open, Approve lists them first: click one to go to it, or
choose **Approve anyway**. If the agent has made new commits or there is a new
comment you haven't seen, slate shows you that instead of approving. Dragging
the card to Done still works, and asks nothing.

After a plan's last ticket is approved, the plan stays in Doing and its card
offers **Build**: that builds nothing more, it checks that the plan did what
you decided.

slate reads the commits from the project's repo on this computer. If it
says a commit isn't there, run `git fetch` in the repo and choose **Try
again**. Files not committed are never part of a code review.

### One change at a time

**Diff**, **Hunks** and **Tour** at the top are three ways to look at the same
change, and you can go from one to another at any time: you stay at the same
place, with the same comments and viewed ticks. Hunks fills the view with one change (a
hunk), the code first, then its tests, then the docs. Under it are:

- **Fine**, **Comment**, **Nit** and **Skip**: what you say of it. The next one
  comes at once, or when you save the comment.
- **Undo**: takes back your last Fine or Skip and returns to that change. A
  saved comment stays.
- **More lines** around it, and **Show in Diff**, which shows it in its file.

Each button shows its key, so you can go through a ticket without the mouse.
The strip above has a square for each change: ✓ is fine, **–** skipped, **c** has
a comment of yours, and a dot means it has open comments. Click one to go to
it.

After the last one, or with **Summary**, you see what you skipped, with a way
back to it, and your comments. End the review there with **Approve** or
**Request changes**.

Fine and skip are only for you, in this window: they are not written down,
don't tick files as viewed, and start again when the agent makes a new commit.
They hold for **By commit** and after a round too, where it is the same change at
the same lines.

Settings → Agents → **Code review** has what reviews open in: Hunks, Diff, Tour,
or the last one you used.

### The tour

When you don't know the code, or the change is big, let the agent that built it
explain. **Tour** shows its steps one at a time, in the order to read them:
why the change is so and what it does on the left, the lines it is about on the
right. **Next** and **Previous** go from step to step, and a number at the top
goes to one. Click a line, or take it with the arrows, and
**Comment** on it as anywhere else.

- **Unsure** marks what the agent had doubts about: look there first.
- **Not in the tour**, after the last step, has the changes no step is about.
  Then comes the same summary as in Hunks, to end the review.
- Lines that changed since the step was written are named under it. After a
  round the agent rewrites only the steps it changed, and those with nothing
  new for you are passed over; their number still opens them.
- The tour is about the whole change, so it has no **By commit**.

Hunks follows the order of the tour too, with the step's name over each change.
What you went past in the tour counts there as looked at (**t**), not as fine.

What a tour says is the agent's word, not a check: read the code beside it.

A change of more than 300 lines, added and removed together in what is shown,
opens in Tour. With no tour, it opens in Hunks and says so. Settings → Agents →
**Code review** has that number, a switch for it, and **Build writes the tour**:
turn that off and builds no longer write one.

**Another model can write it**, which spares the one that builds: a fast, cheap
one will do. Settings → Agents → **Steps** → **Tour** is the agent that built
the change until you pick Claude Code and a model there. Then:

- The build leaves short notes on why it did what it did, and slate has the
  model write the tour when the build is done. The change's code, its ticket and
  the notes are sent to that model's provider.
- It runs without any tools: it can read nothing else and change nothing. slate
  takes only a tour of this change from it, and writes that on the review's Page.
- You can open the review meanwhile, in Hunks. The tour is there when it is
  ready; **Tour** then has it.
- When it doesn't work, the review opens in Hunks and says why. **Write the
  tour**, in Tour, tries again. It is also how to get one for a change that
  wasn't built by slate on this computer: those aren't written by themselves.

### What a name is

Rest the mouse on a name in the new code to see its type and its docs. The
mouse can go into the box to scroll it or select text.

To see where it is defined, choose **Go to definition** in the box, or click
the name with ⌘ held down. Its file opens at the line, to read only, as it is at
the change's last commit. Names in it work the same way. **Back** returns to
where you were in the change, one file at a time. What is defined outside the
repo's own code (the standard library, a package) isn't opened.

slate asks the file's **language server**, a program editors use too. It
starts the ones a change needs when you open the review and stops them when
you close it. It never installs one:

| Files | Install |
|---|---|
| Rust | `rustup component add rust-analyzer` |
| TypeScript, JavaScript | `npm install -g typescript-language-server typescript` |
| Svelte | `npm install -g svelte-language-server` |
| Go | `go install golang.org/x/tools/gopls@latest` |
| Python | `npm install -g pyright` |

Settings → Agents → **Code review** lists these **Language servers** and which are
found, and is where to set another command for one or switch it off.

- It needs the code on disk at the change's last commit: the ticket's own
  worktree, or the project's repo folder. If neither is, slate makes a git
  worktree for it, `.worktrees/review-a1b2c3d` in the repo, and removes it
  when you approve, unless it has uncommitted changes. If it can't make one, the
  top says **No checkout at a1b2c3d: no hover**, and there are no definitions
  either.
- Just after opening, a server is still reading the repo, and a name may show
  nothing yet. Try it again a little later.
- Old lines never show anything. In **By commit**, nor do files that a later
  commit changed again.
- A server reads the repo and its settings, and may start the language's own
  tools there (Cargo, Go). slate switches off what would run the repo's code
  where the server has a switch for it: build scripts and macros in Rust,
  `svelte.config.js` in Svelte. If you don't trust a repo that far, switch its
  server off.

### Comments on the code

- **On a line:** the **+** that shows beside it under the mouse. Removed lines
  work too.
- **On a file:** **Comment** in the file's header.
- **On all of it:** **Comment** at the top.

**Nit** in the box marks a small thing the agent may leave. It writes `NBD:`
("no big deal") at the start, which you can type yourself too. Nits never hold
up Approve.

**Cancel** closes the box, and what you typed is kept for when you open it
again. All of this has keys too: see
[Reference: keys](12-reference-keys.md).

Comments show under their line, with who wrote each. **Reply** answers one
and **Resolve** folds it away; the number beside a file is how many of its
comments are open, coloured when one of them isn't a nit. A comment on a line
that isn't in the change any more is in the file's header, with the line as it
was.

Your comments are on a Page in the plan's `reviews` folder, named like
`2026-01-16-tick-003-code.md`. Claude can read and answer them there, and its
answers show in the code review as they come. The Page is never a card, and
REVIEW doesn't list it with the changed Pages.

### What check found

Before it hands you the code, the agent reviews it itself with `/sw:check`. What
that found and the agent didn't fix is here too, as dimmed comments marked
**check**: **hard** for a broken rule or requirement, **soft** for a matter of
taste.

- **Keep** makes one your own comment, so Request changes sends it. Replying
  to it does too.
- **Dismiss** resolves it.

Until you choose, a finding is only there to read: it doesn't hold up Approve,
isn't sent, and isn't in the numbers beside the files.

Under the files is what check found in all, as in **check: 0 hard, 2 soft**: click
it for the whole report. **2 to decide** beside it goes to the next finding.

### One commit at a time

**By file** and **By commit** at the top are two ways to read the same change.
By commit lists what the agent committed, oldest first: click one to see its
files, or step on with the same buttons, which open the next. An agent often
makes one commit for each thing it was asked. slate remembers which way you
read, for the next code review.

You comment in the same way, and a comment shows in both: by commit it is in
the commit that changed its line, and the number on a closed commit is how many
of its comments are open. One on a line that no commit changed is above the
commits. If a later commit changed the line again, your comment is
**outdated** by file, and still beside its line by commit.

Viewed ticks are only in By file, and a merge shows no files of its own.

### Sending it back

**Request changes** sends your open comments, nits too, to the agent session
that built the ticket. Add a note on the whole change if you like, then
**Send**. The ticket goes back to Doing, and a terminal opens with that session
in the folder it worked in (a T3 Code thread gets a message instead).

The agent takes the comments one by one:

- what it agrees with it fixes, commits and ticks: **fixed in** and the commit;
- a question, or something it disagrees with, it answers and leaves open. That
  one waits for you: **Reply** to send it next time, or **Resolve** it;
- a nit it fixes only when that is small, else it says why it skipped it.

Then the ticket is back in Awaiting you, with the new commits in its code
review: see [The next round](#the-next-round).

If that session is still open, slate doesn't start a second one. Your comments
are saved, and it shows the prompt with **Copy prompt**: paste it into that
session, or into a new one if you closed it. Until you do, no agent is on the
ticket. Missed it? **Copy for agent** on the ticket does the same.

slate doesn't send while another ticket of the plan is building in the same
folder, or when the agent has made new commits you haven't seen. In a Space
with **Auto-sync** on, it first claims the ticket for this computer, as a Build
does, so it isn't sent when another computer is on it already: see
[One ticket, several computers](08-running-agents.md#one-ticket-several-computers).

### The next round

Once the agent hands the ticket back, its code review opens on **Since my last
review**: only what changed after you sent it. **Whole** beside it shows
everything the ticket changed, and you can go back and forth. You stay at the
same file and line, and Approve is always about all of it.

Your comments come along:

- a line that only moved keeps its comment, at its new place;
- a comment whose line was changed or removed is **outdated**: it is in the
  file's header, with the line as it was when you wrote it;
- on a file that hasn't changed since your last review, it is above the files,
  until you choose **Whole**;
- resolved ones are one line together, with **Show**.

A file you ticked **Viewed** is unticked when it has changed since. Answer what
the agent left open with **Reply**, then **Request changes** again sends it, as
many rounds as you need.

After a rebase, Since my last review also holds what came in with that. If the
commit you last reviewed isn't in the repo on this computer, slate says so and
shows the whole change.

### On more than one computer

In a Space that syncs, what you review on one computer is reviewed on the
others after their next sync, their Board cards included, and what waits on
one waits on all, a new computer too. If the Page changes again, only what is
new since the review waits, on every computer. A Page you have reviewed only
in part stays so on this computer until you finish it.

slate keeps this in hidden files in the Space (`.slate/reviewed/`, in each
project's folder), a file for each computer, and commits them as `slate:
reviewed 3 pages`, apart from your Pages and not shown in History.

- **Update slate on each computer.** An older one ignores the files and goes
  by its own reviews. The reviews made before the update are shared from the
  computer the Space began on; a computer that got it from a server or
  another remote keeps its older ones to itself.
- Until the computer the Space began on has updated and synced, a Space
  brought to a computer starts with nothing to review: what it held when it
  came counts as reviewed. After that, what is still unreviewed shows there
  too.
- With auto-commit off for a Space, the files wait for you to commit them, as
  your Pages do: until you do, and push, reviews stay on this computer.
- A Space that is a folder of a bigger repository is never merged by slate:
  if you review on two computers between syncs, pull with git yourself.
- A private project's reviews stay on this computer with it.

## History

Under the diff, **History** lists the Page's commits: who made each (you,
the agent or someone else), its subject and its age. Click one to see what it
changed; **Restore** puts the Page back to it as a new commit, so nothing
is lost.

`SPC g g` opens the whole Space's log, with **Push** and **Sync** when
there is a remote.

## Sync

**Sync** (in the History list, or the status bar's branch menu; its key is
in Reference: keys) syncs the Space with its remote: it commits what isn't
yet, without waiting for auto-commit (or when that is off), takes in what
other computers changed, and pushes the branch. That is every changed Page
and the images in `assets/` folders; other files are yours to commit. Changes made here and
elsewhere are put together when they are in different places. When the same
lines changed, slate names the Page and touches nothing: run `git merge` in
the Space's folder, keep what you want, commit, and sync again. The status
bar shows ↑ahead / ↓behind once the branch tracks an upstream.
**Push** in the History list commits the same and only pushes.

### Your own server

With a server or NAS that has Docker, slate sets everything up. In Settings →
Spaces → Sync, choose **My server…**, then type its address and the username
and password you log in there with (no password: your SSH key is used). Check
the fingerprint, and slate starts a private git server (Forgejo) there,
uploads everything in the Space but what `.gitignore` leaves out, and turns
Auto-sync on. The password is used once and never saved: this computer gets a
key of its own, good for that Space only.

- **On another computer**, slate's first screen has **Get it from my
  server…**: the same login, and what the Space is called there. Made an
  empty Space already? **My server…** in Settings, as above, fills it with
  the server's notes of the same name. The `ssh://…` link works too: slate
  asks for the login, as the server only lets in computers it gave a key.
- **Port 2222** on the server must be open to your computers (slate takes the
  next free one if it's in use, and says so if it can't get through).
- **"Isn't allowed to use Docker"**: on the server, run `sudo usermod -aG
  docker <you>`, then try again.
- **Forgejo's web page** is on the server's port 3000, open to your network
  only if you ticked that. Its login: `docker exec slate-forgejo cat
  /data/gitea/slate/web-login`, on the server.
- **Back it up**: your notes there are in the Docker volume `slate-forgejo`.
  Every synced computer has them all too, history included.

### A server your agents run on

Agents started on another machine (over SSH, or by T3 Code there) use the
slate on that machine. On a Linux server with no desktop, install the slate
with no app, then bring your Space there:

```sh
curl -fsSL https://github.com/scott-janes/slate/releases/latest/download/install-server.sh | sh
slate get chalk
slate connect
```

- `slate get <space>` takes it from slate's Forgejo on that same machine. If
  that is another one, add `--from <its address>` (and `--user <name>`): it
  asks for the login, once. `--from <git URL>` takes any git remote, and
  `--to <folder>` puts it somewhere else than your home folder.
- `slate connect` adds slate's MCP server and the sw skills to the Claude
  Code, T3 Code and OpenCode it finds. Start new agent sessions after it.
- The Space syncs in the background while an agent uses slate there. With no
  network, agents carry on with the copy they have.
- To sync now, in a terminal there: `slate pull` takes in what your other
  computers sent, and `slate push` commits everything, takes in theirs and
  sends it all. Both take a Space's name; with none, it is the default Space.
  What an agent there wrote through slate in the last hour is committed as its
  own, anything else as changed outside slate.
- It keeps itself up to date: once a day, when an agent session starts, it
  looks for a new slate in the background and installs it for the next
  session. `slate update` does it now, `slate update --check` only looks. To
  turn it off, put `install_without_app = false` under `[updates]` in
  `~/.config/slate/config.toml`.
- Semantic search isn't in this slate; full-text search is.

### Any git remote

The remote is set in Settings → Spaces → Sync: the URL, Test, Set,
Sync now, and Clone a Space from a remote. On a new computer, slate's first
screen can clone your Space too: **Get it from a remote…**.

slate signs in as your own git does, and never asks for a password itself.
For an `https://` remote, git's credential helper asks once (Git for Windows
has one that opens your browser) and remembers. For `ssh://` you need a key.
If slate can't sign in, run `git ls-remote <url>` in a terminal once.

**Auto-sync** (Settings → Spaces → Sync, one switch per Space, off until
you turn it on) syncs that Space after slate commits in it, at start, and
every five minutes. It pushes the whole
branch: in a Space that is a folder of a code repository, that means the
code commits too, so leave it off there unless you want that. Offline, it
waits quietly for the next turn.

### Private projects

Settings → Spaces → **Private projects** keeps a project (a folder in
`projects/`) on this computer: nothing in it is synced from then on, and the
sidebar shows a lock on it. Its history, REVIEW and restore work as before,
from a history of its own.

- **Synced before?** slate says so first: your other computers' copies go at
  their next sync, and what was synced stays in the server's history.
- **Not backed up**: with one copy, use this computer's own backups.
- **Mentions still sync**: its row in `_config.md`, links from other Pages,
  and plans outside its folder.
- It isn't encrypted, and agents on this computer can read it.

## In the editor

WRITE's gutter marks lines that differ from the last commit. On a line
the agent wrote, a dim `Claude, 14m ago` follows the cursor.
