//! Full-text and semantic search.

use serde_json::json;

use crate::support::*;

#[test]
fn lists_the_search_tool_with_a_query_and_an_optional_space_and_mode() {
    let dirs = dirs();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let response = mcp.request("tools/list", json!({}));

    let tools = response["result"]["tools"].as_array().unwrap();
    let tool = tools
        .iter()
        .find(|t| t["name"] == "search")
        .unwrap_or_else(|| panic!("no `search` tool: {response}"));
    let schema = &tool["inputSchema"];
    for property in ["query", "space", "mode", "limit"] {
        assert!(schema["properties"][property].is_object(), "{schema}");
    }
    assert_eq!(schema["required"], json!(["query"]), "{schema}");
}

#[test]
fn search_finds_pages_in_the_default_or_a_named_space_with_snippets() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(
        &dirs,
        "notes/plans/v1/plan.md",
        "# Search plan\n\nUse tantivy for full-text search.\n",
    );
    put(
        &dirs,
        "notes/Inbox/cat.md",
        "# Cat\n\nA garden for the cat.\n",
    );
    put(&dirs, "work/report.md", "# Report\n\ntantivy at work\n");
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let notes = mcp.call_tool("search", json!({ "query": "tantivy", "mode": "text" }));
    let work = mcp.call_tool("search", json!({ "query": "tantivy", "space": "work" }));

    let found = &notes["structuredContent"];
    assert_eq!(found["space"], "notes", "{notes}");
    assert_eq!(found["total"], 1, "{notes}");
    let hit = &found["hits"][0];
    assert_eq!(hit["path"], "plans/v1/plan.md");
    assert_eq!(hit["title"], "Search plan");
    assert_eq!(hit["line"], 3);
    assert_eq!(hit["snippet"], "Use tantivy for full-text search.");
    assert_eq!(
        work["structuredContent"]["hits"][0]["path"], "report.md",
        "{work}"
    );
    // The index is in the cache, not the Space.
    assert!(
        slate_core::dirs::Dirs::under_home(&dirs.home)
            .cache_root()
            .join("notes/search")
            .is_dir()
    );
    assert!(!dirs.home.join("notes/search").exists());
}

#[test]
fn search_sees_pages_written_since_the_last_search_and_takes_a_limit() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "notes/a.md", "heron one\n");
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);
    mcp.call_tool("search", json!({ "query": "heron" }));

    mcp.call_tool("write", json!({ "path": "b.md", "text": "heron two\n" }));
    put(&dirs, "notes/c.md", "heron three\n");
    let result = mcp.call_tool("search", json!({ "query": "heron", "limit": 2 }));

    assert_eq!(result["structuredContent"]["total"], 3, "{result}");
    assert_eq!(
        result["structuredContent"]["hits"]
            .as_array()
            .unwrap()
            .len(),
        2,
        "{result}"
    );
}

#[cfg(not(feature = "desktop"))]
#[test]
fn the_servers_slate_says_it_has_no_semantic_search() {
    let dirs = dirs();
    two_spaces(&dirs);
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let result = mcp.call_tool("search", json!({ "query": "x", "mode": "semantic" }));

    let text = error_text(&result);
    assert!(text.contains("no semantic search"), "{result}");
    assert!(text.contains("mode: text"), "{result}");
}

#[cfg(feature = "desktop")]
#[test]
fn search_in_semantic_mode_says_how_to_turn_it_on_while_it_is_off() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "notes/a.md", "heron one\n");
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let result = mcp.call_tool("search", json!({ "query": "x", "mode": "semantic" }));

    let text = error_text(&result);
    assert!(text.contains("semantic search is off"), "{result}");
    assert!(text.contains("Settings → Search"), "{result}");
    assert!(text.contains("mode: text"), "{result}");
    // Nothing is downloaded or embedded while it is off.
    assert!(
        !slate_core::dirs::Dirs::under_home(&dirs.home)
            .cache_root()
            .join(".models")
            .exists()
    );
    assert!(
        !slate_core::dirs::Dirs::under_home(&dirs.home)
            .cache_root()
            .join("notes/semantic")
            .exists()
    );
}

#[cfg(feature = "desktop")]
#[test]
fn search_in_semantic_mode_says_the_model_is_missing_rather_than_downloading_it() {
    let dirs = dirs();
    two_spaces(&dirs);
    let config = dirs.config_dir.join("config.toml");
    let text = std::fs::read_to_string(&config).unwrap();
    std::fs::write(&config, format!("{text}\n[semantic]\nenabled = true\n")).unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let result = mcp.call_tool("search", json!({ "query": "x", "mode": "semantic" }));

    assert!(error_text(&result).contains("isn't downloaded"), "{result}");
    assert!(
        !slate_core::dirs::Dirs::under_home(&dirs.home)
            .cache_root()
            .join(".models")
            .exists()
    );
}

#[test]
fn search_in_semantic_mode_ranks_pages_by_meaning_once_it_is_on() {
    let dirs = dirs();
    two_spaces(&dirs);
    let config = dirs.config_dir.join("config.toml");
    let text = std::fs::read_to_string(&config).unwrap();
    std::fs::write(&config, format!("{text}\n[semantic]\nenabled = true\n")).unwrap();
    put(
        &dirs,
        "notes/plans/v1/plan.md",
        "# Search plan\n\nUse tantivy for full-text search.\n\nThe heron fishes by the pond.\n",
    );
    put(
        &dirs,
        "notes/Inbox/cat.md",
        "# Cat\n\nA garden for the cat.\n",
    );
    let mut mcp = McpSession::start_with(
        &dirs.config_dir,
        &dirs.home,
        None,
        &[("SLATE_EMBEDDER", "fake")],
    );

    let result = mcp.call_tool(
        "search",
        json!({ "query": "heron pond", "mode": "semantic" }),
    );

    let found = &result["structuredContent"];
    assert_eq!(found["space"], "notes", "{result}");
    assert_eq!(found["total"], 1, "{result}");
    let hit = &found["hits"][0];
    assert_eq!(hit["path"], "plans/v1/plan.md");
    assert_eq!(hit["title"], "Search plan");
    assert_eq!(hit["line"], 5);
    assert_eq!(hit["snippet"], "The heron fishes by the pond.");
    assert!(
        slate_core::dirs::Dirs::under_home(&dirs.home)
            .cache_root()
            .join("notes/semantic")
            .is_dir()
    );
    assert!(!dirs.home.join("notes/semantic").exists());

    // A Page written since is found on the next search.
    mcp.call_tool(
        "write",
        json!({ "path": "b.md", "text": "Another heron.\n" }),
    );
    let again = mcp.call_tool("search", json!({ "query": "heron", "mode": "semantic" }));
    assert_eq!(again["structuredContent"]["total"], 2, "{again}");
}
