//! The one `slate` binary.
//!
//! - `slate` starts the desktop app (Tauri v2, see `app`).
//! - `slate mcp` starts the MCP stdio server (see the `slate-mcp` crate),
//!   with no window.

mod agent;
mod app;
mod repo;
mod semantic;

use std::process::ExitCode;

const USAGE: &str = "usage:\n  slate               start the app\n  slate <slate://…>   open a slate link (in the running app, if there is one)\n  slate mcp           run the MCP server over stdio";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => run_app(Vec::new()),
        Some("mcp") => run_mcp(),
        Some(link) if link.starts_with("slate://") => run_app(args),
        Some(other) => {
            eprintln!("slate: unknown command: {other}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn run_app(links: Vec<String>) -> ExitCode {
    let result = slate_core::spaces::SpacesConfig::from_env()
        .map_err(Into::<Box<dyn std::error::Error>>::into)
        .and_then(|config| Ok((config, slate_core::clock::from_env()?)))
        .and_then(|(config, clock)| Ok(app::run(config, clock, links)?));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("slate: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_mcp() -> ExitCode {
    let result = slate_core::spaces::SpacesConfig::from_env()
        .map_err(Into::into)
        .and_then(|config| Ok((config, slate_core::clock::from_env()?)))
        .and_then(|(config, clock)| {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?
                .block_on(slate_mcp::serve_stdio(config, clock))
        });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("slate mcp: {e}");
            ExitCode::FAILURE
        }
    }
}
