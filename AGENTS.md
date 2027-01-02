# slate

Local markdown app (macOS, Linux, Windows) over a Space (a folder of markdown files) with a
`slate mcp` stdio server for Claude. The remote is `origin`
(github.com/scott-janes/slate). Never commit to `main`: each ticket
is its own branch (stacked on its blocker's), merged into `main` by pull
request. Push and open PRs only when asked; never merge one yourself.

## Read first

- `docs/space-format/index.md`: the contract for everything in a Space,
  split into one file per area. Read the index, then the file for what you
  are parsing or writing; its `#### Example:` blocks are test fixtures.
- `docs/architecture.md`: each module in detail (what this map only names).
- `docs/testing.md`: the test seams, the UI fake backend, jsdom caveats.
- `docs/actions.md`: the audit of every keyed action and where it is clicked.
- `docs/bench.md`: `make bench` and its budgets.
- `docs/manual-checks.md`: what to try by hand on each system before a release.
- `docs/releasing.md`: making a release, and the key that signs updates.
- `docs/help/*.md`: the in-app Help, bundled into the UI.
- Module doc comments (`//!` at the top of each Rust file) say what a file
  owns; read them before changing it.

## Module map

Three crates and a UI. The core knows nothing about Tauri or MCP; the app
and MCP are thin layers over it.

**`core/` (slate-core)**, all logic, one file per concept:
- Spaces and Pages: `spaces.rs` (config, `SpacesConfig`), `pages.rs`,
  `dirs.rs` (cache vs data roots), `durable.rs` (writes that survive a power
  cut, and what needn't), `session.rs`, `settings.rs` (settings,
  `Keys`, leader actions), `templates.rs`, `links.rs` (`slate://`, UIDs,
  `locate`), `wiki.rs` (wiki links, `LinksGraph`), `mentions.rs` (unlinked
  mentions, "link it"), `pins.rs`, `assets.rs`
  (images), `filing.rs`, `capture.rs`, `format.rs`.
- Cards and boards (the UI and MCP say **task** for a line Card and
  **card** for a Page card): `cards.rs` (line Cards), `page_cards.rs` (Page cards,
  the Board rule), `status.rs` (`status:`/`stage:`, old `state:`),
  `lifecycle.rs` (the header's type and stage pills), `rollup.rs` (a plan card's tickets, grouped), `in_progress.rs` (the
  in-progress guard: one ticket of a plan building at a time), `board.rs` (the Board, Today), `todos.rs`, `plans.rs`
  (`plans/`: a plan's tickets and a round made in one call),
  `grill.rs`, `grill_wait.rs`, `pipeline.rs`, `claude.rs` (Copy for agent).
- Change and history: `watcher.rs`, `history.rs` (git, `AutoCommit`; `history/remote.rs`: sync; `history/own_server.rs`; `history/private.rs`: projects kept on this computer; `history/on_top.rs`: a claim's commit, made beside the working files; `history/settle.rs`: a merge's conflicts over a claim; `history/batch.rs`: many objects read at once; `history/lists.rs`; `history/everything.rs`: all that waits, committed for a sync asked for), `server.rs` ("Set up my server": Forgejo on the user's server, `server/setup.sh`),
  `diff.rs` (the only line diff), `review.rs` (REVIEW; `review/look.rs`: what it goes by, `review/shared.rs`: the lists of reviewed Pages in a Space, `review/gate.rs`), `code_review.rs` (code reviews: which Pages wait for one, opening it; `code_review/page.rs`: the comments on a review's own Page, `code_review/edits.rs`: finding, making and changing it, `code_review/approve.rs`: Approve, `code_review/report.rs`: check's report, `code_review/changes.rs`: Request changes, `code_review/anchor.rs`: where earlier rounds' comments are now, `code_review/commits.rs`: by commit, `code_review/tour.rs`: the tour its build wrote, `code_review/tour/`: one written by another model (`job.rs`, `prompt.rs`, `answer.rs`), from the builder's notes (`code_review/notes.rs`), `code_review/settings.rs`: `[code_review]`, `code_review/checkout.rs`: the checkout a language server reads, `code_review/worktree.rs`: making one, and removing it on Approve), `lsp.rs` (language servers, for hover and go to definition in a code review; `lsp/table.rs`: which there are, `lsp/client.rs`: talking to one, `lsp/definition.rs`: where a definition is), `code_diff.rs` (what two commits of a project's repo differ by; `code_diff/commits.rs`: a range commit by commit, `code_diff/file.rs`: one file at a commit), `git.rs`, `repo_status.rs`, `project_map.rs` (the
  `_config.md` table),
  `runner.rs` (every program runs through `CommandRunner`), `platform.rs`
  (`Os`: what differs between macOS, Linux and Windows when slate starts
  programs), `launcher.rs` (`slate` in `~/.local/bin`).
- Search: `search.rs` (tantivy), `semantic.rs` (vectors, `Embedder`),
  `embedding.rs` (the embedder models).
- Agents: `agents.rs` (the runner's rules, no processes;
  `agents/terminals.rs`: the terminals per system, `agents/apps.rs`: the
  agents' own apps, `agents/tour_writer.rs`: the command line of a tour's writer), `ticket_runs.rs`
  (the Ticket Run Plan: a plan's parallel or continuous run, what to start), `start_run.rs`
  (a step sent to another computer: its prompt, and MCP's `start_run` there), `claim.rs`
  (which computer builds a ticket), `worktrees.rs`
  (a ticket's own git worktree, for Build in a worktree), `sw_plugin.rs`
  (slate's copy of the sw plugin it ships, `refresh()`), `run_project.rs`
  (where a run starts, or asking for the project and repo), `runs.rs` (run
  log), `cleanup.rs` (a done plan's sessions cleaned up, `Trash`), `transcript.rs`, `presence.rs`, `activity.rs` (agent activity:
  working / waiting, set by `slate hook` and headless runs).
- Updates: `update.rs` (`latest.json`, versions, signatures;
  `update/app.rs`: how the app is updated and what that closes,
  `update/server.rs`: a server's slate replaced).
- Also: `insights/` (INSIGHTS and the weekly review), `notify.rs`,
  `clock.rs`, `sync.rs` (`Locked`: lock without `unwrap()`).

**`mcp/` (slate-mcp)**: `lib.rs` the rmcp server, one function per tool;
`types.rs` and `making.rs` the tools' argument and result types; `given.rs` what `write` may replace; `sync.rs` syncing where no app runs.

**`app/` (the `slate` binary)**: `src/main.rs` (no arguments: the app;
`slate mcp`: the server).
- `src/app/` the desktop app: `mod.rs` (`State`, event names, helpers),
  `commands/` (the Tauri commands, one file per area), `windows.rs`,
  `window_space.rs` (`WindowSpace`: every Page command and write),
  `writes.rs` (writes off the main thread, in turns),
  `spaces.rs`, `watch.rs` (watchers, routing changes to windows),
  `history.rs`, `code_review.rs`, `review_run.rs` (Request changes' run), `lsp.rs` (code reviews' language servers), `sync.rs` (a Space and its remote), `own_server.rs` ("Set up my server"), `updates.rs` (the app's updates), `board.rs`, `links.rs`, `settings.rs`, `capture.rs`,
  `agents.rs`, `ticket_runs.rs` (plans' parallel and continuous runs under way),
  `tour.rs` (code reviews' tours written by another model), `sweep.rs` (merged worktrees removed, and approved reviews'), `cleanup.rs` (done plans'
  sessions cleaned up), `claims.rs` (a Build's ticket claimed before it starts),
  `setup.rs` (`run`), `tests/`.
- `src/get.rs` (`slate get`), `src/connect.rs` (`slate connect`): setting up
  a computer with no app; `src/update.rs` (`slate update`); `src/sync_here.rs` (`slate pull`, `slate push`, only in the slate with no app); `src/server_login.rs` asking a server over SSH.
  Built without the `desktop` feature, `slate` is only the commands: the one
  for a server (`scripts/build-server.sh`, `scripts/install-server.sh`).
- `src/agent/` runs agents (`process.rs`, `ask.rs` (one question, for a tour's writer), `env.rs` (where they are, Connect's fixes), `runs.rs` + its `runs/poll.rs`
  for a live t3 run, `connect.rs`, `models.rs`, `sw_install.rs`);
  `src/ssh.rs` slate's SSH client; `src/semantic.rs` semantic search state; `src/repo.rs` repo status cache.
- `tests/mcp_stdio/` the MCP stdio tests (they spawn the binary) and the
  integrity test; `tests/fixtures/space/` its fixture Space.
- `package.json`: pnpm project for the UI and the Tauri CLI
  (`pnpm tauri …`; there is no global tauri CLI). `tauri.conf.json`,
  `capabilities/`, `icons/` sit beside it.

**`app/ui/src/` (Svelte 5, TypeScript, Vite, Tailwind v4, CodeMirror 6 +
Vim)**:
- `App.svelte` is markup only; `lib/app/` is the window: `window.svelte.ts`
  (`AppWindow`, the window's state), `keyRouting.ts`, `leaderHandlers.ts`,
  `pageInfo.svelte.ts`, `menus.ts`, `commands.ts`, `overlays.ts`, `mount.ts`.
- `lib/api.ts` is the only place that calls `invoke`; types in `lib/types/`;
  `lib/platform.ts` is what differs per system (keys written `⌘P` show
  through `keysHere`).
- `lib/views.ts` the views loaded the first time they open;
  `lib/pageSession.svelte.ts` the open Page (autosave, conflicts);
  `lib/keys.ts` + `lib/keymap.ts` key routing and key tables;
  `lib/actions.ts` the action registry; `lib/modes.ts` the app modes.
- Per area: `lib/picker/`, `lib/sidebar/`, `lib/plan/` (the Board, BOARD mode),
  `lib/today/`, `lib/grill/`, `lib/review/` (`code/`: code reviews), `lib/insights/`, `lib/agent/`,
  `lib/help/`; `lib/themes.ts` and `app.css` (which imports
  `styles/`: tokens, base, components, preview, areas) are the look.
- `test-fakes.ts` + `test-fakes/`: the fake backend the UI tests use.

**`plugin/` (the sw plugin)**: the workflow skills (`/sw:grill`, `/sw:build`,
…) slate ships. `.claude-plugin/` (the `sw` plugin in the `slate`
marketplace, its version = slate's), `skills/`, `README.md`. The app bundle
carries it (`tauri.conf.json` resources); `scripts/plugin-check.sh` guards
it in `make check`.

## Commands

- `make check`: file sizes, the sw plugin (`scripts/plugin-check.sh`), what
  CI skips (`scripts/ci-changes-test.sh`), the server install
  (`scripts/install-server-test.sh`), a release's list of updates
  (`scripts/latest-json-test.sh`), fmt,
  clippy (`-D warnings`), cargo tests, then
  `pnpm check` (svelte-check) and `pnpm vitest run` in `app/`. Must be green
  before every commit. Installs `app/node_modules` if missing.
- `make server-check`: clippy and tests of the slate with no app (in `make
  check`).
- `make test` · one test: `cargo test -p slate-core <name>` · MCP:
  `cargo test -p slate --test mcp_stdio` · UI:
  `cd app && pnpm vitest run ui/src/App.test.ts`.
- `make dev`: the app with hot reload. `make app`: `pnpm tauri build
  --debug` into `target/debug/bundle/` (`macos/slate.app` on macOS). Agents can't see the
  window: verify through tests and that the build succeeds.
- `make bench`: timings on a generated 10k-Page Space (`docs/bench.md`).
  Not part of `make check`.
- `make version V=<X.Y.Z|patch|minor|major>`: sets slate's version in
  every place it is written (the crates, `app/package.json`,
  `tauri.conf.json`, the sw plugin's `plugin.json`) and `Cargo.lock`.
- `make install` / `make uninstall`: never with the real dirs from an
  agent; `make test-install` runs both on temp dirs.

## Rules

- Test first, through public interfaces; expected values are literals or
  format-doc examples. Core tests build Spaces in temp dirs with
  `TempSpace` (`core/tests/support`).
- Mock only the clock, UID randomness, the embedder, watcher timing, `gh`,
  `opencode`, language servers (the `fake-lsp` program), the Trash (`cleanup::Trash`) and Tauri `invoke`. Never the core's own modules or the filesystem.
- Tests never touch the real home, config, cache or data: set
  `SLATE_CONFIG_DIR`, `HOME` (and `SLATE_CACHE_DIR`/`SLATE_DATA_DIR`) to
  temp dirs. `SLATE_TODAY` fixes the clock.
- Every core write from the app goes through `WindowSpace` (`wrote`/
  `removed`) so the watcher marks it as slate's own. A command that writes
  waits for the disk: `#[tauri::command(async)]` on `on_space_writing`.
- No source file (`.rs`, `.ts`, `.svelte`, `.css`, `.js`) over 1,000 lines
  (`scripts/file-size.sh`, tested by `scripts/file-size-test.sh`); aim for 800.
  Split by area; `scripts/file-size-allow.txt` is for generated files and
  fixtures only, each with a reason.
- No `unwrap()` on locks or IO outside tests: return the error, or
  `locked()` (`slate_core::sync`) for a `Mutex`.
- Shiki and Mermaid stay dynamic imports, out of the main chunk; Settings,
  Help, REVIEW and INSIGHTS load only through `lib/views.ts`. Start-up
  vendors get chunks of their own (`app/ui/src/lib/chunks.ts`), so the
  build has no 500 kB warning; list only packages loaded at start-up.
- Every keyed action is also a button running the same function
  (`actions.test.ts` checks it). A new leader action is a `LeaderAction`
  variant in `core/src/settings.rs` plus its handler in
  `lib/app/leaderHandlers.ts`. A new Tauri command goes in its area's
  `commands/` file and in `setup.rs`'s `generate_handler!` list.
- Use the shared CSS components in `styles/components.css` (`.btn`, `.field`, `.panel`,
  …), not ad-hoc classes. Every error and notice is a toast.
- A workflow skill never edits `plugin/` unless the plan it is building is
  about the skills. `plugin/.claude-plugin/plugin.json`'s `version` is
  slate's workspace version (`app/tests/plugin_bundle.rs` checks it).
- Commits: `TICK-NNN: <what>`. Branches: the ticket's `branch:`, else
  `feat/<plan>-NN-<topic>` (`fix/` for a bug). Work outside a ticket gets a
  short branch of its own (`chore/<what>`).
