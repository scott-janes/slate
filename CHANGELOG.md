# Changelog

All notable changes to slate, newest first. Versions are the workspace
version (`make version V=…` sets it everywhere).

## Unreleased

- **Space sync (core):** `Space::fetch`, `has_upstream`, `ahead_behind` and
  `pull` (fast-forward only; refuses when local and remote both moved).
  No UI yet.
- **CI:** GitHub Actions workflow — Linux checks (file sizes, version,
  plugin check, fmt, clippy, Rust tests, svelte-check, UI tests), Windows
  cargo checks, and tag builds bundling deb/AppImage, NSIS and app/dmg.
- **Windows/Linux groundwork:** platform data/cache roots (XDG on Linux,
  `%LOCALAPPDATA%`/`%APPDATA%` on Windows), `HOME` fallback to
  `%USERPROFILE%`, Windows terminal-run refusal with WezTerm still working,
  tests and docs no longer hardcode macOS paths.
- **Docs:** README and Help speak of agents generally (Claude Code,
  OpenCode, T3 Code); MIT `LICENSE`; `plugin/README.md` notes the plugin
  works from all three agents.

## 0.2.0 — 2026-12-30

- **T3 Code agent:** `AgentKind::T3` with live (polling) or final-reply
  output, Connect support, model discovery, and a background-only run mode
  (no terminal).
- **Per-step agents and models:** a different agent and model per step of
  the flow (`[agents].steps`), with a Settings UI, plus model pickers for
  Claude Code, OpenCode and T3 Code.
- **Embedder catalog:** six local ONNX search models to download and delete
  from Settings → Search; `core/src/embedding.rs` replaces the single
  MiniLM embedder.
- **Parallel ticket runs:** run a plan's tickets in parallel or in order,
  each in its own git worktree; merged worktrees and old sessions cleaned
  up automatically.
- **Review gate and fulfilment checks:** a spec or ticket an agent changed
  can't be built until accepted in Review; `/sw:build` ends each plan by
  checking the work against what it asked for.
- **v1.2 polish:** title and frontmatter search, backlinks and unlinked
  mentions, pill pickers in the header, and sessions on any Page.
