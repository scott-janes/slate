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

use slate_core::spaces::{SpacesConfig, SpacesError};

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

/// The config from the environment, the app and `slate mcp` alike, after
/// moving durable files an older slate kept in the cache to the data root.
/// A failed move is said and doesn't stop slate: the files stay where they
/// were, and the next start tries again.
fn config() -> Result<SpacesConfig, SpacesError> {
    let config = SpacesConfig::from_env()?;
    match config.dirs().migrate() {
        Ok(migrated) => {
            for file in migrated.left {
                eprintln!(
                    "slate: left {} in the cache: the data folder already has one",
                    file.display()
                );
            }
        }
        Err(e) => eprintln!("slate: couldn't move kept files out of the cache: {e}"),
    }
    Ok(config)
}

fn run_app(links: Vec<String>) -> ExitCode {
    let result = config()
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
    let result = config()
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
