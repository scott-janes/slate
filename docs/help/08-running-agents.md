# Running agents

slate can run Claude Code, OpenCode or T3 Code for you. It is another way to do
the same work: the command it runs is the one Copy for agent copies.

## Run the next step

- **Run ▸ \<next step\>** in a Page's header ("Grill with Claude", "Build
  TICK-021") runs it with your default agent: `SPC a a` or `⌘↩`. Its **▾**
  has Run with Claude Code, Run with OpenCode, Run with T3 Code, Copy for agent and Open in
  terminal. `SPC a s` asks which agent first.
- **▶** buttons on Board cards and TODAY's rows run their next step. On
  the Board, `SPC a a` and `⌘↩` run the selected card's.
- A grill round with open questions has no Run: answer it instead.

| Step | Runs |
|---|---|
| grill, spec, tickets, check | in the background: the Agent panel shows it |
| build, pickup | in a terminal, or the agent's own app: Settings → Agents says which |

That's your default agent — **▾** or **Run with options…** picks another
for one run, and Settings → Agents sets the agent and model each step
runs with for good. With T3 Code every step runs in the background (it
has no terminal), a worktree build too: approvals happen in the T3 Code
app, where the thread shows too (**Open in T3 Code** in the Agent panel
goes there, and the panel says when T3 Code is waiting on you), and
**Stop** in slate only stops waiting — the turn keeps going there (T3
Code's CLI can't stop one), so slate says so and gives the **Open in T3
Code** link to stop it in T3 Code. A
worktree build adds its worktree to T3 Code as a project of its own, so
its thread works in the worktree; T3 Code keeps that project, and its
threads, after slate removes the merged worktree.

## A terminal or the app

Settings → Agents → **Claude Code opens in** (and **OpenCode opens in**)
chooses where builds and **Open in terminal** go: a terminal, or the
agent's desktop app. In the app:

- a run opens a new session in the right folder with the prompt typed in.
  You press Enter to send it, and choose the model there;
- the app makes that session, so slate doesn't list it, resume it or show
  that it is working. The ticket's status still moves as the agent writes it;
- a session from the Agent panel opens there by its id, and goes on in the
  app. For Claude that needs Claude Code 2.1.285 or later, signed in with a
  subscription.

Grills, specs and tickets still run in the Agent panel with Claude Code.

## Where it runs

A run starts in the project's repo, from `_config.md`. When a plan has no
project, or its project has no repo yet, slate asks first: pick a project
(or type a name for **New project**), then give the repo's folder:
**Browse…** picks it, or type it (`~/` is your home). slate
writes `project:` on the plan and the row in `_config.md`, then runs. A
plan never runs in your notes folder.

Settings → Agents lists every project with its repo: **Browse…** sets one
(it must be a git repository outside your notes), **Clear** empties it.
In a synced Space the list goes to your other computers. Where a project's
repo is somewhere else on this one, Browse… to it: that is remembered here
only (**this computer**). A project can also just be **not on this computer**;
slate asks where it is only if you run an agent on it.
OpenCode's and T3 Code's settings show once their CLI is installed, or one of their settings is set (Claude Code always shows).

## Questions in the Agent panel

Nobody can reply to a background run, so slate tells the skill it runs in
the Agent panel. The skill then asks its questions as a round in slate
(Board → Awaiting you, see [Grill rounds](05-grill-rounds.md)) and waits.
Answer them there and it carries on. If the run ended first, **Send
answers** starts it again in the same session. A terminal run asks you in
the terminal as usual.

## One session per plan

A plan keeps one agent session, so later runs remember the grill so far.
A Page outside a plan, such as an Inbox item, keeps its own.
It ends after the idle time in Settings → Agents (30 minutes) or when slate
quits; the next run resumes it.

A Page with runs shows a chip in its header, such as **Claude · 3 runs ·
12m ago**: a Page in a plan shows its plan's, any other Page its own.
Click it for the **Sessions**: each session's runs, **Resume here**,
**Open in terminal** (**Open in T3 Code** for a T3 Code session, whose
run goes on), **Make current**, **Forget** and **View
conversation** (what Claude said, read from Claude Code's own files, each
tool call with what it touched, as the Agent panel shows it).

Once a plan has been Done for more than 7 days, slate cleans up after it
(once a day): its Claude sessions, and its tickets', go to the system's Trash or
Recycle Bin (restore them from there), its OpenCode sessions are removed (T3 Code's threads
stay in T3 Code: its CLI can't delete one), and slate's run logs
for it are deleted. Its Pages are never touched. One toast says what
went. What can't go (`opencode` isn't there, say) is a toast, and slate
tries again the next day. A plan with a run under way waits, a session
another plan or Page still uses stays, and a plan with no `done:` date is
never cleaned up. Settings
→ Agents → **Clean up sessions after** sets the days; 0 never cleans up.

## The Agent panel

`SPC a p` shows what the agent is doing: its text, the tools it calls and
the result, and the plan's earlier runs with the Pages each one touched.
The agent's log (its stderr) stays out of it; when a run fails, its last
log lines show there, so you can see why.
**Stop** (`<c-c>`) ends the run but keeps the session; **New session**
starts the next run fresh.

While an agent works on a plan or ticket, its card, its row in an expanded
plan card and the open Page say e.g. **Claude · working** (the agent's
name). Once its turn ends they say **Claude · waiting** (the session is
open, waiting for you), and
when the session closes the badge goes. The session chip on the Page's
header says the same in place of when it last ran. This works for
terminal builds (the sw plugin's hooks tell slate: after updating slate,
Settings → Agents → Connect → **sw skills available** → **Reinstall**, then
restart Claude sessions) and background runs alike, for sessions
slate started.

