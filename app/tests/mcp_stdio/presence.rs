//! Who presence names: slate's own agent (`SLATE_AGENT`), else the client's
//! name from `initialize` or from each request's `_meta`, else
//! `unknown-agent`.

use serde_json::{Value, json};

use crate::support::*;

fn notes_space(dirs: &Dirs) {
    std::fs::create_dir_all(&dirs.config_dir).unwrap();
    std::fs::write(
        dirs.config_dir.join("config.toml"),
        "[[space]]\nname = \"notes\"\npath = \"~/notes\"\n",
    )
    .unwrap();
    std::fs::create_dir_all(dirs.home.join("notes")).unwrap();
}

fn presence(dirs: &Dirs, session: &str) -> Value {
    let file = slate_core::dirs::Dirs::under_home(&dirs.home)
        .presence_dir()
        .join(format!("{session}.json"));
    serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap()
}

/// A `write` on the stateless protocol, with `client` as its clientInfo.
fn stateless_write(mcp: &mut McpSession, client: Option<&str>) -> Value {
    let mut meta = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    if let Some(name) = client {
        meta["io.modelcontextprotocol/clientInfo"] = json!({ "name": name, "version": "2" });
    }
    mcp.request(
        "tools/call",
        json!({
            "_meta": meta,
            "name": "write",
            "arguments": { "path": "plan.md", "text": "# Plan\n" },
        }),
    )
}

#[test]
fn a_stateless_client_is_named_by_the_client_info_on_its_requests() {
    let dirs = dirs();
    notes_space(&dirs);
    let mut mcp = McpSession::start_stateless(
        &dirs.config_dir,
        &dirs.home,
        &[("SLATE_AGENT_SESSION", "s1")],
    );

    let response = stateless_write(&mut mcp, Some("claude-code"));

    assert!(response["error"].is_null(), "{response}");
    assert_eq!(presence(&dirs, "s1")["client"], "claude");
}

#[test]
fn a_client_that_gives_no_name_is_an_unknown_agent() {
    let dirs = dirs();
    notes_space(&dirs);
    let mut mcp = McpSession::start_stateless(
        &dirs.config_dir,
        &dirs.home,
        &[("SLATE_AGENT_SESSION", "s2")],
    );

    stateless_write(&mut mcp, None);

    assert_eq!(presence(&dirs, "s2")["client"], "unknown-agent");
}

#[test]
fn the_agent_slate_started_names_the_session_whatever_the_client_says() {
    let dirs = dirs();
    notes_space(&dirs);
    let mut mcp = McpSession::start_with(
        &dirs.config_dir,
        &dirs.home,
        None,
        &[("SLATE_AGENT_SESSION", "s3"), ("SLATE_AGENT", "opencode")],
    );

    mcp.call_tool("write", json!({ "path": "plan.md", "text": "# Plan\n" }));

    assert_eq!(presence(&dirs, "s3")["client"], "opencode");
}

#[test]
fn a_stateless_claude_started_by_slate_is_claude() {
    let dirs = dirs();
    notes_space(&dirs);
    let mut mcp = McpSession::start_stateless(
        &dirs.config_dir,
        &dirs.home,
        &[("SLATE_AGENT_SESSION", "s4"), ("SLATE_AGENT", "claude")],
    );

    stateless_write(&mut mcp, None);

    assert_eq!(presence(&dirs, "s4")["client"], "claude");
}
