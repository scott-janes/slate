//! Pages made from what they say: `create_tickets` and
//! `create_grill_round`. What they write is tested in the core
//! (`core/tests/plan_making.rs`).

use serde_json::json;

use crate::support::*;

const PLAN: &str = "---\ntype: plan\nstage: grilled\n---\n# Auth\n";

#[test]
fn create_tickets_makes_them_all_and_the_agent_can_go_on_editing() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "work/projects/aeris/plans/auth/plan.md", PLAN);
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let made = mcp.call_tool(
        "create_tickets",
        json!({ "space": "work", "plan": "auth", "tickets": [
            { "title": "Schema", "what": "a table.", "criteria": ["It is there."], "type": "chore" },
            { "title": "Login", "what": "a form.", "criteria": ["It works."], "blocked_by": [1, "TICK-001"] },
        ] }),
    );

    assert_eq!(
        made["structuredContent"],
        json!({
            "tickets": [
                { "id": "TICK-001", "path": "projects/aeris/plans/auth/tickets/TICK-001-schema.md", "branch": "chore/auth-01-schema" },
                { "id": "TICK-002", "path": "projects/aeris/plans/auth/tickets/TICK-002-login.md", "branch": "feat/auth-02-login" },
            ],
            "listed_on": "projects/aeris/plans/auth/plan.md",
        }),
        "{made}"
    );
    let login = contents(
        &dirs,
        "work/projects/aeris/plans/auth/tickets/TICK-002-login.md",
    );
    assert!(login.contains("\nblocked_by: [TICK-001]\n"), "{login}");
    // Its own writes are known to it: `write` needs no `read` first.
    let again = mcp.call_tool(
        "write",
        json!({ "space": "work", "path": "projects/aeris/plans/auth/tickets/TICK-002-login.md", "text": login }),
    );
    assert_ne!(again["isError"], true, "{again}");
}

#[test]
fn create_tickets_says_what_is_wrong_and_which_field_it_doesnt_know() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "notes/plans/auth/plan.md", PLAN);
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let blocked = mcp.call_tool(
        "create_tickets",
        json!({ "plan": "auth", "tickets": [
            { "title": "A", "what": "a.", "criteria": ["b"], "blocked_by": ["TICK-009"] },
        ] }),
    );
    let misspelt = mcp.request(
        "tools/call",
        json!({ "name": "create_tickets", "arguments": { "plan": "auth", "tickets": [
            { "title": "A", "what": "a.", "criteria": ["b"], "blockedBy": [1] },
        ] } }),
    );

    assert_eq!(
        error_text(&blocked),
        "ticket 1: blocked by `TICK-009`, which the plan doesn't have; nothing was written"
    );
    assert!(misspelt.to_string().contains("blockedBy"), "{misspelt}");
    assert_eq!(contents(&dirs, "notes/plans/auth/plan.md"), PLAN);
}

#[test]
fn a_round_made_from_questions_is_answered_and_waited_for() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "work/plans/auth/plan.md", PLAN);
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let made = mcp.call_tool(
        "create_grill_round",
        json!({ "about": "slate://work/open/plans/auth/plan", "questions": [
            { "question": "Which database?", "suggestion": "SQLite" },
        ] }),
    );
    assert_eq!(
        made["structuredContent"],
        json!({ "path": "plans/auth/grill/round-01.md", "round": 1 }),
        "{made}"
    );
    let path = &made["structuredContent"]["path"];
    mcp.call_tool(
        "answer_grill",
        json!({ "space": "work", "path": path, "question": "Q1" }),
    );
    let answers = mcp.call_tool("wait_for_answers", json!({ "space": "work", "path": path }));

    assert_eq!(
        answers["structuredContent"]["answers"][0]["answer"], "SQLite",
        "{answers}"
    );
}

#[test]
fn a_read_only_space_refuses_both() {
    let dirs = dirs();
    two_spaces(&dirs);
    let config = dirs.config_dir.join("config.toml");
    let text = std::fs::read_to_string(&config).unwrap();
    std::fs::write(&config, format!("{text}mcp = \"read-only\"\n")).unwrap();
    put(&dirs, "work/plans/auth/plan.md", PLAN);
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let tickets = mcp.call_tool(
        "create_tickets",
        json!({ "space": "work", "plan": "auth", "tickets": [
            { "title": "A", "what": "a.", "criteria": ["b"] },
        ] }),
    );
    let round = mcp.call_tool(
        "create_grill_round",
        json!({ "space": "work", "about": "auth", "questions": [{ "question": "Ok?" }] }),
    );

    for refused in [tickets, round] {
        assert!(error_text(&refused).contains("is read-only for MCP"));
    }
    assert_eq!(walk(&dirs.home.join("work")).len(), 1);
}

/// `cards` took a task's filters before `tasks` was there. One is refused,
/// not ignored, so an old call never gets every card for an answer.
#[test]
fn cards_refuses_a_tasks_filter() {
    let dirs = dirs();
    two_spaces(&dirs);
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let old = mcp.request(
        "tools/call",
        json!({ "name": "cards", "arguments": { "agent": "scott" } }),
    );

    assert!(old.to_string().contains("unknown field `agent`"), "{old}");
}
