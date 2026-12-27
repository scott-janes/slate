# slate

A local macOS markdown notes app for Spaces written by the sw skills, plus an
MCP server (`slate mcp`) so Claude can read and edit them.

- `core/` — `slate-core`: all logic over a Space (format, Spaces, …). No Tauri, no MCP.
- `mcp/` — `slate-mcp`: thin rmcp stdio server over slate-core.
- `app/` — the one `slate` binary. `slate` starts the Tauri v2 app (Svelte 5
  UI in `app/ui/`); `slate mcp` runs the MCP server with no window.
- `docs/space-format/` — the Space format contract (start at `index.md`). The parser is tested
  against its examples.

`make test` runs the tests; `make check` runs fmt, clippy, the Rust tests,
svelte-check and the UI tests. `make dev` runs the app with hot reload;
`make app` builds `target/debug/bundle/macos/slate.app`. Needs Rust, Node and
pnpm (the Tauri CLI is a dev dependency in `app/`).

## Install

```sh
make install
```

builds a release, copies `slate.app` to `/Applications` and links `slate`
(the binary inside the app) into `~/.local/bin`. Both are variables:
`make install APP_DIR=~/Applications BIN_DIR=/usr/local/bin`.
`make uninstall` (with the same variables) removes both. Neither touches a
`slate` in `BIN_DIR` that isn't its link, or a `slate.app` in `APP_DIR` that
isn't slate's (bundle id `dev.slate.app`); both refuse an empty folder
variable. Make sure the
`BIN_DIR` is on your `PATH` (for zsh: `export PATH="$HOME/.local/bin:$PATH"`
in `~/.zshrc`), then, in a new shell:

```sh
slate                                   # opens the app
claude mcp add --scope user slate -- slate mcp   # Claude Code gets slate's tools
```

`slate slate://<space>/page/<uid>` (or clicking any `slate://` link) opens
that Page in the running app. `make test-install` checks install and
uninstall into temp dirs (it builds a release; `SKIP_BUILD=1` reuses one).
