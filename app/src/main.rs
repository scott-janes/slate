//! The one `slate` binary.
//!
//! - `slate` starts the desktop app (Tauri v2, see `app`).
//! - `slate capture` opens quick capture in the running app (else starts it),
//!   for a shortcut set in the desktop's own settings.
//! - `slate mcp` starts the MCP stdio server (see the `slate-mcp` crate),
//!   with no window.
//! - `slate hook <event>` is run by Claude Code's hooks (the sw plugin's
//!   `hooks/hooks.json`): it records the session's activity (see
//!   `slate_core::activity`). It never fails and prints nothing, so it
//!   can't get in Claude's way.
//! - `slate migrate-status <space> [--dry-run]` rewrites a Space's old
//!   `state:` lines to `status:`/`stage:` (see `slate_core::status`).
//! - `slate migrate-sessions <space> [--dry-run]` moves plans'
//!   `agent_session:` lines to the run store in the data dir (see
//!   `slate_core::agent_session`).

// The released app is a Windows GUI program, or a console window would open
// with it. `slate mcp` and `slate hook` still work: their stdio is piped.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod agent;
mod app;
mod repo;
mod semantic;
mod ssh;

use std::process::ExitCode;

use slate_core::spaces::{SpacesConfig, SpacesError};

const USAGE: &str = "usage:\n  slate               start the app\n  slate <slate://…>   open a slate link (in the running app, if there is one)\n  slate capture       open quick capture (bind it to a key in your desktop's settings)
  slate mcp           run the MCP server over stdio\n  slate hook <event>  record a Claude Code hook (UserPromptSubmit, Stop, SessionEnd)\n  slate migrate-status <space> [--dry-run]\n                      rewrite old `state:` lines to `status:`/`stage:`\n  slate migrate-sessions <space> [--dry-run]\n                      move plans' `agent_session:` lines to slate's data folder";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(windows)]
    if !matches!(
        args.first().map(String::as_str),
        None | Some("mcp" | "hook")
    ) {
        use_the_shells_console();
    }
    match args.first().map(String::as_str) {
        None => run_app(Vec::new()),
        Some(app::CAPTURE_ARG) => run_app(args),
        Some("mcp") => run_mcp(),
        Some("hook") => run_hook(args.get(1).map(String::as_str)),
        Some("migrate-status") => run_migrate_status(&args[1..]),
        Some("migrate-sessions") => run_migrate_sessions(&args[1..]),
        Some(link) if link.starts_with("slate://") => run_app(args),
        Some(other) => {
            eprintln!("slate: unknown command: {other}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// Lets a command typed in a shell print there: a GUI program starts without
/// its parent's console.
#[cfg(windows)]
fn use_the_shells_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    // SAFETY: takes no pointers; fails harmlessly when there is no console
    // to attach to, or there is one already.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// The config from the environment, the app and `slate mcp` alike, after
/// moving durable files an older slate kept elsewhere to the data root.
/// A failed move is said and doesn't stop slate: the files stay where they
/// were, and the next start tries again.
fn config() -> Result<SpacesConfig, SpacesError> {
    let config = SpacesConfig::from_env()?;
    let spaces = config.load();
    let names: Vec<&str> = spaces
        .iter()
        .flat_map(|s| s.list())
        .map(|s| s.name())
        .collect();
    let dirs = config.dirs();
    let migrated = dirs.migrate().and_then(|mut done| {
        let misplaced = dirs.migrate_misplaced(&names)?;
        done.left.extend(misplaced.left);
        Ok(done)
    });
    match migrated {
        Ok(migrated) => {
            for file in migrated.left {
                eprintln!(
                    "slate: left {} where it is: the data folder already has one",
                    file.display()
                );
            }
        }
        Err(e) => eprintln!("slate: couldn't move an older slate's files to the data folder: {e}"),
    }
    Ok(config)
}

fn run_app(args: Vec<String>) -> ExitCode {
    let result = config()
        .map_err(Into::<Box<dyn std::error::Error>>::into)
        .and_then(|config| Ok((config, slate_core::clock::from_env()?)))
        .and_then(|(config, clock)| Ok(app::run(config, clock, args)?));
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

/// `slate hook <event>`: Claude Code's hook payload on stdin sets the
/// session's activity. Whatever goes wrong (an unknown event, a session
/// slate never ran, no config) it does nothing and exits 0: a hook must
/// never stop Claude.
fn run_hook(event: Option<&str>) -> ExitCode {
    use std::io::Read;
    let mut payload = String::new();
    let _ = std::io::stdin().read_to_string(&mut payload);
    let Some(event) = event.and_then(slate_core::activity::HookEvent::parse) else {
        return ExitCode::SUCCESS;
    };
    if let Ok(config) = SpacesConfig::from_env() {
        let _ = slate_core::activity::hook(
            event,
            &payload,
            &slate_core::runs::RunLog::new(config.runs_dir()),
            &config.presence_dir(),
            slate_core::presence::now_seconds(),
        );
    }
    ExitCode::SUCCESS
}

/// `slate migrate-status <space> [--dry-run]`: lists each Page it rewrites
/// (or would), then the commit.
fn run_migrate_status(args: &[String]) -> ExitCode {
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let names: Vec<&String> = args.iter().filter(|a| *a != "--dry-run").collect();
    let [name] = names.as_slice() else {
        eprintln!("slate migrate-status: give one Space name\n{USAGE}");
        return ExitCode::from(2);
    };
    let result = config()
        .and_then(|config| config.load())
        .map_err(Into::<Box<dyn std::error::Error>>::into)
        .and_then(|spaces| Ok(spaces.get(Some(name.as_str()))?.migrate_status(dry_run)?));
    match result {
        Ok(migrated) => {
            let verb = if dry_run { "would rewrite" } else { "rewrote" };
            for page in &migrated.pages {
                println!("{page}");
            }
            println!("{verb} {} page(s) in {name}", migrated.pages.len());
            if let Some(commit) = migrated.commit {
                println!("committed {} {}", commit.short, commit.subject);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("slate migrate-status: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `slate migrate-sessions <space> [--dry-run]`: lists each plan whose
/// `agent_session:` line it moves to the run store (or would), then the
/// commit.
fn run_migrate_sessions(args: &[String]) -> ExitCode {
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let names: Vec<&String> = args.iter().filter(|a| *a != "--dry-run").collect();
    let [name] = names.as_slice() else {
        eprintln!("slate migrate-sessions: give one Space name\n{USAGE}");
        return ExitCode::from(2);
    };
    let result = config()
        .and_then(|config| Ok((config.load()?, config.runs_dir())))
        .map_err(Into::<Box<dyn std::error::Error>>::into)
        .and_then(|(spaces, runs)| {
            Ok(spaces.get(Some(name.as_str()))?.migrate_agent_sessions(
                &slate_core::runs::RunLog::new(runs),
                &mut slate_core::links::RandomUids,
                dry_run,
            )?)
        });
    match result {
        Ok(migrated) => {
            let verb = if dry_run { "would move" } else { "moved" };
            for page in &migrated.pages {
                println!("{page}");
            }
            println!("{verb} {} plan(s) in {name}", migrated.pages.len());
            if let Some(commit) = migrated.commit {
                println!("committed {} {}", commit.short, commit.subject);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("slate migrate-sessions: {e}");
            ExitCode::FAILURE
        }
    }
}
