//! The one `slate` binary.
//!
//! - `slate` starts the desktop app. The Tauri v2 app lands in this crate in a
//!   later ticket (TICK-005); until then it prints a short message.
//! - `slate mcp` starts the MCP stdio server (see the `slate-mcp` crate).

use std::process::ExitCode;

const USAGE: &str = "usage:\n  slate        start the app (not built yet)\n  slate mcp    run the MCP server over stdio";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => {
            println!("slate: the app isn't built yet. Run `slate mcp` for the MCP server.");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("slate: unknown command: {other}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
