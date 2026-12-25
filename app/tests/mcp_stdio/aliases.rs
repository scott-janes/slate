//! The tool names before TICK-036, kept one release as deprecated aliases:
//! `page_cards` (now `cards`), `set_card` (now `set_task`), and `cards`
//! called the old way (a task-only filter: `agent`, `priority`, `done`,
//! `personal`, or status `in-progress`), which answers as `tasks` did.

use serde_json::{Value, json};

use crate::support::*;

fn description(tools: &Value, name: &str) -> String {
    tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == name)
        .unwrap_or_else(|| panic!("no `{name}` tool: {tools}"))["description"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn the_old_names_are_listed_as_deprecated_and_the_new_ones_are_not() {
    let dirs = dirs();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let tools = mcp.request("tools/list", json!({}));

    for old in ["page_cards", "set_card"] {
        assert!(
            description(&tools, old).starts_with("Deprecated"),
            "{old}: {}",
            description(&tools, old)
        );
    }
    for new in ["cards", "tasks", "set_task", "set_page"] {
        assert!(!description(&tools, new).starts_with("Deprecated"), "{new}");
    }
}

#[test]
fn page_cards_answers_as_cards_does() {
    let dirs = dirs();
    card_spaces(&dirs);
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let new = mcp.call_tool("cards", json!({ "space": "notes" }));
    let old = mcp.call_tool("page_cards", json!({ "space": "notes" }));

    assert_eq!(old["structuredContent"], new["structuredContent"], "{old}");
    assert_eq!(
        new["structuredContent"]["cards"][1]["path"],
        "projects/aeris/plan.md"
    );
}

#[test]
fn cards_called_the_old_way_lists_tasks_under_cards() {
    let dirs = dirs();
    card_spaces(&dirs);
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let titles = |result: &Value| -> Vec<String> {
        result["structuredContent"]["cards"]
            .as_array()
            .unwrap_or_else(|| panic!("{result}"))
            .iter()
            .map(|c| c["title"].as_str().unwrap().to_string())
            .collect()
    };
    let scott = mcp.call_tool("cards", json!({ "agent": "scott" }));
    let this_week = mcp.call_tool("cards", json!({ "done": "this-week" }));
    let top = mcp.call_tool("cards", json!({ "priority": 1 }));
    let personal = mcp.call_tool("cards", json!({ "personal": true }));
    let tasks = mcp.call_tool("tasks", json!({ "priority": 1 }));

    assert_eq!(titles(&scott), ["Work thing"]);
    assert_eq!(titles(&this_week), ["Shipped"]);
    assert_eq!(titles(&top), ["Fix the login loop"]);
    assert_eq!(titles(&personal), ["Work thing"]);
    assert_eq!(
        top["structuredContent"]["cards"], tasks["structuredContent"]["tasks"],
        "the old shape is a task's"
    );
}

/// Only the task filters (`agent`, `priority`, `done`, `personal`) route
/// `cards` the old way: `status: in-progress` is the Doing column's old word.
#[test]
fn cards_with_status_in_progress_lists_the_doing_column() {
    let dirs = dirs();
    card_spaces(&dirs);
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let in_progress = mcp.call_tool("cards", json!({ "status": "in-progress" }));
    let doing = mcp.call_tool("cards", json!({ "status": "doing" }));

    assert_eq!(
        in_progress["structuredContent"], doing["structuredContent"],
        "{in_progress}"
    );
}

#[test]
fn set_card_answers_as_set_task_does_under_card() {
    let dirs = dirs();
    card_spaces(&dirs);
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));
    let id =
        mcp.call_tool("tasks", json!({ "space": "work" }))["structuredContent"]["tasks"][0]["id"]
            .clone();

    let ticked = mcp.call_tool(
        "set_card",
        json!({ "space": "work", "id": id, "done": true }),
    );

    assert_eq!(
        ticked["structuredContent"]["card"]["done"], true,
        "{ticked}"
    );
    assert_eq!(
        contents(&dirs, "work/todo.md"),
        "* [x] Work thing [status: blocked] [agent: scott] [done: 2026-01-16]\n"
    );
}
