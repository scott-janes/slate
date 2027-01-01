//! `slate mcp` over stdio: spawns the real binary and speaks JSON-RPC to it,
//! the way Claude Code does. Config and home are temp dirs.
//!
//! One test binary (`cargo test -p slate --test mcp_stdio`), a module per
//! area of tools; `support` is the harness.

mod start_run;
mod support;

mod aliases;
mod board;
mod cards;
mod history;
mod integrity;
mod links;
mod pages;
mod presence;
mod schemas;
mod search;
mod spaces;
mod wait;
mod write_over;
