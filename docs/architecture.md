# Architecture

Where each part of slate lives and what it owns, in more detail than
AGENTS.md's module map. Module doc comments say more; the format of a Space
is `space-format/` (start at its `index.md`).

## core/ (slate-core)

- `board.rs` is what BOARD and TODAY read: a Space's line-Card Board
  (`board`: columns, filters, Done windows, Recently modified by file mtime,
  facets) and the Board the app shows (`page_board`: Page cards in the Agent
  view, todos in Personal, both in All), its plans (folders holding a
  `plan.md`, anywhere; `plans_on_board` says which are still on the Board
  for a Done window), `Spaces::today` across Spaces (agent Cards only),
  recent Pages, and `add_card`; the Board has three views (`BoardView`:
  Agent, Personal, All) and a `todo` column.
- `page_cards.rs` is Page cards (the agent Board's one card per Page: plans,
  specs, tickets, grill rounds, any Page with a `status:`): `PageCard::read`
  (column from `status:`, else an old `state:` through `status.rs`, else To
  do; its `stage:`; title, kind, progress),
  `Space::page_cards`, the Board rule (`board_cards(today, rolled_up)` /
  `linked_page_cards`: tickets, grill rounds and specs linked to their plan
  by `plan:` else folder, grill rounds titled `Grill: <plan> #n`, a plan's
  tickets counted in `tickets` (`Rollup`, from `rollup.rs`: grouped Doing, Awaiting you, Next, Blocked, Done, each ticket's open `blocked_by` and wave), `rolled_up` tickets left off the
  Board, Done while `done:` is this week (since Monday); `page_board` and `Spaces::today`
  read it; `page_board_guarded` adds the in-progress guard from
  `in_progress.rs`: a ticket is in progress while Doing or its agent is
  working or waiting (`activity.rs`), and meanwhile the plan's other open
  tickets wait for it (depending on it) or find the checkout busy; one
  claimed by another computer (`claim.rs`) says which (`on`); a
  guarded card loses its `run` and carries `guard`, with its reason,
  and so do a plan card's ticket rows and `NextStep`), each Awaiting you card's `action` (`ActionKind`: answer,
  approve, review, code-review, open, from type and stage, with its label; `code_review.rs` gives the code-review one), `approve_spec`
  (`status: todo`, `stage: ready`), `set_page` (moves one in its
  frontmatter `status:`, an old `state:` line rewritten first; `done:` on Done;
  `priority:`; a grill round refused) and `add_page_card` (the Board's `a`),
  and `BoardCard` (a Page card or a line Card, as a Board column holds them;
  a Page card serialises with a line Card's fields plus `page`). Line Cards
  are untouched: MCP `tasks`, `set_task`, Today and todos still read them.
- `status.rs` is the one status field: `status:` (the column words) and
  `stage:` (the lifecycle), the old `state:` table (`from_state`) used to
  read old Pages (`read`, `label`) and to rewrite them (`migrate`,
  `Space::migrate_status`, the `slate migrate-status` CLI, which commits
  `slate: migrate status`).
- `lifecycle.rs` is a Page's type and stage as WRITE's header pills set
  them: `PAGE_TYPES` (plan, spec, ticket, note), `stages_of` (a plan's
  draft/grilling/grilled/specced, a spec's draft/ready) and
  `Space::set_type` / `Space::set_stage`, each writing only its line.
- `todos.rs` is personal todos: a Space's root `todo.md` (every task on it
  is a Card, `todo` without a status, grouped by heading) plus `status:
  todo` Cards anywhere (`Card::personal`); `Space::todos`/`Spaces::todos`
  (today's, upcoming by `[due: …]`, done today), `push_to_tomorrow`,
  `add_todo` (the call quick capture makes), `delete_todo` (only its line)
  and `make_plan` (an Inbox Plan from a todo; the todo ticked, its text a
  link; the plan removed again if the todo can't be written).
- `plans.rs` is the BOARD sidebar's writes: `add_ticket`, `add_grill_round`
  (from their templates) and `cycle_state` (a plan's or ticket's next `status:`; see
  "Plans" in the format doc). What an agent makes in one call is beside it:
  `plans/tickets.rs` (`create_tickets`: all checked first, the tickets taken
  back if a later write fails) and `plans/rounds.rs` (`create_grill_round`).
- `cards.rs` has `CardStatus` (the four statuses, kebab-case on the wire;
  `Card.status` stays a String so any status written is kept) and `CardEdit`
  (deserialised straight from the UI).
- `watcher.rs` watches a Space (debounced, own writes marked via
  `Watcher::wrote`, own deletes and moves via `Watcher::removed`); its
  timing is a `Timing` (tests use `ManualTiming`).
- `wiki.rs` parses `[[wiki links]]` and holds a Space's `LinksGraph`
  (backlinks from wiki links and relative `.md` links, kept current with
  `update` from watcher batches); `link_targets` is the one link-resolution
  rule, tested on the format doc's `link-targets` example, which the UI's
  `lib/links.ts` is tested on too. Each backlink carries the linking
  Page's title.
- `mentions.rs` is unlinked mentions: `Space::unlinked_mentions` asks the
  search index for the Page's title as a phrase, then holds each candidate
  to the mention rule (word boundaries, outside links, code and
  frontmatter); `Space::link_mention` ("link it") rewrites one, refusing a
  line that has moved on. The app runs it through `SpaceSearch` and
  `WindowSpace::link_mention`.
- `pins.rs` is Harpoon pins (up to four Pages per Space in `pins.toml`
  beside the config, never in the Space or cache): they take a `&Space` and
  a Page address the core parses (it must be a Page of that Space);
  `SpacesConfig::move_page` moves a Page and its pin, `trash_page` unpins,
  and a pin whose Page went outside slate isn't listed.
- `templates.rs` also has `create_template` ("New template").
- `links.rs` is `slate://` links, Page UIDs (`ensure_uid`, what Copy link
  calls) and `locate` (path with or without `.md`, UID, or link; a
  UID-shaped name no Page has is the Page of that name, there or not: the
  format doc's `page-address` example).
- `claude.rs` is a Page's next step: `Space::for_claude` maps a Page's `type:`
  (and a plan's state) to `/sw:<command> "<absolute path>"`, Inbox Pages to
  `triage` (a grilled plan builds on the build skill's fast path: `##
  Ticket`, no spec, no tickets; a ready plan builds; a moved or done plan is
  an error saying nothing is left to do). Runs use the path. Copy for agent
  (`WindowSpace::copy_for_agent`) gives the same step, or one it is asked
  for, with the Page's `slate://` link (adding the `uid:`), worded for the
  agent the step runs with (`agents::prompt_with`).
- `settings.rs`'s `Keys` holds the leader bindings and the global
  `shortcuts` (`GlobalAction`); `Keys::validate` refuses clashes, prefix
  clashes and `RESERVED_SHORTCUTS` (slate's own, the grill's and picker's
  ctrl keys, the system's), on load and on save (`validate_on(os)`: off
  macOS `cmd` is the Ctrl key, so saving also refuses `cmd+j` there;
  loading doesn't, so a Mac's config opens). `LeaderAction` holds each
  action's name, label and default keys, `LEADER_GROUPS` the which-key group
  names: a new leader action is a variant there plus its handler in
  `lib/app/leaderHandlers.ts`.
- `assets.rs` is images beside a Page ("Images" in the format doc):
  `save_image` (pasted or dropped bytes to `assets/<page-slug>-<n>.<ext>` in
  the Page's folder, `create_new` so a file is never replaced, the folder
  held inside the Space), `page_images` (a Page's `![…](…)` links to files
  inside the Space, what MCP `read` lists) and `read_image` (one of them for
  the preview, image kinds only). `Spaces::today` carries each Space's Page
  cards in Awaiting you (`pages`) beside its line Cards, a grill round's
  line Card left out when its Page card is there.
- `filing.rs` is No project and Move to project: `Space::unfiled` (the Inbox's Pages,
  not `cards.md`; a plan folder as its `plan.md`), `Space::projects`
  (folders under `projects/`, with plan counts) and
  `SpacesConfig::file_plan` (moves a plan, folder and all, to
  `projects/<p>/plans/<date>-<slug>/`, pins following, and sets `project:`;
  a new project's folder is made). A reopened grill question's `answer:` is
  cleared (`grill.rs`), so Accept then records the suggestion.
- `run_project.rs` is where a run starts or what to ask first
  (`Space::run_place`: the Page's project, else its plan's, and the repo
  from `_config.md`; a Page in a plan never runs in the Space's folder, so
  `RunNeed::Project` / `RunNeed::Repo`) and the answer's write
  (`Space::set_run_project`: the plan's `project:` and the project map
  row). The UI asks through `lib/agent/RunProject.svelte` before every run
  (`AgentStore.run`, Send answers). Settings → Agents' Projects list is
  `Space::project_repos` and `Space::set_project_repo` (Browse… needs a git
  repository; Clear empties the cell). In a synced Space a repo that isn't
  where the map says goes in this computer's config instead
  (`SpacesConfig::set_repo_here`, `Space::repos_here`).
- `worktrees.rs` is a ticket's own worktree, for Build in a worktree
  (`Space::ticket_worktree`): `<repo>/.worktrees/<plan slug>-TICK-NNN` on
  the ticket's `branch:` (else `branch_for`'s convention,
  `feat/<plan topic>-<NN>-<ticket topic>`), off the base on trunk or its
  blocker's branch on stacked, reused once made, for a ready ticket only;
  `exclude` writes `.worktrees/` to the repo's `info/exclude` once, `list`
  reads `git worktree list` (a code review's `review-<sha>` is on no branch, so
  not in it); `Space::sweep_worktrees` removes each one
  whose branch is merged into the base (`git branch --merged`) and whose
  ticket (found from the folder name in any plan) is Done, with its
  branch, keeping (and reporting, `WorktreeSweep`) one with uncommitted
  changes, and going on past a failure (`errors`). Every git call goes
  through `CommandRunner`.
- `ticket_runs.rs` is the **Ticket Run Plan** (pure, no processes):
  `Space::ticket_run_plan` gives a plan's best one (with Settings →
  Agents' `run_mode` `auto`: a parallel run of its open tickets, new
  sessions, when two or more are ready; else, with no ticket in Doing, a
  continuous run of the ready ticket and those after it in blocker order,
  one at a time, when that is two or more; else its first
  ready ticket alone in the plan's session; `max_at_once` from Settings)
  and `TicketRunPlan::label` the Run button's words;
  `Space::tickets_to_start` which tickets to start now (ready, not
  started, room beside the started ones not yet Done); `run_stopped`
  where a continuous run stops (`RunStop`: a ticket it started in Blocked
  or Awaiting you, or nothing open it started and its next ticket waiting
  on another, `StopWhy`). Run with options…: `run_options` (the best run
  and the open tickets to pick from, `RunChoice`: ready, waiting on, or
  Blocked) and `checked_run` (a picked run checked and put in order, or
  why not).
- `project_map.rs` is the `_config.md` project map's table, found and
  edited in one place (`MapTable::find`: the first table with repo and
  slug columns, other tables skipped; where its `Review gate` and `Code
  review` columns are; `slugs`, `with_repo`), for
  `repo_status.rs` and `run_project.rs`.
- `agents.rs` is the agent runner's rules (no processes): `[agents]`
  settings (per-step agent and model in `steps`, keyed by
  `SwCommand::name`; each agent's default model; T3 Code's provider,
  output mode and poll interval), the prompt for a Page's next step
  (Claude `/sw:<cmd>`, OpenCode
  and T3 Code told to read the skill's SKILL.md; a headless run's prompt ends with
  `PANEL_NOTE`, `[slate panel run] …`, so the skills ask through a question
  round and `wait_for_answers` and use no shell; a T3 Code run's with
  `T3_NOTE` instead, which asks for the question round but leaves it the
  shell, since slate doesn't limit its tools), the exact headless / interactive /
  terminal command lines (never skipping permissions, carrying the
  run's model where it applies: `--model` for Claude and OpenCode,
  `--provider` + `--model` on a new T3 thread, `t3 thread configure` before
  a resumed one's send; T3 Code has no REPL, so every T3 step
  runs headless and its approvals happen in the T3 Code app), a plan's
  agent session (`agent_session.rs`: kept in the run store by the plan's
  `uid:`, or a lone Page's by its own, `Space::session_page`; Send answers
  runs a round's `skill:` on its `page:`, `Space::answers_step`; an older `agent_session:` line moved there) and the run's cwd (project repo from `_config.md`, else
  the Space), `Space::next_step` (the run buttons' label from Copy for
  Claude's mapping: "Build TICK-021", else "<step> with <agent>";
  `SwCommand::label`; a Board `PageCard`'s `run` is the step on cards with
  no human action (or a draft plan's Grill, beside its Review plan), not
  Done, not a grill round), and WezTerm
  (`wezterm_list`/`wezterm_spawn`/`wezterm_start`;
  `AgentsSettings::terminal_for`: unset is WezTerm when installed);
  `sw_plugin.rs` is the sw plugin slate ships (`SwPlugin`: the bundle,
  `Contents/Resources/plugin` or the repo's `plugin/` in dev builds, and
  slate's copy of it, `<data root>/.plugin`; `refresh()` makes the copy when
  missing and replaces it whole when the bundle's `plugin.json` version
  differs; OpenCode's prompt and Connect use its `skills/` when the sw skills
  folder setting is empty, `agents::skills_folder`);
  `runs.rs` is each plan's (or lone Page's) run log (`RunLog`: `<data
  root>/runs/<uid>.jsonl`, a line per change, never in a Space; a run
  notes its `ticket` and `worktree` when it ran in one; `<uid>.session`
  is the current session of any Page by its uid: a plan's, or a ticket's
  own for a worktree build; `RunLog::remove` deletes both) and
  `sessions` (its sessions from it); `cleanup.rs` cleans up after a plan
  Done more than `[agents] cleanup_days` (`Space::clean_up_sessions`):
  its Claude transcripts (and each one's folder) to the Trash through
  `Trash` (`SystemTrash`: macOS's `trash` command, the `trash` crate elsewhere), its OpenCode sessions with
  `opencode session delete` (T3 Code's threads stay in T3 Code: its CLI
  can't delete one, so only slate's logs go), its and its tickets' run logs and `.session`
  files deleted (kept when something was skipped, to retry), never a Page;
  a plan with a run under way waits, a session another log uses
  (`RunLog::sessions_elsewhere`) stays; `Cleanup` is the report; `transcript.rs` reads Claude Code's
  own session transcript (`~/.claude/projects/<cwd, non-alphanumerics as
  ->/<id>.jsonl`) read-only, each tool call with its target
  (`tool_target`, the Agent panel's rule in `stream.ts`); `presence.rs`
  is which Pages an MCP session wrote lately,
  published as small files in the cache root's `.presence/` (never in a
  Space); `activity.rs` is agent activity, whether a session is working
  (mid-turn) or waiting (turn ended, session open) and on which Page, one
  `<session>.activity` file per session in the same folder with
  presence's expiry, set by `hook` (`slate hook`, mapping Claude Code's
  session id to its latest run's Page through the run log) and by the
  app's headless runs; `grill_wait.rs` is `wait_for_answers` (watcher-driven, `Timing`
  faked in tests);
  `start_run.rs` is a step sent to another computer: `StartRun::prompt`, which
  names no path (a local run's prompt keeps its own, `agents::prompt_for`),
  and `StartRun::start`, MCP's `start_run` there: it waits until the Space's
  copy has the commit (`Space::has_commit`), checks the ticket's claim
  (`claim.rs`) and says where the Space, the Page and the skill are, with the
  project's base branch and flow from its `_config.md` row, found by slug,
  and its repo where this computer has it (`Space::repo_dir`). Only a
  slate that syncs with no app asks the remote; elsewhere it looks at the copy
  the app syncs. No UI sends one yet.
- `search.rs` is full-text search: `SearchIndex`, a tantivy index per Space
  in its cache folder (`search/`, with `pages.json`: each Page's size and
  mtime), built again when missing, unreadable or of another `VERSION`,
  caught up with the disk on `open`, following watcher batches with
  `update`; no process holds tantivy's writer between changes (the app and
  `slate mcp` share the index), and `search` reloads its reader first, so
  an open index sees what another process committed since. The frontmatter is a field of its own
  (`fm:`), so plain words match only the title, path and body. Query
  syntax, ranking (title, then path, then text) and line snippets (char
  ranges) are in its module docs.
- `semantic.rs` is semantic search: `SemanticIndex` (each Page `chunks`ed
  per paragraph, a heading with the paragraph under it, a code block whole;
  one vectors file per Space in its cache folder's `semantic/`, with each
  Page's stamp; caught up on `open`, following watcher batches with
  `update`; rebuilt for another model or `VERSION`), `search` (a Page scores
  as its closest chunk by cosine, `MIN_SCORE` cuts the tail) and `similar`
  (the others against the mean of a Page's chunks), over the `Embedder`
  trait (`FakeEmbedder`: hashed words, for tests and `SLATE_EMBEDDER=fake`,
  which only a build with slate-core's `fake-embedder` feature honours: the
  app's dev-dependency turns it on for tests), and `[semantic] enabled`
  (`SemanticSettings`, off by default).
- `embedding.rs` is the embedder models: a catalog of six local ONNX
  models through fastembed (`[semantic] model` picks one), kept
  in `<cache root>/.models` (`SpacesConfig::models_dir`), `download` (only
  when turned on or asked for, with progress from the folder's size against
  the model's bytes), `embedder` (never downloads:
  `Unavailable::Off`/`NotDownloaded`/`Unknown`). No test loads or downloads the real
  model.
- `capture.rs` is quick capture (`Capture::Todo`/`Note` into the default
  Space: `todo.md`, or a `needs-triage` note in the Inbox under a free slug
  name; `capture_target` says where first).
- `notify.rs` is when to notify (`[notifications]`: on/off, `muted_spaces`,
  quiet hours as `HH:MM`, priority 1 only, agent runs; `Notifier` remembers
  Awaiting you and told runs, so each notifies once; the time of day is an
  argument).
- **History** (`history.rs`): git through the CLI (`commit_pages` commits
  only the given paths, subject `slate: `/`slate (claude): `/`slate
  (outside): ` which `By::of_subject` reads back; Page history, `page_at`,
  `commit_diff`, `restore_page` as a new commit, `page_blame`, `push`) and
  `AutoCommit` (the quiet period per Space, clock passed in; outside changes
  wait twice as long so the MCP's commit lands first).
- `diff.rs` is the line diff, the only one (zero-context hunks,
  `revert`/`apply` one, `marked` for a whole-text view such as the OpenCode
  config fix); the UI's `lib/diff.ts` is only for live gutter signs and word
  highlights.
- `review.rs` is REVIEW: outside changes in the last week, diffed against
  what was last reviewed (kept in the Space's data folder's `review.json`
  via `Review::of`), hunks accepted or reverted. `review/shared.rs` shares
  the finished reviews with the Space's other computers: `Review::share`
  writes this computer's lists, hidden files in each project's folder
  (`docs/space-format/reviewed.md`), only where there is a remote, and
  `lists_to_commit` gives them to `AutoCommit`, which commits them apart
  from Pages (`history/lists.rs`). A sync or push the user asks for first
  commits all that waits, auto-commit on or off (`history/everything.rs`,
  the app's `sync::commit_waiting`: whose a Page is comes from `AutoCommit`,
  else from `Watcher::is_own`, else from presence). `review/look.rs` (`Review::look`) puts
  together what REVIEW goes by, everything it needs of git's objects in one
  `cat-file --batch` (`history/batch.rs`): the newest review of each changed
  Page, from here or a list. `review/changes.rs` is the outside commits and
  `Seen`, whether the reviewer had one: reachable from their HEAD then, from
  one `rev-list` of the window however many reviews ask. A reviewed Page is
  pending when its text differs and there is an outside commit they didn't
  have, or a later uncommitted change; without a known HEAD the times decide.
  While no list is complete (`Shared::complete`), what a Space held when it
  came to this computer counts as reviewed: commits reachable from its
  `Space::arrival` (`history/remote.rs`: the last `clone: ` line of the repository's reflog, git's own or the one
  `join_remote` writes when it fills an empty Space) are left out, and so are
  reviews from before it, except a private project's. The
  base takes the Page's current status bookkeeping (`BOOKKEEPING`:
  `status`, `stage`, `done`, `priority`, `since`, `blocked_reason`, `building`;
  `with_bookkeeping_of`), so a change to those alone isn't listed and a
  change with a real edit shows only the edit. Each entry carries its plan
  (`plan`, `plan_title`: the nearest `plan.md` above it) for the sidebar's
  groups, and `list` leaves out Pages under a plan done more than
  `FINISHED_DAYS` (7) ago. `Space::review_gate` (`review/gate.rs`) is the review gate: the
  specs and tickets with a pending change (only those candidates are
  diffed, their bases read in one `git cat-file --batch`,
  `Space::pages_at`), in projects whose `_config.md` row doesn't say
  `Review gate: off` (`ProjectRow::review_gate`), and each one's plan.md
  (its plan card's Build or Make tickets would run it). The app's
  `WindowSpace::review_gate` works it out (with the watcher's uncommitted
  changes, `with_uncommitted`) for the
  Board (`page_board_gated` → `linked_page_cards_gated`: such a card gets
  `blocked_run`, `REVIEW_FIRST`, instead of `run`), Run and the run
  buttons' label (`next_step_gated`) and Copy for agent
  (`for_claude_gated`: `ForClaudeError::ReviewFirst`). A ticket waiting for
  its code review isn't held.
- `code_review.rs` is code reviews: the tickets and plans in Awaiting you
  with a `review_head:` whose project has `Code review` on
  (`Space::code_reviews`, each a `CodeEntry` with its plan and
  `ReviewRange`), their cards' action (`mark_code_reviews`, which every
  read of linked cards goes through) and opening one (`Space::code_review`:
  the entry, a `CodeDiff`, the repo found as a run finds it, and the
  `ReviewPage`). `code_review/page.rs` is the text of the review's own Page
  (`type: code-review`): `read` its comments and viewed files, `apply` one
  `ReviewEdit` (comment, reply, keep, dismiss, resolve, viewed) to its own
  lines. What the user types is escaped and indented, so it can't be another comment or a
  heading, and a comment is named by its line and a hash of what it says.
  `code_review/edits.rs` finds that Page by what it is of, makes it when a
  build didn't, and writes it (`Space::code_review_page`,
  `Space::edit_code_review`). Which comments hold up Approve is on each
  (`Comment::blocking`: open, and no `NBD:`), so the UI reads no prefix; a
  finding of check's (`Comment::check`, hard or soft) does not until the user
  keeps it, which leaves its id as it is;
  `code_review/approve.rs` (`Space::approve_code_review`) moves the ticket or
  plan to Done through `set_page`'s own write, refused when the commits or
  the blocking comments aren't those the user was shown (`Seen`).
  `code_review/changes.rs` is Request changes: `Space::changes` says what would
  be sent (or why not) and writes nothing, `Space::request_changes` writes the
  note and `head:` on the review's Page, then the ticket to Doing. What goes to
  the agent is on each comment (`Comment::for_agent`: open, the last word the
  user's). After a round `Space::code_review` shows what is new since
  (`head..review_head`, `Round`), or the whole change when asked; Approve and
  Request changes go by the entry's range in both. `code_review/anchor.rs`
  says where the lines commented on are now (`Anchor`: here, elsewhere,
  outdated), through the hunks from each comment's `at:` (`diff::moved`), and
  which viewed files are unchanged since their tick. It writes nothing, and
  reads each pair of commits once, only the commented files, at most 40 pairs.
  `code_review/report.rs` finds check's report on the ticket or plan
  (`Space::check_report`) and reads the counts in its frontmatter.
  `code_review/commits.rs` is By commit: `Space::code_review_commits` lists the
  range's commits and the one each comment belongs to (`homes`, found with the
  same anchors, one commit at a time as the change shown; `held` is a line the
  UI wants to stay at), `Space::code_review_commit` what one changed, refused
  for a commit that isn't of the range. `code_review/settings.rs` is
  `[code_review]` in `config.toml` (`CodeReviewSettings`: `view`, by file or by
  commit, `open_in` and `last_style`, the style a review opens in, where an
  unknown one is Hunks, `large_in_tour` and `large`, over how many changed lines
  it opens in Tour, `tour`, whether builds are asked for one, and `servers`, what was changed of a language server), a field of
  `Settings`. `code_review/tour.rs` is the tour a build wrote on the review's
  Page: `read` parses a Page's `## Tour` (nothing in it is an error),
  `shown` finds what each step covers in the change shown, its lines followed
  from the step's `at:` by the same reading of commits as the comments
  (`anchor.rs`' `Read`), and `Space::with_tour` is the one place that decides
  what a build's prompt (`ForClaude::tour`, `AskTour`) asks for: nothing, the
  tour, or with another model set (`AgentsSettings::tour_writer`, `tour` in
  `[agents] steps`) the builder's notes (`code_review/notes.rs`). That model's
  tour is three files: `tour/prompt.rs` is what it is given (ticket, notes and
  change, each between lines with a random mark that is nowhere in them),
  `tour/answer.rs` what is taken of its answer (steps whose refs all reach a
  hunk, written anew as prose, lists and code, so that nothing else can come
  with them), and `tour/job.rs` the whole: `Space::tour_due` says when slate
  starts one by itself (built here, once per commit: `RunLog::claim_tour`, a
  file beside the run log), `tour_job` what to ask (in a later round only the
  steps whose hunks changed and new hunks; nothing when there are none, and
  at most 300 KB), and `write_tour` puts the steps on the Page, in its newest
  text, if the commit is still the one under review. `agents/tour_writer.rs`
  is the command line, with every tool off and only for Claude Code, and what
  its answer or its failure is.
  `code_review/checkout.rs` (`Space::code_review_head`) gives the
  language servers the changed files as they are at the last commit, and the
  root of a checkout at it: the ticket's worktree, else the repo's folder,
  else none. Uncommitted changes don't rule one out. With none, and a server
  that would run (`lsp::has_server`), `code_review/worktree.rs` makes one
  (`Space::review_worktree`): `.worktrees/review-<sha>`, detached, with the
  repo's hooks off. One that git lists there, on no branch and at that commit,
  is used again; anything else of that name is left as it is, and the review
  opens with no hover. `Space::remove_review_worktrees`, after Approve, removes
  those at the commits the ticket and the review's Page name, except one with
  uncommitted changes or at the head of another review that waits in the Space.
  Making and removing take turns.
  Such a Page is never a card (`page_cards.rs`),
  holds no tasks (`cards.rs`) and isn't in REVIEW's list (`review.rs`).
- `lsp.rs` is the language servers, for hover and go to definition in a code
  review. `Servers` is those running: one process per checkout, commit and
  command, held by the windows whose open review uses it (`open`, `close`,
  `stop_all`), started again once when it ends by itself and then given up
  until slate quits. `stop_idle` stops those asked nothing for Settings' idle
  minutes, which the next question starts again; `leave` ends those in a
  checkout about to be removed, in every window, and waits until they are
  gone. A window can only ask about the files `open` was given for
  it, and those its definitions opened (`hover`, `definition`), which the
  server is told from git's text (`didOpen`); other files it reads from disk,
  which uncommitted changes make differ. `lsp/table.rs` is the built-in
  servers by extension with the user's settings over them, and where a program
  may come from: never a folder relative to slate's, one in the checkout or a
  `node_modules`,
  also not on the server's own `PATH`. It also has the options that keep a
  server from running or loading the repository's code. What is left: a server
  reads the repository's own settings, and those of `cargo` or `go`, which it
  starts, can name programs; TypeScript is taken from the repository when none
  is installed beside the server. `lsp/client.rs` is one process (in a group of
  its own on Unix, ended with what it started) and its requests, each with a
  time limit; `lsp/framing.rs` the messages, of bounded size; `lsp/hover.rs`
  turns what it says into code and plain text. `lsp/definition.rs` reads where
  a symbol is defined: only a `file://` URI of a file really inside the
  checkout (by its name first, then with links followed) becomes a path.
  `Servers::definition` takes the first of those that is in the review's last
  commit, with its text from git (`code_diff::text_at`), and lets the window
  ask about that file too when the same server answers for it; else it says
  `Outside` or `Unknown`, never a path.
- `code_diff.rs` is what two commits differ by (`changes`; `changes_in` only
  some files, `changed_paths` only their names): the files
  (added, modified, deleted, renamed) with both texts, hunks from
  `diff.rs`, or why there is no text (`NoText`). It reads commits only,
  never the working tree, and blobs by the ids git listed, so no path
  reaches git; a SHA from a Page is a `Sha` (7 to 64 hex digits) first.
  External diffs and textconv are off, and sizes are capped.
  `code_diff/file.rs` (`text_at`) reads one file at a commit: its path, which
  must be a plain one from the root, is looked up literally with `ls-tree`, and
  the blob found read; a symlink, submodule, binary or big file is refused.
  `code_diff/commits.rs` is the range commit by commit (`commits`, oldest
  first, at most 200; `commit_changes` against the first parent, or the empty
  tree for a history's first; a merge has no files).
- `pipeline.rs` is a plan's pipeline (`Space::pipeline`: seven `StageId`s
  idea→done, each with a `StageState` and its Pages), its stack
  (`Space::stack`: tickets after their `blocked_by`, with depth, missing
  ids and wave) and `jira_of` (the Jira badge, also on plan `PageCard`s).
- `waves.rs` is a plan's waves (`waves`: each open ticket's wave from
  `blocked_by`, or a `WaveIssue`: missing, cycle, waits), read by the stack
  and by `rollup.rs`.
- `repo_status.rs` is a ticket's repo status (`Space::repo_status`: the
  `_config.md` row via `project_row`/`Space::project_repo`, stacked branch
  ahead/behind/dirty/last commit and `gh pr view` PR and CI, or trunk
  `TICK-NNN:` commits on the base branch); every program runs through
  `runner.rs`'s `CommandRunner` (`SystemRunner` for real; tests run git for
  real in temp repos and fake `gh`).
- `insights/` is INSIGHTS' numbers (`Spaces::insights`/`Space::insights`
  over an `InsightsQuery`: range 7/14/30/90, one Space or all, stale days;
  Cards done per day, cycle time from in-progress→Done commits, grill
  rounds, the cards Blocked now by `blocked_reason:`, stale Cards, per project;
  each tile's `items` for drill-down; `today` and the time zone are
  arguments, tests use UTC on temp repos with dated commits) and the weekly
  review (`weekly_review_page`, `write_weekly_review`:
  `reviews/weekly/<YYYY>-W<NN>.md`, never written over); `mod.rs` holds the
  types and entry points, `gather.rs` what it reads from a Space (git log,
  column transitions), `compute.rs` the tiles, `weekly.rs` the weekly
  review.
- `launcher.rs` is the `slate` in `~/.local/bin` an AppImage, the Windows
  installer's slate or a `.app` makes at start-up (`setup.rs`
  `install_launcher`, not in debug builds): a link, on Windows a script for
  Git Bash and a `slate.cmd`; it replaces only what slate made.
- `server.rs` is "Set up my server": `server/setup.sh`, the one script run on
  the user's server (Docker, then Forgejo in it, an account, a private
  repository, this computer's deploy key; safe to run again), the `Shell` it
  runs through, and `ServerFiles` (`<data root>/.server`: slate's own key,
  known hosts and trusted fingerprints). `history/own_server.rs` is the
  Space's side: the first commit and upload, and refusing a Space that syncs
  elsewhere, sits in a bigger repository, or has other notes on the server.
- `history/private.rs` is private projects: a project's folder made a
  repository of its own that the Space's ignores (`.git/info/exclude`), so
  git keeps it out of every sync. History, blame, REVIEW, INSIGHTS and
  commits ask the repository a Page is in (`Space::private_repo`).
- `claim.rs` is a Build's claim on its ticket (`building:`), so two computers
  never build one: `Space::claim` fetches, checks the server's copy, makes
  one commit on top of it and pushes; the push being refused is what says
  another computer was first, and it tries again (three times). Only then
  does the copy here take the commit in. It is made only in a Space slate
  syncs by itself, with the last sync's commits level with the server's; what
  can't be asked in time (`CLAIM_WITHIN`) starts unclaimed, with a warning.
  `Space::unclaim` gives it back. `history/on_top.rs` is the git half: a
  commit made beside the working files, and taken in without touching what
  isn't committed. Everything in it, and in a merge settled, is read from and
  put on commits by their ids: auto-commit and other programs' fetches move
  `HEAD` and the upstream meanwhile. A claim is made only where slate can
  merge (`Space::cant_merge`), since a commit here may come while it goes out.
  `history/settle.rs` settles a sync's conflict in a claimed ticket's status
  lines, or with its removal, so a claim never leaves one for the user.
- `sync.rs` is `Locked`: `Mutex::locked()` recovers a poisoned lock instead
  of `unwrap()`; slate-core, slate-mcp and the app use it for every lock.

- `update.rs` is updating slate: `latest.json` (Tauri's updater's format,
  the server's builds in it under names of their own), `Version` (never an
  older one), `verify` (minisign, before anything is unpacked; the signature
  names the version) and when a look is due. `update/app.rs`: `AppInstall`,
  how the app is updated by how it was installed (`Itself`, or a link for a
  `.deb`, a build from source and one that can't write where it is), and
  `Closing`, what a restart ends and its warning. `update/server.rs`:
  `ServerInstall`, only what `install-server.sh` put in
  `~/.local/lib/slate`: the download by `curl` or `wget` and `tar` (which
  the script needs already, so the static binary has no HTTP or TLS), the
  new folder swapped in with one rename that exchanges the two, under a lock.

- `durable.rs` is a write that survives a power cut: the file synced, renamed
  into place, then its folder synced (its doc comment has what each system
  does; a folder or disk that can't sync never fails the save). One sync can
  take seconds, so what slate can make again doesn't:

  | Synced | Not synced |
  |---|---|
  | Pages (`pages/put.rs`, `create_page`, `move_page`), pasted images | the search index and vectors (the cache) |
  | trash and conflict copies, before the Page or text goes | presence, activity, run logs, repo status |
  | `config.toml`, pins | `session.toml` (written on the main thread at every Page opened; a broken one starts a new session) |
  | `review.json`, `computer-id` | a Space's lists of reviewed Pages (made again from `review.json`) |
  | slate's key and known servers, a private project's git `exclude` | downloads and slate's own copies (the plugin, the launcher) |

  `pages/put.rs` syncs the new text first and only then takes the Space's
  turn (a lock on its repository's folder, or its own where it has none,
  shared by every slate process) to compare the
  Page with the text the new one was made from and rename: a change made
  during the sync is `ChangedOnDisk`, never written over, and the lock is
  held for no sync. `edit` starts over; the other edits say so.

- Git replaces a checked-out file a moment after it has seen that nobody
  changed it, so every git of slate's that changes Pages (`history/remote.rs`'s
  `fast_forward`, `own_server.rs`'s first checkout) runs in `file_turn`, and
  a save waits for it or is `ChangedOnDisk`. Two histories are merged beside
  the files (`merge-tree`, `commit-tree`) and the branch moved on to that
  commit: there is never a merge to abort, which would drop what a commit
  had staged meanwhile. Three turns, always taken in this order, none twice:

  | Turn | Held by | Over the network |
  |---|---|---|
  | sync (`.git/slate-sync.lock`) | a whole sync, a claim | yes |
  | index (`.git/slate-index.lock`) | a commit, a git that changes files | no |
  | Pages (`Space::turn`) | a save's compare and rename, a git that changes files | no |

  A git that changes files is ended after 60 seconds and a save waits at
  most 90, then says so. Other programs take no turns: a save by another
  editor in the milliseconds between git's look at a file and its
  replacement can still be lost, as with any `git pull`.

## mcp/ (slate-mcp)

- Thin rmcp stdio server over slate-core; one function per tool in `lib.rs`
  (`SlateServer`, the `#[tool_router]` tools), their argument and result
  types in `types.rs` (`tasks`/`set_task` for tasks, the line Cards;
  `cards`/`set_page` for the agent Board's cards, the Page cards; `cards`
  follows the Board rule, `rolled_up: true` adds the rolled-up tickets).
  `listing.rs` is what `tasks`, `set_task` and `cards` do; `making.rs` the
  arguments and results of `create_tickets` and `create_grill_round`, which
  take only what slate can't work out and refuse an unknown field.
  User-facing words are card (Page card), task (line Card), No project
  (Unfiled) and Move to project; the code keeps the old names inside.
  `given.rs` is what `write` checks: the text of each Page the session read
  or wrote, in memory. `write` over an existing Page whose text the session
  doesn't know is refused, with what changed; a write of its own makes the new
  text known only if the one before was (`Written::before`), so an `edit` on
  top of someone's change doesn't hide that change. No hash goes to the agent:
  it would cost every `read` tokens and protect only an agent that passes it
  back. Subagents sharing one server share what is known.
  `read` returns the Page's text, then (when it has images) a second content
  block listing them with absolute paths. Each session records the Pages it
  writes (presence, id from `SLATE_AGENT_SESSION` when slate started the
  agent; its `client` is `SLATE_AGENT` when slate started it, else the
  client's name from `initialize` or, on the stateless 2026-07-28
  protocol, from each request's `_meta`, `claude-code` shown as `claude`,
  else `unknown-agent`); `wait_for_answers` blocks on the round's answers with a timeout, and
  `start_run` for up to a minute on a ticket's arrival, both off the threads
  the other tools run on.
  `search` opens the Space's index per call: `mode: text` the tantivy one,
  `mode: semantic` the vectors (`embedding::embedder` from `[semantic]`: an
  error while off or the model isn't downloaded; `SLATE_EMBEDDER=fake` gives
  the fake embedder in a test build, which the stdio tests use). Its writes
  are noted in an `AutoCommit` (ticked every 500 ms, flushed when the client
  leaves).
- Lives in `app/tests/mcp_stdio/` as tests: they spawn the real binary (one
  test binary, a module per tool area, the harness in `support.rs`, and
  `integrity.rs`: reads change no byte of a copied fixture Space,
  `app/tests/fixtures/space/`, and add no file or folder).

## app/ (the `slate` binary)

- The `slate` binary (`app/src/main.rs`): no arguments opens the Tauri v2
  windows (one Space per window; the session is restored), `slate mcp` runs
  the server (no window), `slate hook <event>` records a Claude Code hook
  from the sw plugin's `hooks/hooks.json` (`slate_core::activity::hook`;
  never fails, prints nothing). `main.rs`'s `config()` runs `Dirs::migrate` on
  every start of the app and `slate mcp`.
- Without the `desktop` feature (`--no-default-features`) the same crate is
  the `slate` for a server: no Tauri, no `src/app/`, and slate-core without
  its `models` feature (no ONNX Runtime, which needs glibc), so it builds as
  one static musl binary. `scripts/build-server.sh` packs it with `plugin/`;
  `scripts/install-server.sh`, a release asset too, puts it in
  `~/.local/lib/slate`. `make server-check` checks and tests it.
- `app/src/get.rs` is `slate get`: a Space from slate's Forgejo on this
  computer (the set-up script run by a local `sh`), from the user's server
  (`server_login.rs`) or from a git URL; then auto-sync on, and
  `sync_without_app` in the slate with no app. `app/src/connect.rs` is
  `slate connect`: Connect's checks and fixes for every agent found.
- `app/src/update.rs` is `slate update`. In the server's slate `slate mcp`
  also starts it (`in_background`, `slate update --auto`) when a look is due
  and `[updates] install_without_app` is on: a process of its own, so the
  session waits for nothing, and its stdout goes nowhere. The app's `slate`
  only says how that one updates, and its `slate mcp` never looks.
- `app/src/app/` is the desktop app, one module per area; `mod.rs` holds
  the event names, `State` (what the app keeps between commands; locks are
  taken windows first, then watchers) and the shared helpers:
  - `commands/` the Tauri commands, one file per area (`spaces`, `pages`,
    `board`, `history`, `search`, `agents`, `settings`), each a thin call
    into slate-core through `WindowSpace` (`on_space`: Page commands name
    the Space the UI means; those that read are refused if the window shows
    another, those that write act on the Space named).
    A new command goes in its area's file and in `setup.rs`'s
    `generate_handler!` list.
  - `windows.rs` `Windows` (which window shows which Space, Page and mode:
    the session) and opening a window (`open_window`, `framed`).
  - `window_space.rs` `WindowSpace`, the calling window's Space. Every core
    write goes through `WindowSpace::wrote`/`removed` so the watcher marks
    it Own; and `with` runs in `Watcher::during`, which knows of each write
    before the file changes, since the debounce can pass while the write
    still waits for the disk. `copy_link`/`copy_for_agent`, the pin commands and `save_image`
    (base64 in, the Page-relative link out) / `page_image` (a `data:` URL:
    the preview shows local images this way, which the CSP's `img-src
    data:` already allows, rather than opening the asset protocol over
    whole Spaces) are its calls. `delete_page` trashes:
    `SpacesConfig::trash_page` keeps a copy in the Space's data folder
    (`trash/`) first and the command returns where.
  - `writes.rs`: a command that writes waits for the disk, so it is a
    `#[tauri::command(async)]` on `on_space_writing` (or `writing`): off the
    main thread, holding no lock but its turn (`State::writing`, first come,
    first served). Quitting waits for the writes under way. A new command
    that writes does the same; one on the main thread would freeze slate for
    as long as the disk takes.
  - `spaces.rs` a window's Space view, the Space list, add/create.
  - `cleanup.rs` cleans up done plans' sessions (core's
    `clean_up_sessions`) at start and once a day on the idle timer's
    thread, off it; what went is one toast, what couldn't an error toast.
  - `claims.rs` claims a Build's ticket while its run is prepared
    (`WindowSpace::claiming`; after every check here, before a worktree or
    anything written) and gives it back when the run doesn't start
    (`WindowSpace::launch`). Its network part runs in the run's command,
    off the main thread.
    What it changes isn't told to the watcher as slate's own (`wrote`): like
    what a sync brings, it must reach an editor that has the ticket open.
  - `sweep.rs` removes merged worktrees (core's `sweep_worktrees`) at
    start, once a day on the idle timer's thread and when a changed ticket
    is Done, off-thread and never two at once (one asked meanwhile runs
    after); what it kept for uncommitted changes is one toast, what failed
    an error toast. `review_approved` does the same for a code review's own
    worktrees.
  - `ticket_runs.rs` `TicketRuns`, the plans' parallel and continuous
    runs under way (in `State`, lost on quit): `start` starts what core's
    `tickets_to_start` says (a parallel run's tickets as
    `RunFor::Worktree`; a continuous run's in the main checkout as
    `RunFor::TicketSession`, a session of each ticket's own, or
    `RunFor::NextStep`, the plan's); the watcher calls `advance` on each
    change in the Space (off its thread), so a ticket's Done starts the
    next and a continuous run's ticket in Blocked or Awaiting you stops it
    (an `AgentEvent::Notice` toast each, `Advanced`); a run ends once none
    of its tickets is open. The
    commands are `ticket_run_plan` (what Run will do) and
    `agent_run_plan`.
  - `watch.rs` one watcher per configured, existing Space (`SpaceWatchers`,
    kept in step with the config and windows by `sync_watchers`; dropped
    when the Space leaves the config or its folder goes; a Space whose
    watcher starts or goes has its links graph forgotten, to be built
    afresh): `route` sends every change, own writes included, to every
    window as `space-changes` (TODAY spans Spaces), and the outside ones to
    the windows showing that Space as `page-changes`. One links graph per
    Space (`SpaceLinks`, built on the first `backlinks` call and followed
    from that Space's watcher batches); one search index per Space
    (`SpaceSearch`: warmed when its watcher starts, followed from its
    batches, the `search` command; `indexing` says, without waiting,
    whether a search would wait for it to be built, i.e. it isn't open
    yet: `search_indexing`).
  - `history.rs` history and REVIEW calls, and the app's own `AutoCommit`:
    it takes the watcher batches (`note_changes`: an outside write is
    Claude's when presence shows an MCP session wrote it), ticks every
    second (`commit_due`, `history-changed` to the windows) and flushes on
    exit. `share_reviews` writes the lists of reviewed Pages and notes them
    there, off the main thread: for a Space just reviewed in, for every
    Space at start and every five minutes (older reviews move over so), and
    for one that has just got a remote.
  - `lsp.rs` hover and go to definition in code reviews (`open_code_servers`,
    `close_code_servers`, `code_hover`, `code_definition`) and Settings' list (`language_servers`). `State::servers`
    has the servers by window label: closing a window or switching its Space
    lets go of its own, quitting ends all. What waits for a server runs on a
    thread of its own (`spawn_blocking`).
  - `code_review.rs` REVIEW's code reviews (`code_reviews`, `code_review`,
    `code_review_commits`, `code_review_commit`), async commands: they read every card or run git; and the review's own
    Page (`code_review_page`, `edit_code_review`, which returns it as it is
    after). `approve_code_review` writes as the Board's `set_page` does, so the
    watcher's batch moves runs, worktrees and windows on as for that.
  - `tour.rs` `Tours`, the code reviews' tours that another model writes: one
    at a time, off the watcher's thread, started by a batch of changes, at
    slate's start (`look_for_tours`, for what was built while it was closed)
    and by `write_code_tour`. The program runs through `crate::agent::ask` in
    an empty temp folder, for at most 10 minutes, and ends when another commit
    is to be reviewed, the Page no longer waits for its review (approved, sent
    back or moved by hand), or slate quits. It is in no run log, session or
    activity.
    Why one failed is kept until slate quits (`code_tour`); the `code-tour`
    event says to ask again.
  - `review_run.rs` Request changes' run (`request_code_changes`), beside
    `prepare_run`'s: the ticket's own session in its worktree, else its plan's
    in the repo, always in a terminal (T3 Code: headless). Everything that can
    refuse it comes before the writes; after them, a session that is open
    (agent activity) or an agent that doesn't start gives the prompt back
    (`ChangesSent::held`). Last of what can refuse it is its claim
    (`claim_page`), which moves the ticket to Doing by itself and is given
    back when what came in with it stops the round.
  - `sync.rs` a Space and its remote: `Syncs` runs one sync per Space at a
    time, `auto` is auto-sync's turn (only Spaces in `[history]
    auto_sync_spaces`; offline says nothing, another problem is said once),
    with `slate mcp` doing it where no app runs (`mcp/src/sync.rs`, `[history]
    sync_without_app`; a lock in the git folder keeps their syncs apart),
    and `clone_space` (`spaces.rs`'s `clone_missing_space` is the first
    screen's). Never on the main thread, never holding a lock.
  - `own_server.rs` "Set up my server": the server's fingerprint, a Space
    uploaded to it, or a missing or new one brought from it (`slate_core::server`
    through `src/ssh.rs`), telling the window each step (`server-step`).
  - `updates.rs` the app's updates, over Tauri's updater plugin (in Rust:
    the UI asks no server, so the CSP stays): a look at start and once a
    day while `[updates] check` is on (`update-found` to the windows;
    being offline says nothing), and `install` when the user chooses it:
    what it closes said first (`Closing`), the download checked, every
    window's Pages saved (`save-pages`, answered by `pages_saved`), the
    install, a restart through the usual exit, which flushes
    `AutoCommit` and ends headless runs. On Windows the installer closes
    every `slate.exe` without asking, `slate mcp` too, so slate counts them
    first (`tasklist`). Only a release's build (`SLATE_RELEASE`, set by the
    workflow) installs.
  - `board.rs` BOARD and TODAY's calls (Board, plans, Cards, grill rounds,
    todos, Today and INSIGHTS across Spaces). `today_date` is the core's
    clock (`SLATE_TODAY` fixes it).
  - `links.rs` `slate://` links: `route_link` decides where one opens (the
    window showing its Space, else a new one; an unconfigured Space or
    missing Page is an error) and `open_link` acts on it (the Page and
    WRITE recorded for the window, then `open-link` sent to it); the
    deep-link plugin (scheme in `tauri.conf.json`), single-instance (a
    second `slate`/`slate <slate://…>` launch hands its links over:
    `handoff` decides focus, quick capture (`slate capture`), open, or already forwarded, since the
    deep-link plugin forwards argv only on Windows/Linux) and `open_links`
    (a link that can't open says why in a dialog) feed it. `open_external`
    opens http(s)/mailto only (`external_url`) through the opener plugin
    (its JS click hook off).
  - `settings.rs` `SettingsView`: it carries the leader actions (name,
    label, default keys), groups and reserved shortcuts from the core, so
    the UI doesn't repeat them; `save_settings` keeps the saved
    `[semantic]`, so only the semantic commands switch it.
  - `capture.rs` quick capture (the system-wide shortcut; a slate started by
    `slate capture` has its first window ask `take_capture`) and
    notifications (a click opens the Page).
  - `agents.rs` the agent runner's side of the commands (`AgentEnv`, with
    the `SwPlugin` and `bundled_plugin`; Settings → Agents, preparing a run
    with its step's agent and model, a plan's sessions;
    `agent_model_options` the model pickers: Claude's static aliases — no
    CLI lists them —, `opencode models`, and T3 Code's (`agent/t3_models.rs`):
    `local_t3_providers` reads this computer's providers (T3's
    `settings.json`) and their models (T3's cached `model-manifest.json`,
    `opencode models`, `pi --list-models`: T3's CLI lists none), and
    `t3_options` turns such a list, wherever it came from, into options. A
    step's T3 model is saved as `provider: model` (`agents::t3_pair`).
    `setup.rs` refreshes the copy on start; a failure is
    kept for Connect's skills row.
  - `setup.rs` `run`: plugins, `State`, the background threads (idle
    agents, auto-commit), deep links, the command list.
  - `tests/` the module's tests, one file per area, helpers in `mod.rs`.
- `app/src/semantic.rs` is `SpaceSemantic` (the embedder loaded once on,
  each Space's vectors warmed and followed like `SpaceSearch` while on;
  `enable` downloads the model with `semantic-progress` events and only
  then saves `[semantic] enabled`, `disable`; `model_rows`,
  `download_model` and `delete_model` back Settings → Search's list,
  Download and Delete (the active model's delete is refused), and
  `[semantic] model` names the catalog's model — another model's vectors
  rebuild when the index next opens; `indexing` says, without
  waiting, whether a semantic search would wait for the vectors to be
  embedded (`search_indexing` with `semantic`); the `semantic_search`,
  `similar_pages`, `semantic_status`, `enable_semantic`,
  `disable_semantic`, `semantic_model_list`, `semantic_model_download`
  and `semantic_model_delete` commands).
- `app/src/repo.rs` is `RepoStatusCache` (a ticket's repo status, async,
  cached ~20 s per ticket).
- `app/src/ssh.rs` is slate's SSH client (russh), for "Set up my server"
  and `slate get --from` only (both through `server_login.rs`): a server's fingerprint, and a login (password, or a key in `~/.ssh`)
  that runs the set-up script. It talks only to the fingerprint the user
  confirmed, and the password is never kept. git's syncs use the system's
  `ssh`.
- `app/src/agent/` runs agents: `process.rs` the `ProcessRunner` trait
  (faked in its tests by `fake.rs`) and `RealRunner`; `ask.rs` asks a program one
  thing on its stdin, with a limit to its time and output; `runs.rs`
  `AgentRuns` (one live process per plan — Claude's stream-json one
  lives between its messages, OpenCode and T3 Code run one process per
  message, and a live T3 run's launcher exits once the server names the
  thread and its `runId` (`runs/t3.rs`: the t3 command lines, and what a
  run does first — the thread still there, `thread configure` for the
  step's model, a worktree added as a T3 project of its own, since a
  thread works in the project holding its path), `runs/poll.rs` polling `t3 thread show` for
  that run's messages until that run ends — never an earlier run's
  status, which a resumed thread still shows until the send lands
  (Stop stops the polling; the thread keeps running in T3 Code) — or per
  ticket for a run in the ticket's own session (`RunRequest::ticket`,
  a worktree build), so two tickets of one plan run at once; reused
  between runs, idle reaping, history kept in the plans' run logs through
  `with_log`, each headless run's agent activity through `with_activity`
  (working on a run, waiting at Claude's `result`, gone at exit, Stop or
  a terminal T3 status),
  `agent-event`s, `runs/desktop.rs` a run or session that opens in the agent's own app
  (`OpensIn::App`, `RunMode::App`; the links are core's `agents/apps.rs`: a
  new session has the prompt typed in and no id slate knows, so the run has
  no session and the plan's stays), `open_terminal`: `agents/terminals.rs` gives the
  commands to try in order per `Os` (Linux: `x-terminal-emulator` and the
  desktops' terminals; Windows: `wt`, else PowerShell); WezTerm spawn when `wezterm
  cli list` succeeds, else a detached `wezterm start`; a titled run (a
  worktree build, its ticket's id) names Ghostty's window with `--title`,
  Terminal's and iTerm's by the title escape, WezTerm's tab with `cli
  set-tab-title`); `env.rs` where the
  agents are (`AgentEnv`) and Connect's fixes (`connect_fix`); `connect.rs`
  Settings → Agents → Connect (read-only detection; fixes run only when the
  UI confirms; OpenCode's config and T3 Code's `settings.json` are backed
  up first; T3's rows probe the server with `t3 thread show`, its MCP
  server under `mcpServers` in `~/.t3/userdata/settings.json` (T3's shape:
  `{ "transport": { "type": "stdio", "command", "args" } }`), and its
  skills through Claude Code's plugins); `models.rs` the Settings →
  Agents model discovery (`model_options`); `sw_install.rs`
  Claude Code's sw row and its fix, `sw_fix` (`claude plugin list --json`
  read for `sw@slate` loading from slate's copy at the version slate
  carries; Install refreshes the copy, uninstalls the old
  `sw@agentic-workflow`, then `plugin marketplace add <copy>` and `plugin
  install sw@slate`; Update, when only the version differs, refreshes the
  copy, then `plugin marketplace update slate` and `plugin update sw@slate`;
  both stop at the first failure), `sw_reinstall` (the row's Reinstall:
  `SwPlugin::reinstall` copies whatever the version, then Update, or the
  fix the row needs) and `sw_start_notice`. The start-up
  toasts: `AgentEnv::sw_start_notices` (a failed copy, an Update due),
  handed out once per app by the `sw_plugin_notices` command, which the UI
  calls after a window's first Page opens.

## app/ui/ (Svelte 5)

- The UI: Svelte 5 + TypeScript + Vite + Tailwind v4, CodeMirror 6 + Vim.
- `lib/api.ts` is the only place that calls `invoke`; `lib/themes.ts` holds
  every theme's colour tokens (chrome, editor, syntax, preview, code,
  Mermaid, chips) as `--<group>-<token>` CSS variables. The preview
  (`lib/Preview.svelte`) renders with markdown-it (`lib/markdown.ts`); Shiki
  (`lib/highlight.ts`) and Mermaid (`lib/diagrams.ts`) are dynamic imports,
  loaded only when a Page has such a block: keep them out of the main chunk.
  So is prettier (`lib/format.ts`, `formatPage`: the body through its
  markdown formatter with `proseWrap: preserve`, the frontmatter put back
  byte for byte), loaded the first time Format (`SPC =`, the WRITE header's
  brush; `formatOpenPage` in `lib/app/commands.ts`) runs. Its result goes in
  as one edit (`Editor.applyText`), saved like typing and undone with `u`.
  Settings, Help, REVIEW and INSIGHTS load the first time they open
  (`lib/views.ts`, one dynamic import each, a failed load a toast and
  tried again next time): REVIEW and INSIGHTS are a mode's `load`
  (`lib/modes.ts`), Settings and Help `{#await}`ed where they show.
  Card chips (`lib/chips.ts`) show in the preview and, as CodeMirror
  decorations (`lib/decorations.ts`, with the changed-line flash), in the
  editor. The user's Neovim setup (`~/dotfiles/nvim`) is the model for the
  editor: `lib/vimrc.ts` (Vim mappings, clipboard as the unnamed register),
  `lib/pairs.ts` (markdown pairs and surround), `lib/leader.ts` (the
  which-key matching over slate-core's leader actions and labels from the
  settings view; the keys come from the `[keys]` settings; an action is
  built once `lib/app/leaderHandlers.ts` has a handler for it),
  `lib/keys.ts` (the leader and `<C-h/j/k/l>` between panes),
  `lib/StatusBar.svelte` (lualine: the app mode block in `--modes-<id>`,
  then the Vim mode), `lib/WhichKey.svelte` (the which-key bottom panel).
- **The picker** (`lib/picker/`) is one Telescope-style float
  (`Picker.svelte`, the user's Telescope keys: insert and normal mode,
  `<tab>` marks, `<c-q>` opens the marked Pages as the Buffers list through
  the source's `openList`, `<c-u>`/`<c-d>` scroll the preview,
  `<c-p>`/`<c-n>` the prompt history in `history.ts`) over a `PickerSource`
  (`source.ts`: results for a query with matched positions, a preview,
  open): `sources.ts` has Pages (quick switcher `SPC f f`, open/recent `SPC
  f b`), commands and templates; `commands.ts` has the window's openers
  (`createPickers`) and the palette's commands (`paletteCommands`: every
  leader action, the global ones, then `windowCommands`: Settings,
  Keybindings, New Page/folder, move/delete the open Page, the grill actions
  on the round open in WRITE); full-text search is `searchSource` (`SPC f
  g`; slate-core matches; with `semantic` it has `modes` (Text / Semantic:
  `<c-s>` or the prompt's toggle, both `chooseMode` in Picker.svelte; a
  source's `PickerModes`), semantic hits open at their closest paragraph and
  say how to turn it on while off; any other failed search is a toast and says why
  in the list; while a search runs the list says "Searching…", or
  "Indexing…" when `search_indexing` says the index is being built (a
  source's `pending`); a hit's line shows as the row's `snippet`
  and its preview is marked at that line by `highlight.ts`; `SPC f r`
  reopens the window's last search, whose query and selection live in the
  source's `memory`, which is why `AppWindow` keeps `picker` as
  `$state.raw`). Fuzzy matching is `lib/fuzzy.ts`; `Prompt.svelte` asks one
  line (a new Page's title). Global shortcuts (`[keys.shortcuts]`, ⌘P, ⌘⇧P,
  …) are `lib/shortcuts.ts` and run from `routeKey` before overlays; the
  Keybindings screen in Settings is `lib/Keybindings.svelte` (record, reset;
  the core's refusal shown; the core's reserved shortcuts listed). Links:
  `lib/links.ts` (wiki paths, relative `.md` links, the link under a
  column), `[[` autocomplete `lib/wikiComplete.ts`, `gd` through vimrc's
  `followLink` facet; the preview renders wiki links
  (`a.wiki-link[data-page]`, `.missing`) and opens clicked ones, sends
  `slate://` links (bare ones are linkified) to `open_link` and
  http(s)/mailto to `open_external`; the `open-link` listener
  (`lib/app/mount.ts`) opens a followed link's Page in WRITE. The Copy
  actions are `lib/copy.ts` and act on the Page open in WRITE: Copy link
  (`SPC y y`, through `coreEdit`, as it may add the `uid:`), Copy for agent
  (`SPC c`), and for an agent's context `SPC y f` (`<abs path>#L<n>`,
  `#L<a>-L<b>` in visual) and `SPC y c` (the lines fenced, headed `<abs
  path>:<a>-<b>`), which take the lines from `Editor.takeSelection` (Vim's
  visual selection; it leaves visual mode). The leader works in Vim visual
  mode too (`vimTakesAppKeys`). A saved `copy-link = "y"` (the old default)
  reads as `yy` (`RETIRED_DEFAULTS` in settings.rs). Pasted or dropped
  images: the Editor's `onimage` (`saveImage` in `lib/app/commands.ts`,
  `lib/images.ts`) saves through `save_image` and inserts `![](assets/…)`;
  markdown.ts gives local images `data-image` instead of `src` and the
  Preview fills them from `page_image`. `<!-- claude: … -->` comments are
  dropped by markdown.ts's `claude_comment` rules and dimmed by
  `claudeComments()` in `lib/decorations.ts`. Harpoon is
  `lib/harpoon.svelte.ts` (`ctx.harpoon`) and `lib/HarpoonMenu.svelte` (`SPC
  h h`: `J`/`K` reorder, `d` removes).
- **App modes** (WRITE / BOARD / REVIEW / TODAY on `SPC 1`–`4`, the mode
  tabs (`MODE_TABS`); INSIGHTS, a mode with no tab, on `SPC t i`; kept
  per window in the session through `set_mode`; a fresh window starts in
  `[startup] mode`, TODAY by default) are a registry in `lib/modes.ts`: a
  mode's `view` is a component taking `ModeViewProps` (`ctx`: Space, Pages,
  open Page, `openPage(path, line?)`, `createPage`, `setMode`, `report`) and
  exporting `ModeViewExports` (`key`: `lib/app/keyRouting.ts` routes keys to
  it after the leader and `<C-h/j/k/l>`), or null for the empty state naming
  its ticket; `openPage` from a view goes to WRITE at the line
  (`Editor.goToLine`) and pushes the mode on a small jump list that `<C-o>`
  in WRITE pops. BOARD is `lib/plan/Board.svelte` (columns, filters, keys,
  drag; a plan card with tickets expands in place (`<cr>`/`l`, `h` folds,
  `j`/`k` walk its tickets); `<cr>` on an Awaiting you card does its
  `action` (a spec opens `SpecApprove.svelte`, `a` approves); Done shows its
  count until `l` into it; Recently modified waits for `r`; counts and Done
  wording in `board.ts` (`progressOf`, `doneCount`); a Page card's moves go
  through `set_page`, a todo's through `set_task` (`pageEdit` in `board.ts`
  turns one edit into the other); <cr> opens a Page card's Page at its top,
  a todo at its line; an empty column's `Empty` placeholder takes the
  selection; the selected card is scrolled into view; the card keys sit in a
  hint line that is always there; a grill round opens `GrillSplit.svelte`
  filling the view, `<esc>` back; pure rules in `lib/plan/board.ts`).
  `Editor.goToLine` scrolls once the editor is measured (it is hidden
  outside WRITE) and highlights the line (`cm-jump-line`).
- **Grill rounds** in the UI are `lib/grill/`: `round.svelte.ts`
  (`GrillRound`: the questions, the one in hand, drafts, and
  accept/save/reopen/rephrase through slate-core's
  `answer_grill`/`reopen_grill`/`rephrase_grill` as core edits),
  `GrillQuestion.svelte` (one question's card), `keys.ts` (the grill keys
  and their hints: `]q` `[q` `i` `o` `gn` `<c-s>` `<c-y>` `<c-c>`),
  `next.ts` (the round's plan: Copy next copies its grill step through
  `copy_for_agent`, else `next`), `controls.ts` (the actions, Copy next and the key
  wiring over a `GrillRound`, one for both views and the palette); BOARD's
  full-view round and WRITE's `GrillForm.svelte` (the preview of a grill
  round Page, filling WRITE with the editor hidden until the Raw markdown
  toggle, read from the text as typed through the `grill_round` command;
  `lib/app/keyRouting.ts` routes keys to it while it has focus) both use
  them, TODAY is `lib/today/Today.svelte` (this Space's todos first: `x`
  toggle, `a`/`t` add, `T` tomorrow, `P` make plan, `G` makes the plan if
  needed and copies its grill step through `copy_for_agent`; the Board has the
  same `P`/`G`, `v` cycles its views, a click opens a Card and `.` or a
  right-click opens its menu). Each view's and sidebar's keys are a table
  (`KeyBinding[]`, `lib/keymap.ts`) that both runs the keys (`dispatchKey`)
  and renders their hints (`keyHints`); `lib/keys.ts`'s `routeKey` decides
  who gets a key (toggles, the leader and panes, then the focused sidebar or
  the mode view). The todo lists and commands are one store per window
  (`lib/todoStore.svelte.ts`, `ctx.todos`), shared by TODAY, its sidebar and
  the Board. Every core edit a view makes goes through `ctx.coreEdit(paths,
  run)` (`PageSession.coreEdit`: the open Page is saved first, refused while
  a conflict waits, and shows the write in place after, cursor kept; what is
  typed and saved meanwhile is merged with it); Page
  file ops are `lib/fileOps.ts` (the Space captured up front; refused if the
  open Page can't be saved). Reads that can overlap use `latest()`
  (`lib/latest.ts`) so only the newest lands; WRITE's view is the editor,
  which stays mounted (hidden) in other modes so the open Page and its
  editor state survive a switch.
- **The sidebar** (`lib/sidebar/`) is a 44px rail or, with `SPC e`, 300px;
  `registry.ts` maps a mode to a `SidebarSpec` (its sources, switched with
  `<` `>`; a component taking `SidebarProps` and exporting `SidebarExports`
  `key`/`focus`; footer hints). BOARD's is `PlanSidebar.svelte` (Plans /
  Grill / Tickets from the `plans` command with the Board's Done window,
  shared through `BoardViewState.done`; plans off the Board wait, folded,
  under "Older plans (N)"; `a` ticket, `g` grill round, `s`
  state, `r` rename, `d` delete). Rows move with `lib/sidebar/rowNav.ts`; a
  sidebar takes its keys before `<` `>` switch sources. TODAY's is
  `TodaySidebar.svelte` (Lists: every Space's `todo.md` with today's done
  count, then this Space's upcoming todos; Done: todos ticked today in every
  Space; `a` adds, and on one of this Space's todos `x` toggles, `T` pushes
  to tomorrow, `d` deletes). WRITE's is `WriteSidebar.svelte` (Files /
  Buffers / Git / Pins / Backlinks / Similar (`similar_pages` for the open
  Page, read while shown; while semantic search is off a button opens
  Settings → Search through `ctx.openSettings`); rows are buttons with
  `data-path` and `data-kind`; `a` `A` `r` `m` `d` `/` `j` `k` act on the
  focused row through `ctx.files`, i.e. the `create_page` / `create_folder`
  / `move_page` / `delete_page` commands). `SPC z` is zen (rail only, the
  buffer centred at 80ch, no preview). Every theme has a `modes` token group
  (`fg` plus the five mode colours, each >= 4.5:1 against `fg`); mode
  colours fill blocks or colour the which-key mode keys, never small text on
  the editor background. Chips have a shape as well as a colour (`ChipShape`
  in `lib/chips.ts`: P1 filled, P2 outlined, P3 plain, kind a muted outline)
  The open Page (open, autosave, outside changes, conflicts, ticks) is
  `lib/pageSession.svelte.ts`: a save carries the text it was based on and
  the core refuses it if the disk changed (shown as a conflict). Opening
  another Page waits `SAVE_WAIT_MS` for the save, which then goes on behind it
  (edits that can't be saved by then are kept in `conflicts/`, and a toast
  says where); the Page being saved opens again only once it is. Either
  conflict choice first keeps the side it drops in the Space's data folder
  (`conflicts/`). The banner's Compare `gd`, Reload `gR` and Keep `gK`
  (keys only while it shows, through the editor's `conflictKey` facet) are
  `lib/app/conflict.ts`: Compare puts the disk's text against the editor's
  (`diff_texts`, slate-core's line diff) in `ReviewStore.comparing`, which
  REVIEW shows in place of the review until you choose or leave.
- **Look**: `app.css` imports `styles/` in order: `tokens.css` is the one
  token layer (Inter, bundled through
  `@fontsource-variable/inter`, for the chrome at 12/13/14/16/20 px; the
  user's font for the editor, preview and code; radii, borders, one float
  shadow, the focus ring), `base.css` the page and focus rings,
  `components.css` the shared components (`.btn`
  primary/secondary/quiet/danger, `.field`, `.toggle`, `.segmented`,
  `.panel`, `.dialog`, `.toast`, `.badge`, `.empty-state`: use them, not
  ad-hoc classes), `preview.css` the preview, chips and Help, and
  `areas.css` each area's own.
- `lib/themes.ts` passes every theme through `legible` (text tokens nudged
  to 4.5:1), checked by `lib/contrast.test.ts`.
- **Settings** (`lib/Settings.svelte`, `SPC ,` or ⌘,) is a section list
  (`SECTIONS`) and grouped `SettingRow`s, with search and Reset to
  defaults; `lib/ModelSetting.svelte` is Search's embedder model picker
  (six models with size and dimensions, ✓ when downloaded, · active;
  Download behind a `semantic-progress` bar, Delete behind a second
  click; switching re-embeds every Page);
  its Help section is `lib/help/Help.svelte` (`SPC ?`, F1; `?` in a view
  opens Reference: keys) over `docs/help/*.md`, bundled with `?raw`
  (`lib/help/topics.ts`: headings, search, `MOVED` for the topics that
  went). `lib/help/helpKeys.test.ts` checks every key Help names against
  the action registry, that each feature page names at most five, that
  only ⌘ shortcuts use Mac glyphs (`lib/platform.ts` `keysHere` writes them
  as Ctrl+… on Linux and Windows), and that Words (`15-words.md`) defines
  the glossary's terms and the key notation.
- `lib/tips.ts` holds the pills' tooltips (`stepTip`: what a step does,
  naming no agent; `chipTip`), used by the Board and TODAY;
  `Tooltips.test.ts` checks every pill there and in WRITE's header has one.
- `lib/FileToProject.svelte` is `f`'s project picker (BOARD sidebar, Board
  card, WRITE Files list, the palette). Component tests sit beside
  components as `*.test.ts` **The agent runner** (`lib/agent/`, an
  alternative to Copy for agent, which stays): `agents.svelte.ts`
  (`AgentStore`: runs, streamed output, presence and agent activity, read
  every 5 s; `pageBadge` the badge rule; `SPC a a` / `⌘↵` / `SPC a
  s` / `SPC a p`), `stream.ts` (stream-json lines, and T3 Code's one
  JSON line, as readable output),
  `AgentPanel.svelte` (the bottom panel), `AgentSettings.svelte` (Settings →
  Agents with Connect, `StepSettings.svelte`'s Steps table: each sw step's
  agent and model, and `ModelPicker.svelte` per agent: the discovered
  models with Refresh, free-text when a list can't be found; every
  Settings row is `SettingRow.svelte` or the `.setting-*` classes: a
  control too wide to sit beside the text goes below it),
  `PresenceBadge.svelte` ("Claude · working" / "· waiting",
  else "· edited 2m ago", on cards, ticket rows, the Page header;
  TODAY lists sessions), `RunButton.svelte`
  (WRITE header's "Run ▸ <step>" split button and menu, from `next_step`),
  `RunOptions.svelte` (Run with options…, `SPC a o`: a plan's tickets,
  mode, max at once, agent and session, each at its best, keys
  `runOptionsKeys.ts`; `ticket_run_options` / `agent_run_options`),
  `SessionChip.svelte` and `Sessions.svelte` (a plan's sessions: Resume
  here, Open in terminal, Make current, Forget, View conversation; every
  action a button and a key), and `lib/sidebar/AgentsList.svelte` (BOARD
  sidebar's Agents tab, `live_sessions`). Every shortcut added must also be
  a button running the same function. Send answers is the grill action
  `send-answers` (`<c-cr>`).
- **Toasts** (`lib/toasts.svelte.ts`, `lib/ToastStack.svelte`) are every
  error and notice: `ctx.report` is `toasts.error` (role alert; null clears
  errors), `notice` is `toasts.info` (role status "Notice"); stacked bottom
  right, de-duplicated, at most four.
- **Updates** (`lib/updates.svelte.ts`, `lib/UpdateSettings.svelte`): the
  notice that stays until it is answered, and Settings → Updates.
- **Quick capture** is `lib/QuickCapture.svelte` (⌘⇧Space, or the app's
  `quick-capture` event; the fake's `backend.quickCapture()`). Settings →
  Notifications edits `[notifications]`. Settings → Search is
  `lib/SemanticSetting.svelte` (talks to the app itself: `semantic_status`,
  `enable_semantic` with its `semantic-progress` bar, `disable_semantic`;
  the fake's `options.semantic`, `backend.semantic`, `SEMANTIC_OFF`).
- **REVIEW** is `lib/review/` (`reviewStore.svelte.ts` `ReviewStore` as
  `ctx.review`; `Review.svelte` the diff with the hunk float and History;
  `rows.ts` side-by-side/inline rows with word highlights from
  `lib/diff.ts`; `keys.ts` the hunk/file/history key tables) and
  `lib/sidebar/ReviewSidebar.svelte` (Changed / History, Push). Code
  reviews are `lib/review/code/`: `codeStore.svelte.ts` `CodeStore` as
  `ctx.code` (the entries, the one open, the file, hunk and line in hand,
  the folds and gaps, the review's Page, the comment box and its drafts;
  edits go one at a time, and when the Page changes outside only it is
  read again), `CodeReview.svelte` (loaded the first time one opens; shown in
  `Review.svelte` while one is open and no commit or Conflict Compare is
  over it), `FileList.svelte`, `CodeFileDiff.svelte` a file,
  `CodeRows.svelte` its rows, inline or side by side (`code.split`; from
  `rows.ts`, drawn in parts near the screen by `Lazy.svelte`; comments stand
  between parts, always drawn), `CodeText.svelte` a line's text,
  `highlight.svelte.ts` its colours (the preview's Shiki, by extension, a few
  lines at a time once a file is drawn; a big file stays plain),
  `segments.ts` which rows show, how high they are and which line each is (a
  line is always counted by its inline row; `pairOf` is its row side by side),
  `threads.ts` where each comment shows (`threadsOf`: by core's `anchors`, one
  made since the review was opened by its commit and quote), `Threads.svelte`,
  `Thread.svelte`, `CommentBox.svelte` (`nit.ts`: its `NBD:`) and `Viewed.svelte`, `keys.ts`.
  `approval.svelte.ts` (`code.approval`) is Approve, with what the user was
  shown when they asked, `Approve.svelte` its question over open comments.
  `round.svelte.ts` (`code.round`) is the range shown, since the last review or
  whole, and the place in it that is kept from one to the other.
  `findings.ts` (`code.findings`) is check's findings: which wait, Keep and
  Dismiss; `FileList.svelte` links to its report.
  `commits.svelte.ts` (`code.commits`) is By commit: the commits, which are
  open, and the files of those, which are then `code.files` (one list over the
  commits, so keys, folds and boxes work on it as by file; `code.keyOf` tells
  the same file of two commits apart). A commit is read when it is opened; the
  keys open the next one. `CommitList.svelte` draws them. Whether it is on is
  kept in the settings (`CodeDeps.setByCommit`).
  `hovers.svelte.ts` (`code.hovers`) is hover: it has the servers started and
  stopped, asks once a symbol when the mouse rests on it, and says once what
  is missing. `symbol.ts` finds the word under the mouse and its column,
  `HoverTip.svelte` draws the answer as text. By commit, a file is asked about
  only when it reads as it does at the last commit.
  `definitions.svelte.ts` (`code.definitions`) is go to definition: the symbol
  in hand for `gd`, and the files opened, each from the one before.
  `FileView.svelte` draws one (`partsOf` in `segments.ts`, `Lazy.svelte`) over
  the review, which stays mounted under it, only unseen, so Back has nothing to
  put back; `keys.ts`' `FILE_KEYS` run while one is open.
  `styles.svelte.ts` (`code.styles`) is the style: Diff, all of the above,
  Hunks or Tour. All go by the store's file, hunk and row in hand, so a switch stays
  there; `choose` is the user's choice, which the settings keep as the last
  used (`CodeDeps.opensIn`, `styleUsed`), `show` only goes there (`f`).
  `hunks.svelte.ts` (`code.hunks`) is Hunks: every change of `code.files` in the
  order of `order.ts` (source, tests, docs, told from the path), the one in
  hand, the verdicts (in memory by Page and last commit, a hunk known by its
  path, place and text), undo and the summary. The store's moves go through it
  while it shows. `HunksView.svelte` draws one hunk with `CodeRows.svelte`, given
  the lines `around` it (`aroundHunk` in `segments.ts`), under `HunkStrip.svelte`;
  `HunksSummary.svelte` is after the last. A saved comment goes on to the next
  hunk (`commented`).
  `tour.svelte.ts` (`code.tour`) is Tour: its `stops` are the steps, each with
  its hunks of `code.hunks`, then those in none. `hunks.all` follows that order,
  and `hunks.groups` is what shows by file: the hunk in hand, or a step's.
  `TourView.svelte` has what a step says (`prose.ts` splits it, `Prose.svelte`
  draws it as text only) beside its changes; `HunkFile.svelte` (one file's),
  `Bar.svelte` and the summary are both styles'.
  `tourWriter.svelte.ts` (`code.writer`) is a tour that another model writes:
  being written or failed, each failure told once, and **Write the tour**, which
  the Tour shows when there is none. It does nothing while the builder writes
  them. A tour that changed on the Page (`ReviewPage.tour_mark`) is read again
  with no new commits, and what is in hand stays.
  `changes.svelte.ts` (`code.changes`) is Request changes: `RequestChanges.svelte`
  its box, and `CopyPrompt.svelte` (in `Review.svelte`, as the code review is
  closed by then) the prompt when no agent was started.
  `ctx.reviewCode(path)` opens one from anywhere.
- **Pipeline and stack** are `lib/plan/PlanViews.svelte` (the Board's
  `i`/`s`, filling the view like a grill round; `plan_pipeline`,
  `plan_stack`), the repo status line on ticket cards and stack rows is
  `lib/plan/repo.ts` (`repoBits`) over the `repo_status` command (async,
  cached ~20 s per ticket in `app/src/repo.rs`'s `RepoStatusCache`; the
  Board asks after each read and never waits), and
  `lib/plan/JiraBadge.svelte` is the Jira badge. The fake answers
  `repo_status` from `options.repo`.
- **INSIGHTS** is `lib/insights/` (`insightsStore.svelte.ts` `InsightsStore`
  as `ctx.insights`: range, Space, tile, drill-down, and the actions keys
  and clicks share; `Insights.svelte` the six tiles or one drilled into with
  its items; `Bars.svelte` the inline SVG bar chart; `format.ts` dates and
  each chart's text equivalent; `keys.ts` the key tables) and
  `lib/sidebar/InsightsSidebar.svelte` (dashboards, range, Spaces). `SPC t
  w` (`weekly-review`) is `weeklyReview` in `lib/app/commands.ts` (also
  INSIGHTS' Weekly review button and sidebar row). The fake answers
  `insights` from `options.insights` (else `emptyInsights`) and writes
  `weekly_review`'s page itself. Gitsigns and the blame on the cursor line
  are `lib/gitsigns.ts` (the Editor's `git` prop, from
  `page_head`/`page_blame`).
- **The window** (`lib/app/`): `App.svelte` is markup only; it makes one
  `AppWindow` (`window.svelte.ts`: the Space, the open Page as `session`,
  mode, sidebar, zen, overlays, menus, jump list, the shared stores,
  opening Pages, `setMode`, the layout toggles, picker and prompt,
  settings, `outsideChanges`). Beside it: `pageInfo.svelte.ts` (`w.info`:
  git state, gitsigns, open counts, grill round, backlinks of the open
  Page), `leaderHandlers.ts` (what each leader action and global shortcut
  does; a new leader action is the Rust variant plus its handler here),
  `keyRouting.ts` (`keydown` through `routeKey`, panes), `menus.ts`
  (`leaderKeysOf`, the menus), `commands.ts` (agent runs, the palette's
  extra commands, weekly review, history, images), `overlays.ts` (quick
  capture, move to project, Harpoon menu, switcher), `conflict.ts` (the
  conflict banner's Compare, Reload and Keep), `spaces.ts`
  (choosing, adding, creating Spaces), `contexts.ts` (the `ctx` sidebars
  and mode views get), `mount.ts` (start-up reads and event listeners),
  `WriteHeader.svelte` and `MissingSpace.svelte`.
- `lib/api.ts` keeps `invoke`, the event names and the `api` object; the
  command types are in `lib/types/` by area (settings, agents, pages,
  history, board, insights), re-exported from `api.ts`.
- The Board is `lib/plan/Board.svelte` with `BoardColumn.svelte`,
  `BoardCard.svelte` and `BoardFilters.svelte`.
- UI test fakes: `app/ui/src/test-fakes.ts` is the entry (`fakeBackend`
  and re-exports) over `test-fakes/`: `defaults.ts` (settings, catalog,
  `FakeOptions`, insights, semantic), `rules.ts` (stand-ins for the core's
  rules: `fakeCards`, `fakePageCard`, `fakeQuestions`, frontmatter edits),
  `state.ts` (one backend's state), and `pages.ts`, `history.ts`,
  `board.ts`, `agents.ts` (each area's commands). BOARD's tests share
  `Plan.fixture.ts`.

## The action registry (`app/ui/src/lib/actions.ts`)

- The action registry: every keyed action (id, label, keys read from the
  leader data and each view's key table, never retyped) and where it is
  clicked. `runAction` runs a leader/global handler or presses a view's key;
  `press.ts` sends a key from a click so clicks and keys share one code
  path; `KeyHints.svelte` makes footer hints buttons; `ContextMenu.svelte`
  is the one right-click menu.
- `actions.test.ts` fails if a keyed action has no click place or a
  `data-action` names no action. `docs/actions.md` is the audit

## Config, session and where slate keeps things

- Settings (`[appearance]`, `[editor]`, `[preview]`, `[startup]`, `[keys]`,
  `[agents]`, `[notifications]`, `[history]`, `[semantic]`) live in the same
  `config.toml` as the Spaces (`core/src/settings.rs`); saving either keeps
  the other. Read-modify-writes of `config.toml` hold the config dir's
  `.lock`.
- The session (open windows → Space + Page + app mode) is `session.toml`
  beside it (`core/src/session.rs`).
- `core/src/dirs.rs` (`Dirs`, held by `SpacesConfig`) is the one place that
  decides cache vs data: the cache root `~/Library/Caches/slate`
  (`SLATE_CACHE_DIR`) holds only what rebuilds (each Space's `search/` and
  `semantic/` in `cache_dir`, `.models`, `.presence`); the data root
  `~/Library/Application Support/slate` (`SLATE_DATA_DIR`) holds what you'd
  want back (each Space's `trash/`, `conflicts/` and `review.json` in
  `data_dir`, `runs/` and `.plugin`, slate's copy of the sw plugin,
  dot-named so no Space's folder can be it). `Dirs::migrate` moves an older slate's durable
  files out of the cache without overwriting; `main.rs`'s `config()` runs
  it on every start of the app and `slate mcp`. See "What slate keeps
  outside a Space" in the format doc.

## Install

- `make install`: release build, `slate.app` into `APP_DIR`
  (`/Applications`), `slate` linked into `BIN_DIR` (`~/.local/bin`);
  `make uninstall`. Install and uninstall refuse an empty
  `APP_DIR`/`BIN_DIR`, a `slate.app` that isn't slate's bundle
  (`dev.slate.app`), and (install) a `slate` in `BIN_DIR` that isn't a link.
  `make test-install` (`scripts/test-install.sh`) runs both on temp dirs
  (builds a release; `SKIP_BUILD=1` reuses one). Not part of `make check`.
