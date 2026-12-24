# slate

Local macOS markdown app over a Space (a folder of markdown files) with a
`slate mcp` stdio server for Claude. Local-only repo: commit straight to
`main`, never push.

## Where things are

| Read | When |
|---|---|
| `docs/space-format.md` | Before parsing or writing anything in a Space. It is the contract; its `#### Example:` blocks are test fixtures |
| `core/` (slate-core) | All logic. Knows nothing about Tauri or MCP. `watcher.rs` watches a Space (debounced, own writes marked via `Watcher::wrote`); its timing is a `Timing` (tests use `ManualTiming`) |
| `mcp/` (slate-mcp) | Thin rmcp stdio server over slate-core; one function per tool |
| `app/` | The `slate` binary: no arguments opens the Tauri v2 windows (one Space per window; the session is restored), `slate mcp` runs the server (no window). `app/src/app.rs` holds the Tauri commands (thin calls into slate-core through `WindowSpace`, the calling window's Space; Page commands name the Space the UI means and are refused if the window shows another) and `Windows` (which window shows which Space and Page: the session); each window's watcher sends outside changes to that window only (`emit_to`) as `page-changes` events tagged with the Space. MCP stdio tests live in `app/tests/` because they spawn the binary |
| `app/ui/` | The UI: Svelte 5 + TypeScript + Vite + Tailwind v4, CodeMirror 6 + Vim. `lib/api.ts` is the only place that calls `invoke`; `lib/themes.ts` holds every theme's colour tokens (chrome, editor, syntax, preview, code, Mermaid, chips) as `--<group>-<token>` CSS variables. The preview (`lib/Preview.svelte`) renders with markdown-it (`lib/markdown.ts`); Shiki (`lib/highlight.ts`) and Mermaid (`lib/diagrams.ts`) are dynamic imports, loaded only when a Page has such a block: keep them out of the main chunk. Card chips (`lib/chips.ts`) show in the preview and, as CodeMirror decorations (`lib/decorations.ts`, with the changed-line flash), in the editor. The user's Neovim setup (`~/dotfiles/nvim`) is the model for the editor: `lib/vimrc.ts` (Vim mappings, clipboard as the unnamed register), `lib/pairs.ts` (markdown pairs and surround), `lib/leader.ts` (leader bindings as data: a label per action; the keys come from the `[keys]` settings; an action is built once `App.svelte`'s `leaderHandlers` has a handler for it), `lib/keys.ts` (the leader and `<C-h/j/k/l>` between panes), `lib/StatusBar.svelte`. The open Page (open, autosave, outside changes, conflicts, ticks) is `lib/pageSession.svelte.ts`: a save carries the text it was based on and the core refuses it if the disk changed (shown as a conflict); either conflict button first keeps the side it drops in the Space's cache folder (`conflicts/`). Component tests sit beside components as `*.test.ts` |
| `app/package.json` | pnpm project for the UI and the Tauri CLI (`pnpm tauri …`; there is no global tauri CLI). `tauri.conf.json`, `capabilities/`, `icons/` sit beside it |

## Commands

- `make check` — fmt, clippy (`-D warnings`), cargo tests, then `pnpm check` (svelte-check) and `pnpm vitest run` in `app/`. Must be green before every commit. Installs `app/node_modules` if missing.
- `make test` · single test: `cargo test -p slate-core <name>` · UI: `cd app && pnpm vitest run ui/src/App.test.ts`
- `make dev` — the app with hot reload (`pnpm tauri dev`). `make app` — `pnpm tauri build --debug` → `target/debug/bundle/macos/slate.app`. Agents can't see the window: verify through tests and that the build succeeds.
- Settings (`[appearance]`, `[editor]`, `[preview]`, `[startup]`, `[keys]`) live in the same `config.toml` as the Spaces (`core/src/settings.rs`); saving either keeps the other. The session (open windows → Space + Page) is `session.toml` beside it (`core/src/session.rs`). Each Space's cache folder is `~/Library/Caches/slate/<space>` (`SLATE_CACHE_DIR` moves the root); a conflict's dropped side goes in its `conflicts/` folder. Read-modify-writes of `config.toml` hold the config dir's `.lock`.
- Tests never touch the real home: set `SLATE_CONFIG_DIR` and `HOME` to temp dirs (`SpacesConfig::with_cache_root` or `SLATE_CACHE_DIR` for caches). Creating a Space runs the real `git init`, on temp dirs. `SLATE_TODAY=YYYY-MM-DD` fixes `slate mcp`'s clock; the core takes `today` as an argument.

## Rules

- Test first, through public interfaces; expected values are literals or format-doc examples. Core tests build Spaces in temp dirs with `TempSpace` (`core/tests/support`).
- Mock only the clock, UID randomness (`UidSource`), the embedder, watcher timing, `gh`, and Tauri `invoke`. Never the core's own modules or the filesystem (use temp dirs).
- UI tests fake `invoke` with `mockIPC` through `fakeBackend` (`app/ui/src/test-fakes.ts`); the fake keeps Pages per Space (`spacePages`, `pagesOf`) and refuses Page commands for a Space the window no longer shows; `backend.outside({...})` writes Pages as Claude would and sends the `page-changes` event (writing `backend.pages` directly is a change the watcher hasn't reported yet), `backend.hold(cmd)` keeps a command in flight. Drive the editor as a user would (keyboard, or `view.dispatch` for typed text); don't test CodeMirror internals or pixels. Mermaid needs real layout, so tests `vi.mock("mermaid")`; Shiki runs for real. jsdom has no layout, so Vim's visual `j`/`k` misbehave there (select lines with `ip` or a count + `G`), and Vim's `/` prompt reads Enter by `keyCode` (send it with `fireEvent.keyDown`).
- Commits: `TICK-NNN: <what>`.
