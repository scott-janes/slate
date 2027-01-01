//! Cards: the agent Board's one card per Page (`cards`, `set_page`).

use serde_json::{Value, json};

use crate::support::*;

#[test]
fn cards_lists_one_card_per_page_with_its_column_and_set_page_moves_it() {
    let dirs = dirs();
    card_spaces(&dirs);
    put(
        &dirs,
        "notes/projects/aeris/tickets/TICK-001-schema.md",
        "---\ntype: ticket\nid: TICK-001\nstate: doing\n---\n# TICK-001: Schema\n\n\
         * [ ] Users table [status: in-progress]\n* [x] Sessions\n",
    );
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let all = mcp.call_tool("cards", json!({ "space": "notes" }));
    let tools = mcp.request("tools/list", json!({}));

    let cards = all["structuredContent"]["cards"]
        .as_array()
        .unwrap_or_else(|| panic!("{all}"));
    let read: Vec<(&str, &str)> = cards
        .iter()
        .map(|c| (c["path"].as_str().unwrap(), c["column"].as_str().unwrap()))
        .collect();
    assert_eq!(
        read,
        [
            ("projects/aeris/grill/round-01.md", "awaiting-you"),
            ("projects/aeris/plan.md", "todo"),
            ("projects/aeris/tickets/TICK-001-schema.md", "doing"),
        ]
    );
    let ticket = &cards[2];
    assert_eq!(ticket["title"], "TICK-001: Schema");
    assert_eq!(ticket["kind"], "ticket");
    assert_eq!(ticket["status"], Value::Null, "an old state: is no status");
    assert_eq!(ticket["stage"], Value::Null);
    assert_eq!(ticket["progress"], json!({ "open": 1, "total": 2 }));
    assert_eq!(cards[0]["round"], json!({ "open": 1, "total": 2 }));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"cards") && names.contains(&"set_page"),
        "{names:?}"
    );

    let blocked = mcp.call_tool(
        "set_page",
        json!({ "path": "projects/aeris/tickets/TICK-001-schema", "status": "blocked", "priority": 1 }),
    );
    assert_eq!(
        blocked["structuredContent"]["card"]["column"], "blocked",
        "{blocked}"
    );
    assert_eq!(
        blocked["structuredContent"]["by"],
        json!({ "agent": "slate-tests" })
    );
    assert!(
        contents(&dirs, "notes/projects/aeris/tickets/TICK-001-schema.md")
            .starts_with(
                "---\ntype: ticket\nid: TICK-001\nstatus: blocked\nsince: 2026-01-16\npriority: 1\n---\n"
            ),
    );
    let done = mcp.call_tool(
        "set_page",
        json!({ "path": "projects/aeris/plan.md", "done": true }),
    );
    assert_eq!(
        done["structuredContent"]["card"]["done_date"], "2026-01-16",
        "{done}"
    );
    assert!(
        contents(&dirs, "notes/projects/aeris/plan.md").starts_with(
            "---\ntype: plan\nstatus: done\ndone: 2026-01-16\nsince: 2026-01-16\n---\n"
        )
    );
    let only_blocked = mcp.call_tool("cards", json!({ "status": "blocked" }));
    assert_eq!(
        only_blocked["structuredContent"]["cards"][0]["path"],
        "projects/aeris/tickets/TICK-001-schema.md"
    );
    assert_eq!(
        only_blocked["structuredContent"]["cards"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let round = mcp.call_tool(
        "set_page",
        json!({ "path": "projects/aeris/grill/round-01.md", "status": "done" }),
    );
    assert!(error_text(&round).contains("is a grill round"), "{round}");
    let bad = mcp.call_tool(
        "set_page",
        json!({ "path": "projects/aeris/plan.md", "status": "grilled" }),
    );
    assert_eq!(
        error_text(&bad),
        "`grilled` isn't a Board column; use awaiting-you, todo, doing, blocked or done"
    );
}

#[test]
fn a_ticket_waiting_for_its_code_review_says_so() {
    let dirs = dirs();
    card_spaces(&dirs);
    put(
        &dirs,
        "notes/_config.md",
        "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/aeris | aeris | on |\n",
    );
    put(
        &dirs,
        "notes/projects/aeris/tickets/TICK-002-login.md",
        "---\ntype: ticket\nstatus: awaiting-you\nreview_base: 1111111\nreview_head: 2222222\n---\n# TICK-002: Login\n",
    );
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let shown = mcp.call_tool("cards", json!({ "space": "notes" }));

    let cards = shown["structuredContent"]["cards"].as_array().unwrap();
    let card = cards
        .iter()
        .find(|c| c["path"] == "projects/aeris/tickets/TICK-002-login.md")
        .unwrap();
    assert_eq!(
        card["action"],
        json!({ "kind": "code-review", "label": "Review TICK-002's code" })
    );
}

#[test]
fn cards_follows_the_board_rule_and_can_include_rolled_up_tickets() {
    let dirs = dirs();
    card_spaces(&dirs);
    put(
        &dirs,
        "notes/projects/aeris/tickets/TICK-002-login.md",
        "---\ntype: ticket\nstate: review\n---\n# TICK-002: Login\n",
    );
    put(
        &dirs,
        "notes/projects/aeris/tickets/TICK-003-logout.md",
        "---\ntype: ticket\nstate: todo\n---\n# TICK-003: Logout\n",
    );
    put(
        &dirs,
        "notes/notes/old.md",
        "---\nstatus: done\ndone: 2026-01-01\n---\n# Old\n",
    );
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let shown = mcp.call_tool("cards", json!({ "space": "notes" }));
    let with = mcp.call_tool("cards", json!({ "space": "notes", "rolled_up": true }));

    let paths = |r: &Value| -> Vec<String> {
        r["structuredContent"]["cards"]
            .as_array()
            .unwrap_or_else(|| panic!("{r}"))
            .iter()
            .map(|c| c["path"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        paths(&shown),
        [
            "projects/aeris/grill/round-01.md",
            "projects/aeris/plan.md",
            "projects/aeris/tickets/TICK-002-login.md",
        ]
    );
    let cards = &shown["structuredContent"]["cards"];
    assert_eq!(
        cards[0]["action"],
        json!({ "kind": "answer", "label": "Answer 1 question" })
    );
    assert_eq!(cards[2]["action"]["label"], "Review TICK-002");
    assert_eq!(cards[1]["tickets"]["open"], 2);
    assert_eq!(cards[1]["tickets"]["total"], 2);
    // Grouped as the plan card lists them: Awaiting you before Next.
    assert_eq!(
        cards[1]["tickets"]["tickets"],
        json!([
            {
                "path": "projects/aeris/tickets/TICK-002-login.md",
                "id": "TICK-002",
                "title": "TICK-002: Login",
                "stage": null,
                "column": "awaiting-you",
                "group": "awaiting-you",
                "priority": null,
                "blocked_by": [],
            },
            {
                "path": "projects/aeris/tickets/TICK-003-logout.md",
                "id": "TICK-003",
                "title": "TICK-003: Logout",
                "stage": null,
                "column": "todo",
                "group": "next",
                "priority": null,
                "blocked_by": [],
            },
        ])
    );
    assert_eq!(
        paths(&with),
        [
            "projects/aeris/grill/round-01.md",
            "projects/aeris/plan.md",
            "projects/aeris/tickets/TICK-002-login.md",
            "projects/aeris/tickets/TICK-003-logout.md",
        ]
    );
    let rolled = &with["structuredContent"]["cards"][3];
    assert_eq!(rolled["rolled_up"], true);
    assert_eq!(rolled["plan"], "projects/aeris/plan.md");
}

#[test]
fn set_page_blocks_a_card_with_a_reason_and_leaving_blocked_clears_it() {
    let dirs = dirs();
    card_spaces(&dirs);
    let page = "notes/projects/aeris/tickets/TICK-002-api.md";
    put(
        &dirs,
        page,
        "---\ntype: ticket\nid: TICK-002\nstatus: doing\n---\n# TICK-002: API\n",
    );
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let blocked = mcp.call_tool(
        "set_page",
        json!({
            "path": "projects/aeris/tickets/TICK-002-api.md",
            "status": "blocked",
            "reason": "waiting on the API key"
        }),
    );
    assert_eq!(
        blocked["structuredContent"]["card"]["blocked_reason"], "waiting on the API key",
        "{blocked}"
    );
    assert_eq!(blocked["structuredContent"]["card"]["since"], "2026-01-16");
    assert_eq!(
        contents(&dirs, page),
        "---\ntype: ticket\nid: TICK-002\nstatus: blocked\nsince: 2026-01-16\n\
         blocked_reason: waiting on the API key\n---\n# TICK-002: API\n"
    );

    let ignored = mcp.call_tool(
        "set_page",
        json!({ "path": "projects/aeris/tickets/TICK-002-api.md", "priority": 2, "reason": "nope" }),
    );
    assert!(!contents(&dirs, page).contains("nope"), "{ignored}");

    let doing = mcp.call_tool(
        "set_page",
        json!({ "path": "projects/aeris/tickets/TICK-002-api.md", "status": "doing" }),
    );
    assert_eq!(
        doing["structuredContent"]["card"]["blocked_reason"],
        Value::Null,
        "{doing}"
    );
    assert!(!contents(&dirs, page).contains("blocked_reason"));

    // A reason with any other status is ignored.
    let todo = mcp.call_tool(
        "set_page",
        json!({ "path": "projects/aeris/tickets/TICK-002-api.md", "status": "todo", "reason": "not blocked" }),
    );
    assert_eq!(
        todo["structuredContent"]["card"]["column"], "todo",
        "{todo}"
    );
    assert!(!contents(&dirs, page).contains("not blocked"));
}
