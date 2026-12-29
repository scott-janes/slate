# slate

A local macOS markdown app over a **Space** (a folder of markdown files, kept
in git), with a Board for agent work and an MCP server (`slate mcp`) so
Claude can read and edit the same files.

One binary does both jobs: `slate` opens the desktop app (Tauri v2, Svelte 5
UI), and `slate mcp` runs the MCP stdio server with no window.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/board-light.png">
  <img alt="The Board: plans, specs, tickets and grill rounds in Awaiting you, To do, Doing, Blocked and Done columns, each card with its branch, PR and a Build button" src="docs/images/board-dark.png">
</picture>

<table>
  <tr>
    <td width="33%"><img alt="Write: the file tree, a plan in the Vim editor and its rendered preview side by side" src="docs/images/write.jpg"></td>
    <td width="33%"><img alt="A grill round: Claude's question, its suggested answer and the options to pick from" src="docs/images/grill.jpg"></td>
    <td width="33%"><img alt="Today: the day's todos beside what is awaiting you and what is being built" src="docs/images/today.jpg"></td>
  </tr>
  <tr>
    <td align="center"><b>Write</b>: markdown with Vim keys and a live preview</td>
    <td align="center"><b>Grill</b>: answer Claude's questions about a plan</td>
    <td align="center"><b>Today</b>: your todos and what's waiting on you</td>
  </tr>
</table>

The screenshots come from `make shots`, which renders the UI over the test
fakes.

## Repository layout

| Path | What it is |
| --- | --- |
| `core/` | `slate-core`: all the logic (Spaces, Pages, cards, the Board, search, git history, agents). Knows nothing of Tauri or MCP. |
| `mcp/` | `slate-mcp`: a thin rmcp server over the core, one function per tool. |
| `app/` | The `slate` binary: Tauri commands in `app/src/`, the Svelte UI in `app/ui/src/`, MCP stdio tests in `app/tests/`. |
| `plugin/` | The `sw` Claude Code plugin (workflow skills) that the app bundle ships. |
| `docs/` | Developer docs (below) and the in-app Help (`docs/help/`). |
| `scripts/` | Checks and helpers that `make` runs. |

## Prerequisites

- macOS (the app targets macOS only).
- Rust, edition 2024 (1.85 or newer). Developed on 1.94.
- Node 22 or newer, and pnpm 10 or newer. The Tauri CLI is a dev dependency
  in `app/`, so there is no global install: run it as `pnpm tauri …`.
- Xcode Command Line Tools (`xcode-select --install`).
- git, which tests run for real in temp repos.

## Getting started

```sh
git clone https://github.com/scott-janes/slate.git
cd slate
make check   # installs app/node_modules on first run, then runs everything
make dev     # the app with hot reload (Vite on :1420)
```

## Everyday commands

| Command | What it does |
| --- | --- |
| `make check` | File sizes, the plugin check, `cargo fmt --check`, clippy with `-D warnings`, all Rust tests, `svelte-check` and the UI tests. **Must pass before every commit.** |
| `make test` | Rust and UI tests only. |
| `make dev` | Runs the app with hot reload. |
| `make app` | Debug build of `target/debug/bundle/macos/slate.app`. |
| `make release` | Release build of `target/release/bundle/macos/slate.app`. |
| `make bench` | Timings on a generated 10k-Page Space against the budgets in `docs/bench.md`. |
| `make shots` | Screenshots of every screen in dark and light themes into `target/shots/`. |
| `make fmt` | `cargo fmt`. |
| `make tidy` | Deletes stray `.o` files that killed builds leave behind. They make the watcher tests very slow. |

Running one test:

```sh
cargo test -p slate-core <name>             # one core test
cargo test -p slate --test mcp_stdio        # the MCP stdio tests
cd app && pnpm vitest run ui/src/App.test.ts  # one UI test file
```

## Read before changing things

- [`AGENTS.md`](AGENTS.md): the module map and the house rules. It applies to
  people as much as to agents.
- [`docs/space-format/index.md`](docs/space-format/index.md): the contract for
  every file in a Space. Its `#### Example:` blocks are test fixtures.
- [`docs/architecture.md`](docs/architecture.md): each module in detail.
- [`docs/testing.md`](docs/testing.md): test seams, the UI fake backend and
  jsdom caveats.
- [`docs/actions.md`](docs/actions.md): every keyed action and where it is
  clicked.
- The `//!` doc comment at the top of each Rust file says what that file owns.

## Rules in short

The full list is in `AGENTS.md`. The ones that catch people out:

- **Write the test first**, through public interfaces. Mock only the clock,
  UID randomness, the embedder, watcher timing, `gh`, `opencode`, the Trash
  and Tauri `invoke`. Never mock the filesystem: use temp dirs (`TempSpace`
  in `core/tests/support`).
- **Tests never touch your real home or config.** Set `SLATE_CONFIG_DIR`,
  `HOME`, `SLATE_CACHE_DIR` and `SLATE_DATA_DIR` to temp dirs.
  `SLATE_TODAY=YYYY-MM-DD` fixes the clock.
- **No source file over 1,000 lines** (aim for 800). `make check` enforces
  this.
- **No `unwrap()` on locks or IO** outside tests. Return the error, or use
  `slate_core::sync::locked()`.
- Every keyed action is also a button. A new Tauri command goes in its area's
  `app/src/app/commands/` file and in `setup.rs`'s `generate_handler!`.
- Every app write goes through `WindowSpace`, so the file watcher knows the
  change came from slate.

## Branches, commits and pull requests

Nothing is committed to `main` directly. Each ticket gets its own branch,
named `feat/<plan>-NN-<topic>` (`fix/…` for a bug). A ticket that depends on
another is branched from that ticket's branch, so the PRs form a stack
(`gh stack` manages it). Work outside a ticket gets a short branch such as
`chore/<what>`.

1. Branch from `main` (or from the ticket below it in the stack).
2. Commit with messages like `TICK-NNN: <what>`. `make check` must pass
   before every commit.
3. Push and open a pull request against `main` (a stack: `gh stack submit`).
4. Merge it on GitHub. The branch is deleted on merge.

## Installing locally

```sh
make install
```

This builds a release, copies `slate.app` to `/Applications` and links
`slate` (the binary inside the app) into `~/.local/bin`. Both are variables:
`make install APP_DIR=~/Applications BIN_DIR=/usr/local/bin`. `make uninstall`
with the same variables removes both. Neither touches a `slate` in `BIN_DIR`
that isn't its own link, or a `slate.app` that isn't slate's (bundle id
`dev.slate.app`). `make test-install` tries both on temp dirs.

With `BIN_DIR` on your `PATH`, in a new shell:

```sh
slate                                            # opens the app
claude mcp add --scope user slate -- slate mcp   # gives Claude Code slate's tools
```

`slate slate://<space>/page/<uid>`, or clicking any `slate://` link, opens
that Page in the running app.
