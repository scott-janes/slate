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

/// `work` is a clone of `remote.git` in the home folder, on its own branch
/// `main`, listed for auto-sync; `sync_without_app` as given. The remote.
pub fn synced_work(dirs: &Dirs, sync_without_app: bool) -> std::path::PathBuf {
    two_spaces(dirs);
    let work = dirs.home.join("work");
    let remote = dirs.home.join("remote.git");
    let url = remote.display().to_string();
    git(
        &dirs.home,
        &["init", "--quiet", "--bare", "-b", "main", &url],
    );
    git(&work, &["init", "--quiet", "-b", "main"]);
    put(dirs, "work/plan.md", "# Plan\n");
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "start"]);
    git(&work, &["remote", "add", "origin", &url]);
    git(&work, &["push", "--quiet", "-u", "origin", "main"]);
    let config = dirs.config_dir.join("config.toml");
    let text = std::fs::read_to_string(&config).unwrap();
    let history = format!(
        "[history]\nquiet_seconds = 5\nauto_sync_spaces = [\"work\"]\nsync_without_app = {sync_without_app}\n\n"
    );
    std::fs::write(&config, history + &text).unwrap();
    remote
}

/// Another computer's change to `page`, pushed.
pub fn from_elsewhere(dirs: &Dirs, remote: &std::path::Path, page: &str, text: &str) {
    let other = dirs.home.join("elsewhere");
    if !other.exists() {
        let url = remote.display().to_string();
        git(&dirs.home, &["clone", "--quiet", &url, "elsewhere"]);
    }
    std::fs::write(other.join(page), text).unwrap();
    git(&other, &["add", "-A"]);
    git(&other, &["commit", "--quiet", "-m", "elsewhere"]);
    git(&other, &["push", "--quiet"]);
}

#[test]
fn where_no_app_runs_the_session_brings_changes_in_and_sends_its_own() {
    let dirs = dirs();
    let remote = synced_work(&dirs, true);
    from_elsewhere(&dirs, &remote, "theirs.md", "# Theirs\n");
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let came = dirs.home.join("work/theirs.md");
    let start = std::time::Instant::now();
    while !came.exists() && start.elapsed() < std::time::Duration::from_secs(10) {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(came.exists(), "the other computer's Page came in");
    mcp.call_tool(
        "write",
        json!({ "space": "work", "path": "mine.md", "text": "# Mine\n" }),
    );
    assert!(mcp.close().success());

    assert_eq!(git(&remote, &["show", "main:mine.md"]), "# Mine\n");
}

#[test]
fn elsewhere_the_session_never_asks_the_remote() {
    let dirs = dirs();
    let remote = synced_work(&dirs, false);
    from_elsewhere(&dirs, &remote, "theirs.md", "# Theirs\n");
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    mcp.call_tool(
        "write",
        json!({ "space": "work", "path": "mine.md", "text": "# Mine\n" }),
    );
    assert!(mcp.close().success());

    let work = dirs.home.join("work");
    assert_eq!(
        git(&work, &["log", "-1", "--format=%s"]).trim(),
        "slate (claude): 1 page"
    );
    assert!(!work.join("theirs.md").exists());
    assert!(!work.join(".git/FETCH_HEAD").exists());
}

#[test]
fn a_remote_that_is_away_holds_nothing_up() {
    let dirs = dirs();
    let remote = synced_work(&dirs, true);
    std::fs::rename(&remote, dirs.home.join("away.git")).unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let wrote = mcp.call_tool(
        "write",
        json!({ "space": "work", "path": "mine.md", "text": "# Mine\n" }),
    );

    assert_ne!(wrote["isError"], true, "{wrote}");
    assert!(mcp.close().success());
    let work = dirs.home.join("work");
    assert_eq!(git(&work, &["show", "HEAD:mine.md"]), "# Mine\n");
}

#[test]
fn the_lists_of_reviewed_pages_are_no_tools_business() {
    let dirs = dirs();
    two_spaces(&dirs);
    let list = "notes/projects/app/.slate/reviewed/abcd1234";
    put(&dirs, list, "slate-reviewed 1\nheron\n");
    put(&dirs, "notes/projects/app/a.md", "a heron\n");
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let found = mcp
        .call_tool("search", json!({ "space": "notes", "query": "heron" }))
        .to_string();
    let inside = "projects/app/.slate/reviewed/abcd1234";
    let read = mcp.call_tool("read", json!({ "space": "notes", "path": inside }));

    assert!(
        found.contains("projects/app/a.md") && !found.contains(".slate"),
        "{found}"
    );
    assert_eq!(read["isError"], true, "{read}");
}
