# Reviewed Pages

Part of [the Space format](index.md).

What you have reviewed is part of the Space, so that a change reviewed on
one computer is reviewed on all of them. It is in hidden files, which are
not Pages: slate shows them nowhere, and no tool reads or writes them.

## Where the lists are

Each project has a folder `projects/<name>/.slate/reviewed/`; Pages in no
project use `.slate/reviewed/` at the Space's root. A folder holds **one file
for each computer**, named by that computer's id, so two computers never write
the same file and a sync has nothing to put together in it.

- The id is random letters and digits. A computer makes one for each Space,
  the first time it lists a review, and keeps it outside the Space
  ([What slate keeps outside a Space](compatibility.md#what-slate-keeps-outside-a-space)).
  It is never the computer's name or its user's.
- A computer writes only its own files.
- A private project's list is in its folder, so in the project's own
  repository: it stays on this computer.
- Only a Space whose repository has a remote has lists. slate commits them
  apart from Pages, as your change: `slate: reviewed 3 pages`.

## A list

Plain text. The first line is `slate-reviewed 1`, the format's name and
version; a list whose first line is anything else is left alone. Then a line
for each Page whose review is finished (every change in it accepted or
reverted), sorted by path:

`<blob> <seen> <time> <path>`

- `blob`: git's id of the text reviewed (after a revert, the text it was put
  back to), its lines ending in LF whatever they end in on disk: what
  `git hash-object --stdin` says.
- `seen`: the commit checked out when it was reviewed, in the repository the
  Page is in; `-` when it isn't known.
- `time`: when, in seconds since the Unix epoch.
- `path`: the Page, from the folder that holds `.slate`. It goes to the end
  of the line, spaces and all.

A Page that is gone is dropped the next time its list is written. A line that
doesn't read like this is skipped.

At the Space's root, the first line may end in ` complete`: a Page this
computer hasn't listed wasn't reviewed on it. That is so where the Space
began, and on a computer that follows a list that is complete already. One the
Space was brought to (a clone) before there was such a list isn't complete: it
took what the Space held then as reviewed, which nobody may have.

#### Example: reviewed-list

Page: `projects/app/notes.md`, reading `# Notes`, an empty line and `One.`

Input:

```text
slate-reviewed 1
7f9d2c0f3f7a4b1c0d8e6a5b4c3d2e1f0a9b8c7d - 1767225600 my plan.md
5ab29cf0680c6f2b892639efe8caa091d099a291 - 1767225600 notes.md
```

Reads as:

```yaml
reviewed:
  - { path: projects/app/my plan.md, seen: null, time: 1767225600 }
  - { path: projects/app/notes.md, seen: null, time: 1767225600 }
```

## What is still to review

- For each Page, the newest review of all the computers' counts, this
  computer's own notes included. A line whose `blob` or `seen` commit isn't in
  the repository (not synced yet, never committed) is ignored: the Page is
  shown rather than not.
- A reviewed Page is to review again when its text differs from the one
  reviewed, by more than status bookkeeping, **and** something outside slate
  changed it that the reviewer didn't have: a commit not reachable from
  `seen` (whatever its date: a sync brings old commits late), or a change not
  committed yet. With `seen` unknown, a commit later than `time`. Your own
  later edits don't bring a Page back.
- While no computer's list is `complete`, a computer the Space was brought to
  has nothing to review of what it held then. Once one is, every computer, a
  new one too, shows what none of them has reviewed.
