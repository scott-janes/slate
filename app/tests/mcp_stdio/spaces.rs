//! The `spaces` tool.

use serde_json::json;

use crate::support::*;

#[test]
fn lists_the_spaces_tool() {
    let dirs = dirs();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let response = mcp.request("tools/list", json!({}));

    let names: Vec<&str> = response["result"]["tools"]
        .as_array()
        .expect("a tools array")
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"spaces"), "{response}");
}

#[test]
fn spaces_without_a_config_file_is_chalk_in_home() {
    let dirs = dirs();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let result = mcp.call_tool("spaces", json!({}));

    let chalk = dirs.home.join("chalk");
    assert_eq!(
        result["structuredContent"],
        json!({
            "default": "chalk",
            "spaces": [{ "name": "chalk", "path": chalk, "default": true, "mcp": "read-write" }]
        }),
        "{result}"
    );
}

#[test]
fn spaces_lists_the_configured_spaces_and_the_default() {
    let dirs = dirs();
    std::fs::create_dir_all(&dirs.config_dir).unwrap();
    std::fs::write(
        dirs.config_dir.join("config.toml"),
        r#"
[[space]]
name = "chalk"
path = "~/chalk"

[[space]]
name = "work"
path = "/Volumes/work/notes"
default = true
mcp = "read-only"
"#,
    )
    .unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let result = mcp.call_tool("spaces", json!({}));

    assert_eq!(
        result["structuredContent"],
        json!({
            "default": "work",
            "spaces": [
                { "name": "chalk", "path": dirs.home.join("chalk"), "default": false, "mcp": "read-write" },
                { "name": "work", "path": "/Volumes/work/notes", "default": true, "mcp": "read-only" }
            ]
        }),
        "{result}"
    );
}

#[test]
fn spaces_with_a_broken_config_is_a_tool_error_saying_what_is_wrong() {
    let dirs = dirs();
    std::fs::create_dir_all(&dirs.config_dir).unwrap();
    std::fs::write(
        dirs.config_dir.join("config.toml"),
        "[[space]]\nname = \"Work Notes\"\npath = \"~/w\"\n",
    )
    .unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let result = mcp.call_tool("spaces", json!({}));

    assert_eq!(result["isError"], true, "{result}");
    let text = result["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("config.toml"), "{text}");
    assert!(
        text.contains("`Work Notes` isn't a valid Space name"),
        "{text}"
    );
}
