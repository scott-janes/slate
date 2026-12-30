//! Waiting for answers and presence.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

use crate::support::*;

fn grill_space(dirs: &Dirs) -> PathBuf {
    std::fs::create_dir_all(&dirs.config_dir).unwrap();
    std::fs::write(
        dirs.config_dir.join("config.toml"),
        "[[space]]\nname = \"notes\"\npath = \"~/notes\"\n",
    )
    .unwrap();
    let round = dirs.home.join("notes/plans/v1/grill/round-01.md");
    std::fs::create_dir_all(round.parent().unwrap()).unwrap();
    std::fs::write(
        &round,
        "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill — round 1\n\n\
         * [ ] **Q1 — Which database?**\n  * suggestion: SQLite\n  * answer:\n",
    )
    .unwrap();
    round
}

#[test]
fn wait_for_answers_returns_once_the_user_answers_in_slate() {
    let dirs = dirs();
    let round = grill_space(&dirs);
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);
    let writer = {
        let round = round.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1200));
            let text = std::fs::read_to_string(&round).unwrap();
            std::fs::write(&round, text.replace("* [ ] **Q1", "* [x] **Q1")).unwrap();
        })
    };

    let result = mcp.call_tool(
        "wait_for_answers",
        json!({ "path": "plans/v1/grill/round-01.md", "timeout_seconds": 8 }),
    );
    writer.join().unwrap();

    assert_eq!(
        result["structuredContent"],
        json!({
            "outcome": "answered",
            "open": 0,
            "total": 1,
            "answers": [{ "id": "Q1", "question": "**Q1 — Which database?**", "answer": "SQLite", "accepted": true }],
            "newly_answered": ["Q1"],
            "rephrase": []
        }),
        "{result}"
    );
}

#[test]
fn wait_for_answers_times_out_so_it_can_be_called_again() {
    let dirs = dirs();
    grill_space(&dirs);
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let result = mcp.call_tool(
        "wait_for_answers",
        json!({ "path": "plans/v1/grill/round-01.md", "timeout_seconds": 1 }),
    );
    let not_a_round = mcp.call_tool("wait_for_answers", json!({ "path": "nope.md" }));

    assert_eq!(
        result["structuredContent"]["outcome"], "timeout",
        "{result}"
    );
    assert_eq!(result["structuredContent"]["open"], 1);
    assert!(
        error_text(&not_a_round).contains("no Page `nope.md`"),
        "{not_a_round}"
    );
}

#[test]
fn a_session_publishes_the_pages_it_writes_outside_the_space() {
    let dirs = dirs();
    grill_space(&dirs);
    let mut mcp = McpSession::start_with(
        &dirs.config_dir,
        &dirs.home,
        None,
        &[("SLATE_AGENT_SESSION", "run-7")],
    );

    mcp.call_tool(
        "write",
        json!({ "path": "plans/v1/plan.md", "text": "# V1\n" }),
    );
    mcp.call_tool(
        "answer_grill",
        json!({ "path": "plans/v1/grill/round-01.md", "question": "Q1" }),
    );

    let file = slate_core::dirs::Dirs::under_home(&dirs.home)
        .presence_dir()
        .join("run-7.json");
    let presence: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(presence["id"], "run-7");
    assert_eq!(presence["client"], "slate-tests");
    let pages: Vec<&str> = presence["pages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["path"].as_str().unwrap())
        .collect();
    assert_eq!(pages, ["plans/v1/grill/round-01.md", "plans/v1/plan.md"]);
    let in_space: Vec<_> = walk(&dirs.home.join("notes"));
    assert!(
        in_space.iter().all(|p| !p.contains("presence")),
        "nothing about presence in the Space: {in_space:?}"
    );
}
