//! Integrity: reading a Space never changes it. A copy of the fixture
//! Space (`app/tests/fixtures/space`: CRLF lines, odd frontmatter, no
//! trailing newline, a binary, a hidden file) is opened, its Board built,
//! searched, and read through `slate mcp`'s `tasks`, `cards`, `read`
//! and `search`; afterwards every file is byte for byte as it was, and no
//! file was added or removed.

use std::collections::BTreeMap;
use std::path::Path;

use jiff::civil::date;
use serde_json::json;
use slate_core::board::BoardFilter;
use slate_core::search::SearchIndex;
use slate_core::spaces::SpacesConfig;

use crate::support::*;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/space");

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Every file (with its bytes) and folder (`None`) under `dir`, relative.
fn snapshot(dir: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Option<Vec<u8>>>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .display()
                .to_string()
                .replace('\\', "/");
            if path.is_dir() {
                out.insert(format!("{rel}/"), None);
                walk(root, &path, out);
            } else {
                out.insert(rel, Some(std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn opening_the_board_search_and_mcp_reads_change_no_byte_of_the_space() {
    let dirs = dirs();
    let space_dir = dirs.home.join("notes");
    copy_dir(Path::new(FIXTURE), &space_dir);
    std::fs::create_dir_all(&dirs.config_dir).unwrap();
    std::fs::write(
        dirs.config_dir.join("config.toml"),
        "[[space]]\nname = \"notes\"\npath = \"~/notes\"\ndefault = true\n",
    )
    .unwrap();
    let before = snapshot(&space_dir);
    assert!(before.len() >= 10, "{:?}", before.keys());

    // The core, as the app opens a Space: Pages, Board, Today, search.
    let root = dirs.home.parent().unwrap();
    let config = SpacesConfig::new(&dirs.config_dir, &dirs.home)
        .with_cache_root(root.join("cache"))
        .with_data_root(root.join("data"));
    let spaces = config.load().unwrap();
    let space = spaces.get(Some("notes")).unwrap();
    let today = date(2026, 12, 24);
    assert!(space.pages().unwrap().len() >= 8);
    let board = space.page_board(&BoardFilter::default(), today).unwrap();
    assert!(!board.awaiting.is_empty() && !board.in_progress.is_empty());
    spaces.today(today).unwrap();
    spaces.todos(today).unwrap();
    let index = SearchIndex::open(&config, space).unwrap();
    assert!(!index.search("heron", 10).unwrap().hits.is_empty());

    // `slate mcp`, as Claude reads it.
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-12-24"));
    for (tool, args) in [
        ("tasks", json!({})),
        ("tasks", json!({ "space": "notes" })),
        ("cards", json!({ "space": "notes" })),
        ("page_cards", json!({ "space": "notes" })),
        ("search", json!({ "query": "heron" })),
    ] {
        let result = mcp.call_tool(tool, args);
        assert_ne!(result["isError"], true, "{tool}: {result}");
    }
    for path in before.keys().filter(|p| p.ends_with(".md")) {
        let read = mcp.call_tool("read", json!({ "path": path }));
        assert_ne!(read["isError"], true, "read {path}: {read}");
    }
    assert!(mcp.close().success());

    let after = snapshot(&space_dir);
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>(),
        "files or folders added or removed"
    );
    for (path, bytes) in &before {
        assert!(after[path] == *bytes, "{path} changed");
    }
}
