# slate

Local macOS markdown app over a Space (a folder of markdown files) with a
`slate mcp` stdio server for Claude. Local-only repo: commit straight to
`main`, never push.

## Where things are

| Read | When |
|---|---|
| `docs/space-format.md` | Before parsing or writing anything in a Space. It is the contract; its `#### Example:` blocks are test fixtures |
| `core/` (slate-core) | All logic. Knows nothing about Tauri or MCP |
| `mcp/` (slate-mcp) | Thin rmcp stdio server over slate-core; one function per tool |
| `app/` | The `slate` binary: `slate mcp` runs the server; the Tauri app goes here (TICK-005). MCP stdio tests live in `app/tests/` because they spawn the binary |

## Commands

- `make check` — fmt, clippy (`-D warnings`), tests. Must be green before every commit.
- `make test` · single test: `cargo test -p slate-core <name>`
- Tests never touch the real home: set `SLATE_CONFIG_DIR` and `HOME` to temp dirs. `SLATE_TODAY=YYYY-MM-DD` fixes `slate mcp`'s clock; the core takes `today` as an argument.

## Rules

- Test first, through public interfaces; expected values are literals or format-doc examples.
- Mock only the clock, the embedder, watcher timing, `gh`, and Tauri `invoke`. Never the core's own modules or the filesystem (use temp dirs).
- Commits: `TICK-NNN: <what>`.
