# slate

A local macOS markdown notes app for Spaces written by the sw skills, plus an
MCP server (`slate mcp`) so Claude can read and edit them.

- `core/` — `slate-core`: all logic over a Space (format, Spaces, …). No Tauri, no MCP.
- `mcp/` — `slate-mcp`: thin rmcp stdio server over slate-core.
- `app/` — the one `slate` binary. `slate mcp` runs the MCP server; `slate`
  will start the Tauri v2 app (Svelte 5 UI), which lands in this crate later.
- `docs/space-format.md` — the Space format contract. The parser is tested
  against its examples.

`make test` runs the tests; `make check` runs fmt, clippy and the tests.