## One ticket at a time

A ticket is **in progress** while it is in Doing or its agent is working or
waiting on it. Meanwhile nothing else of its plan starts in the same
checkout: the plan card, the other tickets' rows and the Run button show
a greyed **Build** instead, and hovering says why: "waits for TICK-004
(building)" for a ticket that depends on it, "TICK-004 is building in
this checkout" for the rest. Running it by key says the same and starts
nothing. A ticket left in Doing with no session heard (a build that
stopped) offers **Build anyway** in its card's menu and in the Run
button's **▾**.

A ticket that is ready (nothing it waits for is open) can build beside
the one in progress: its row offers **Build in a worktree**, and so does
the Run button's **▾** on its Page. slate makes it a git worktree of its
own, `.worktrees/<plan>-TICK-NNN` inside the repo (hidden from git
status), on the ticket's branch, and opens a terminal there titled with
the ticket's id, in a session of its own. Building it there again (while it
is still To do) reuses the worktree and resumes that session.

A worktree goes, with its branch, once its branch is merged into the base
and its ticket is Done: on trunk right after build fast-forwards it; on
stacked once your pull request is merged and your local base has it
(slate looks at start, once a day, and when a ticket goes to Done). A
squash-merged branch never shows as merged, so its worktree stays. A
worktree with uncommitted changes is never removed: a toast names it, so
you can commit or clear it. Files git ignores (a local `.env`, build
output) go with the worktree.

With no such signal (OpenCode, which has no hooks, or an agent you started
yourself) the badge says who wrote the Page through slate and when:
**Claude · edited 2m ago**, fading a few minutes after the last write. The
name is the agent slate started (`claude`, `opencode` or t3); for an agent you
started yourself it's the name the agent gives (Claude Code shows as
`claude`), and `unknown-agent` when it gives none.

## One ticket, several computers

In a Space with **Auto-sync** on, a Build first claims its ticket for all
your computers. The card moves to Doing and says **Building on Laptop**
everywhere, and the others offer no Build for it. Two started at the same
moment: one builds, and the other says where.

- **Build anyway** in the card's menu takes the ticket from the other
  computer, for one you turned off or a build that stopped. It doesn't stop
  an agent still working there.
- **Your Git server can't be reached:** the Build starts all the same, after
  at most about 15 seconds, and a notice says the other computers don't know.
- **The agent doesn't start:** the ticket goes back to where it was.

The name is your system's for the computer; **This computer's name** in
Settings → Agents changes it. Give each computer its own. A Space that
doesn't sync by itself, and a private project, claim nothing. One that is a
folder of a bigger repository, or on a computer with git older than 2.38,
can't: its Builds start with the same notice. Update slate on every computer: an older one takes no notice of a claim.

## Running a plan's tickets in parallel

On a plan with two or more ready tickets, the Run button says what it
will do: **Run 3 in parallel**. Clicking it starts every ready ticket at
once, up to **Max at once** (3), each as Build in a worktree: its own
worktree, terminal and session. As each ticket reaches Done, slate
starts the tickets it unblocked (a toast names each), until every
ticket of the plan is Done. A ticket in Awaiting you or Blocked unblocks
nothing and keeps its slot, also one waiting for its
[code review](09-review-and-history.md#code-reviews): approve it and the
run goes on, or [send it back](09-review-and-history.md#sending-it-back) to
the session that built it. On the Board, the plan card's ▶ starts the
same run.

With one ready ticket and more after it, Run says **Run 4 in order**: it
builds that ticket and the ones waiting on it one after another in
blocker order (not while another ticket is in Doing), in
the repo itself (no worktrees), each in a new terminal titled with its
id. The next starts when the last reaches Done. The run stops with a
toast as soon as a ticket goes to Blocked or Awaiting you, or when the
next one waits on a ticket outside the run ("Run stopped: TICK-003 waits
on TICK-005"); Run again picks up from there. With code reviews on, that
is after each ticket: approve it, then Run. Each ticket gets a new session. With a single ticket left,
Run builds it as before.

A run lives while slate is open: after a restart, Run again picks up from
the Board.

Settings → Agents → **Run mode**: **Auto** (parallel or in order, as above) or **One ticket**
(Run always builds the next ticket, in the main checkout and the plan's
session); **Max at once**: how many of a plan's tickets build at the same
time; **In-order session**: whether an in-order run gives each ticket a
new session (the default) or uses the plan's one.

### Run with options…

For one run done differently, **Run with options…** (the Run
button's ▾ on a plan, or WRITE's ⋯) opens a dialog where each option
starts at the plan's best:

- **Tickets**: tick the ones to build (**All**, or **Ready now**). A
  ticket waiting on another starts once that one is Done; one in Blocked
  or Awaiting you can't be picked.
- **Run**: **In parallel** (each ticket in its own worktree) or **One
  after another** (in this checkout, stopping at one Blocked or Awaiting
  you).
- **Max at once** (parallel only), **Agent** (Claude Code, OpenCode or T3 Code) and
  **Session**: **New per ticket**, or **The plan's** one session reused
  for each ticket in turn (one after another only).

`Enter` runs it, `Esc` cancels. A run slate can't start says why in a
toast, and the dialog stays open to change it.

## Permissions

slate never skips the agent's permission checks. A background Claude run
may use slate's tools and read and search files, and anything else (a
shell command too) is refused; the skills know not to try. A terminal run
asks you as usual. A T3 Code run keeps T3 Code's own permission mode:
slate can't limit its tools, so a build there can use the shell, and
approvals come up in the T3 Code app. The exact commands are in Settings →
Agents ([Reference: settings and files](13-reference-settings-and-files.md)).
