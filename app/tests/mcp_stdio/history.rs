//! Auto-commit, and the dirs `slate mcp` keeps things in.

use std::process::Command;

use serde_json::json;

use crate::support::*;

#[test]
fn writes_are_committed_as_claudes_when_the_client_leaves() {
    let dirs = dirs();
    two_spaces(&dirs);
    let work = dirs.home.join("work");
    std::fs::create_dir_all(&work).unwrap();
    git(&work, &["init", "--quiet"]);
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    mcp.call_tool(
        "write",
        json!({ "space": "work", "path": "plan.md", "text": "# Plan\n" }),
    );
    mcp.call_tool(
        "edit",
        json!({ "space": "work", "path": "plan.md", "old": "# Plan", "new": "# The plan" }),
    );
    mcp.call_tool(
        "write",
        json!({ "space": "work", "path": "inbox/idea.md", "text": "# Idea\n" }),
    );
    // Nothing yet: the quiet period hasn't passed.
    assert!(
        !Command::new("git")
            .args(["log", "-1"])
            .current_dir(&work)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(mcp.close().success());

    assert_eq!(
        git(&work, &["log", "--format=%s|%b"]).trim(),
        "slate (claude): 2 pages|inbox/idea.md\nplan.md"
    );
}

#[test]
fn a_space_with_auto_commit_off_or_not_a_repository_is_never_committed() {
    let dirs = dirs();
    two_spaces(&dirs);
    let work = dirs.home.join("work");
    std::fs::create_dir_all(&work).unwrap();
    git(&work, &["init", "--quiet"]);
    let config = dirs.config_dir.join("config.toml");
    let text = std::fs::read_to_string(&config).unwrap();
    std::fs::write(&config, format!("[history]\noff = [\"work\"]\n\n{text}")).unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    mcp.call_tool(
        "write",
        json!({ "space": "work", "path": "plan.md", "text": "# Plan\n" }),
    );
    mcp.call_tool(
        "write",
        json!({ "space": "notes", "path": "a.md", "text": "# A\n" }),
    );
    assert!(mcp.close().success());

    assert!(
        !Command::new("git")
            .args(["log", "-1"])
            .current_dir(&work)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(!dirs.home.join("notes/.git").exists());
}

#[test]
fn slate_mcp_moves_kept_files_out_of_an_old_cache_on_start_and_uses_the_apps_dirs() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "notes/a.md", "heron\n");
    let root = dirs.home.parent().unwrap();
    let (cache, data) = (root.join("cache"), root.join("data"));
    let old = cache.join("notes/trash/b.2026-12-24T09-30-00.md");
    std::fs::create_dir_all(old.parent().unwrap()).unwrap();
    std::fs::write(&old, "# B\n").unwrap();
    std::fs::create_dir_all(cache.join("runs")).unwrap();
    std::fs::write(cache.join("runs/abc123.jsonl"), "{}\n").unwrap();
    let (cache_env, data_env) = (cache.display().to_string(), data.display().to_string());
    let mut mcp = McpSession::start_with(
        &dirs.config_dir,
        &dirs.home,
        None,
        &[
            ("SLATE_CACHE_DIR", &cache_env),
            ("SLATE_DATA_DIR", &data_env),
        ],
    );

    mcp.call_tool("search", json!({ "query": "heron" }));

    assert_eq!(
        std::fs::read_to_string(data.join("notes/trash/b.2026-12-24T09-30-00.md")).unwrap(),
        "# B\n"
    );
    assert_eq!(
        std::fs::read_to_string(data.join("runs/abc123.jsonl")).unwrap(),
        "{}\n"
    );
    assert!(!old.exists());
    assert!(
        cache.join("notes/search").is_dir(),
        "the index stays in the cache"
    );
    assert!(!dirs.home.join("Library").exists());
}
