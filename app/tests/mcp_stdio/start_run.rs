//! `start_run`: a step slate sent to this computer.

use serde_json::{Value, json};

use crate::history::{from_elsewhere, synced_work};
use crate::support::*;

const TICKET: &str = "---\ntype: ticket\nid: TICK-021\nuid: k3f9x2qa\nstatus: doing\nbuilding: Desk x7k2m9pq\n---\n# TICK-021: Pay\n";

/// slate's skills in the temp data folder `data`, as `slate connect` puts
/// them there.
fn skills(data: &std::path::Path) -> String {
    let build = data.join(".plugin/skills/build");
    std::fs::create_dir_all(&build).unwrap();
    std::fs::write(build.join("SKILL.md"), "# Build\n").unwrap();
    data.display().to_string()
}

fn start(dirs: &Dirs) -> McpSession {
    let data = skills(&dirs.home.join("data"));
    let env = [("SLATE_DATA_DIR", data.as_str())];
    McpSession::start_with(&dirs.config_dir, &dirs.home, None, &env)
}

fn run(commit: &str, claim: &str) -> Value {
    json!({ "page": "slate://page/k3f9x2qa", "step": "build", "commit": commit, "claim": claim })
}

fn newest(dirs: &Dirs) -> String {
    let elsewhere = dirs.home.join("elsewhere");
    git(&elsewhere, &["rev-parse", "HEAD"]).trim().to_string()
}

#[test]
fn on_a_server_it_brings_the_ticket_in_and_says_where_things_are() {
    let dirs = dirs();
    let remote = synced_work(&dirs, true);
    let mut mcp = start(&dirs);
    from_elsewhere(&dirs, &remote, "ticket.md", TICKET);

    let started = mcp.call_tool("start_run", run(&newest(&dirs), "x7k2m9pq"));

    let work = dirs.home.join("work");
    let skill = ["data", ".plugin", "skills", "build", "SKILL.md"]
        .iter()
        .fold(dirs.home.clone(), |at, part| at.join(part));
    assert_eq!(
        started["structuredContent"],
        json!({
            "space": "work",
            "folder": work.display().to_string(),
            "path": "ticket.md",
            "skill": skill.display().to_string(),
            "argument": work.join("ticket.md").display().to_string(),
            "project": null,
            "repo": null,
            "base_branch": null,
            "flow": null,
            "version": env!("CARGO_PKG_VERSION"),
        }),
        "{started}"
    );
    let refused = mcp.call_tool("start_run", run(&newest(&dirs), "another1"));
    assert_eq!(
        error_text(&refused),
        "ticket.md is being built by another run now, on Desk. Change nothing: reply with this error and stop."
    );
}

#[test]
fn elsewhere_it_waits_for_the_app_asks_no_remote_and_holds_no_tool_up() {
    let dirs = dirs();
    let remote = synced_work(&dirs, false);
    from_elsewhere(&dirs, &remote, "ticket.md", TICKET);
    let mut mcp = start(&dirs);

    let waits = mcp.ask(
        "tools/call",
        json!({ "name": "start_run", "arguments": run(&newest(&dirs), "x7k2m9pq") }),
    );
    let read = mcp.call_tool("read", json!({ "space": "work", "path": "plan.md" }));
    assert_ne!(read["isError"], true, "{read}");
    let work = dirs.home.join("work");
    assert!(!work.join(".git/FETCH_HEAD").exists());
    // The app syncs.
    git(&work, &["pull", "--quiet"]);

    let started = mcp.answer(waits)["result"].clone();
    assert_eq!(
        started["structuredContent"]["path"], "ticket.md",
        "{started}"
    );
}

#[test]
fn a_client_that_leaves_ends_the_wait() {
    let dirs = dirs();
    let remote = synced_work(&dirs, false);
    from_elsewhere(&dirs, &remote, "ticket.md", TICKET);
    let mut mcp = start(&dirs);

    mcp.ask(
        "tools/call",
        json!({ "name": "start_run", "arguments": run(&newest(&dirs), "x7k2m9pq") }),
    );
    std::thread::sleep(std::time::Duration::from_millis(500));

    // Within 10 s, not the 60 it would wait.
    assert!(mcp.close().success());
}
