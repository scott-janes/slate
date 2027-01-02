# Testing

The commands and seams are in AGENTS.md; this is the detail.

## Rust

- No test asks GitHub for an update. The core's update tests
  (`core/tests/update.rs`) answer `curl` from a folder;
  `app/tests/update.rs` runs the real `slate update` in a temp home against
  a server on `127.0.0.1`, with a key made for the test.
  `SLATE_UPDATE_URL`/`SLATE_UPDATE_KEY` point it there, which only a build
  with slate-core's `fake-updates` feature honours (the app's
  dev-dependency turns it on): a slate people run can't be sent elsewhere.
- Test first, through public interfaces; expected values are literals or
  format-doc examples. Every format rule in `space-format/` has a parser
  test on that document's example (its `#### Example:` blocks are
  fixtures; `example(id)` finds an id in any of its files, and
  `core/tests/format_doc.rs` keeps ids unique and every file in the index).
- Core tests build Spaces in temp dirs with `TempSpace`
  (`core/tests/support`): one or several Spaces, their config and home.
- Mock only the clock, UID randomness (`UidSource`), the embedder
  (`FakeEmbedder`; `SLATE_EMBEDDER=fake` in a build with slate-core's
  `fake-embedder` feature, which the app's dev-dependency turns on), watcher
  timing (`ManualTiming`), `gh`, `opencode` and the other agent CLIs (at
  the `CommandRunner`: `FakeRunner`'s fixed answers, or `sequence` — one
  answer per call, for a poller that asks again), the
  Trash (`cleanup::Trash`: a fake that moves files into a temp folder), and
  Tauri `invoke`. Never the core's own
  modules or the filesystem (use temp dirs). Tests run git for real in temp
  repos; model discovery runs its stub CLIs (shell scripts on a temp
  `PATH`) the same way. No test loads or downloads the real embedding model.
- A tour's writer is no seam: `app/src/app/tests/tours.rs` (unix) puts a shell
  script called `claude` on the `AgentEnv`'s `PATH`, which notes how it was
  started and answers what the test says. The prompt, the command line and the
  answers that are taken are core's (`core/tests/code_review_tour_writer.rs`),
  where nothing runs.
- The fake language server (`core/tests/support/fake_lsp.rs`, slate-core's
  `fake-lsp` program) speaks the protocol over stdio and answers from a JSON
  file; it can also crash, hang, send garbage or ask first. It is in
  slate-core, as cargo gives tests the path of their own package's programs
  only, and every program of the app's package would be bundled.
  `core/tests/lsp.rs` starts it for real, as the user's command for
  rust-analyzer, and checks that none is left. It holds a lock while it runs
  and logs what it is told. No test starts a real language server: their
  quirks are `manual-checks.md`'s.
- Tests never touch the real home: set `SLATE_CONFIG_DIR` and `HOME` to temp
  dirs (`SpacesConfig::with_cache_root`/`with_data_root`, or
  `SLATE_CACHE_DIR`/`SLATE_DATA_DIR`; the stdio harness unsets both unless
  a test sets them). Creating a Space runs the real `git init`, on temp
  dirs. `SLATE_TODAY=YYYY-MM-DD` fixes `slate mcp`'s clock; the core takes
  `today` as an argument.
- MCP stdio tests (`app/tests/mcp_stdio/`) spawn the real `slate mcp` and
  speak JSON-RPC; every MCP tool has at least one. `integrity.rs` opens,
  builds the Board, searches and reads through MCP a copy of
  `app/tests/fixtures/space/` and asserts no byte changed and no file or
  folder came or went. Two more integrity tests cover the rest of opening
  it: `app/src/app/tests/integrity.rs` (the app's open path with its real
  watcher, every batch noted in `AutoCommit` and flushed, over the fixture
  as a git repo: no byte, folder or commit) and `ui/src/integrity.test.ts`
  (each fixture Page opened in the window's page session over the fake
  backend writes nothing). Only the Tauri runtime between them is untested.
- Card edits (status, done, priority) are tested for touching only their
  own line.
- The sw plugin (`plugin/`): `app/tests/plugin_bundle.rs` checks that the
  app bundle carries it and that its version is slate's; `make check` runs
  `scripts/plugin-check.sh` over it (manifest, skill names, adapter
  boundaries, cross-links).
- "Set up my server": `core/tests/server.rs` runs the script with `sh` and a
  stand-in `docker`; `app/src/app/tests/own_server.rs` runs an SSH server in
  the test and syncs through it with the system's `ssh`. After changing
  `server/setup.sh`, try it on real Docker: `SLATE_TEST_SERVER='<address>
  <user> <password>' cargo test -p slate --bin slate a_real_server --
  --ignored`, with a server to spare (`docker:dind` with `sshd` will do).
- `make bench` is in `bench.md`; it is not part of `make check`.

## UI

- Component tests sit beside components as `*.test.ts` and fake `invoke`
  with `mockIPC` through `fakeBackend` (`app/ui/src/test-fakes.ts`, the
  rest in `test-fakes/`). A code review is a Page with `review_head:` in a
  project `_config.md` has `Code review` on for; `options.codeReviews` is
  what its files were and are, `options.codeComments` what is said about them
  (one starting `check: hard: ` is a finding of check's, whose report is a
  `type: review` Page with that `ticket:`);
  `options.codeCommits` is its commits and what each changed, and
  `options.codeTours` the steps of its tour (`options.codeTourRuns`: how one
  that another model writes stands; send `code-tour` when a test changes it); one opens in Hunks
  unless the settings say Diff (`diffSettings()`), or in Tour over 300 lines;
  `options.changesHeld` is why Request changes starts no agent,
  `options.codeRounds` what changed since the last round and its commit, and a
  comment's `now` where slate-core follows its line to;
  `options.codeServers` is what opening it says of the language servers (and of
  a checkout that couldn't be made) and
  `options.codeHovers` and `options.codeDefinitions` what they say of a symbol;
  jsdom has no layout, so a test of those sets `document.caretPositionFromPoint`;
  to answer as an agent would, change `backend.codePages` and send a change of
  the review's Page with `outside`.
- The fake keeps Pages per Space (`spacePages`, `pagesOf`) and refuses Page
  commands for a Space the window no longer shows; `backend.outside({...},
  space?)` writes Pages as Claude would and sends the `page-changes` and
  `space-changes` events. Writing `backend.pages` directly is a change the
  watcher hasn't reported yet.
- Rough stand-ins over the fake's Pages (`fakeCards`, `fakeQuestions`; its
  today is 2026-12-24), whose real rules are tested in Rust: the Board
  (`fakePageCard` for Page cards, `set_page`, `add_card`), plans,
  Today, todos (`todos`, `add_todo`, `push_todo`, `delete_todo`,
  `make_plan`), plan (`add_ticket`, `add_grill_round`, `cycle_state`), Card
  and grill commands (`grill_round`, `answer_grill`, `reopen_grill`,
  `rephrase_grill`), templates (`templates`, `create_from_template`,
  `create_template`), `backlinks`, `search` (every word in the Page, the
  last as a prefix; the first line with the most words), pins (`pins`,
  `pin_page`, `set_pins`; `options.pins`, `backend.pins`; a moved or deleted
  Page's pin follows), `copy_link` (uids `fake0001`, …), `copy_for_agent`,
  `open_link`/`open_external` (calls only), `save_settings`'s key checks
  (`fakeKeysProblem`) and the settings view's leader actions and reserved
  shortcuts (`fakeCatalog`).
- `backend.hold(cmd)` keeps a command in flight and `backend.fail(cmd,
  error)` makes it fail (null stops). Quick capture: `backend.quickCapture()`.
  Semantic: `options.semantic`, `backend.semantic`, `SEMANTIC_OFF`.
  Search's "Indexing…": `backend.indexing(on)` (what `search_indexing`
  answers). Repo
  status: `options.repo`. Insights: `options.insights` (else
  `emptyInsights`); the fake writes `weekly_review`'s page itself.
- Drive the editor as a user would (keyboard, or `view.dispatch` for typed
  text); don't test CodeMirror internals or pixels. Mermaid needs real
  layout, so tests `vi.mock("mermaid")`; Shiki runs for real. jsdom has no
  layout, so Vim's visual `j`/`k` misbehave there (select lines with `ip`
  or a count + `G`), and Vim's `/` prompt reads Enter by `keyCode` (send it
  with `fireEvent.keyDown`).
- `actions.test.ts` fails if a keyed action has no click place or a
  `data-action` names no action; `lib/contrast.test.ts` checks every theme.
- No full-GUI end-to-end tests (Tauri's WebDriver doesn't support macOS):
  agents can't see the window, so verify through tests and `make app`.
