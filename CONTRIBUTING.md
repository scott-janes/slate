# Contributing to slate

Everything you need to build, test and change slate. The house rules in
[`AGENTS.md`](AGENTS.md) apply to people as much as to agents.

## Repository layout

| Path | What it is |
| --- | --- |
| `core/` | `slate-core`: all the logic (Spaces, Pages, cards, the Board, search, git history, agents). Knows nothing of Tauri or MCP. |
| `mcp/` | `slate-mcp`: a thin rmcp server over the core, one function per tool. |
| `app/` | The `slate` binary: Tauri commands in `app/src/`, the Svelte UI in `app/ui/src/`, MCP stdio tests in `app/tests/`. |
| `plugin/` | The `sw` Claude Code plugin (workflow skills) that the app bundle ships. |
| `docs/` | Developer docs (below) and the in-app Help (`docs/help/`). |
| `site/` | The [website](https://scott-janes.github.io/slate/)'s own pages. `scripts/site.mjs` adds the Help to them. |
| `scripts/` | Checks and helpers that `make` runs. |

## Prerequisites

- macOS, Linux or Windows.
- Rust: rustup installs the version in `rust-toolchain.toml` by itself.
- Node 22 or newer, and pnpm 10 or newer. The Tauri CLI is a dev dependency
  in `app/`, so there is no global install: run it as `pnpm tauri …`.
- macOS: Xcode Command Line Tools (`xcode-select --install`). Linux and
  Windows: [Tauri's prerequisites](https://tauri.app/start/prerequisites/)
  (the Linux packages CI installs are in `.github/actions/linux-deps`).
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
| `make app` | Debug build into `target/debug/bundle/` (`macos/slate.app`; a `.deb` and AppImage; or an installer). |
| `make release` | Release build into `target/release/bundle/`, the same way. |
| `make bench` | Timings on a generated 10k-Page Space against the budgets in `docs/bench.md`. |
| `make shots` | Screenshots of every screen in dark and light themes into `target/shots/`. |
| `make site` | The website into `target/site/`; fails on a broken link. |
| `make fmt` | `cargo fmt`. |
| `make tidy` | Deletes stray `.o` files that killed builds leave behind. They make the watcher tests very slow. |

CI (`.github/workflows/ci.yml`) runs the same checks on every pull request,
on Windows and macOS too when Rust changed (macOS only while the repo is
public). By hand, **Actions → CI → Run workflow** on your branch runs all of
it, and **Build the installers too** adds installers to try with
[the manual checks](docs/manual-checks.md). To release: `make version`,
commit, merge, then push the tag `v<version>`; its installers land on the
GitHub release.

Found a security problem? [`SECURITY.md`](SECURITY.md) says how to report it.

The icon's large original is `app/icons/icon-1024.png` (nothing bundles it);
its Blender file and every size made from it are on the
[`logo-source`](https://github.com/scott-janes/slate/releases/tag/logo-source)
release, kept out of git for their size. The Linux PNGs there have less empty
space around the icon than the macOS ones.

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

## Installing your build

`make install` builds a release into `/Applications` and links `slate` into
`~/.local/bin` (see the README's Quick start). Never run it against the
real folders from an agent: `make test-install` runs install and uninstall
on temp dirs (`SKIP_BUILD=1` reuses a release you already built).
