//! Tasks (task lines with a status) and grill rounds. The server's clock is fixed with `SLATE_TODAY`.

use serde_json::{Value, json};

use crate::support::*;

#[test]
fn lists_the_task_tools_with_an_optional_space() {
    let dirs = dirs();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let response = mcp.request("tools/list", json!({}));

    let tools = response["result"]["tools"].as_array().unwrap();
    for (name, required) in [
        ("tasks", vec![]),
        ("set_task", vec!["id"]),
        ("answer_grill", vec!["path", "question"]),
    ] {
        let tool = tools
            .iter()
            .find(|t| t["name"] == name)
            .unwrap_or_else(|| panic!("no `{name}` tool: {response}"));
        let schema = &tool["inputSchema"];
        assert!(
            schema["properties"]["space"].is_object(),
            "{name}: {schema}"
        );
        let got: Vec<&str> = schema["required"]
            .as_array()
            .map(|r| r.iter().map(|v| v.as_str().unwrap()).collect())
            .unwrap_or_default();
        assert_eq!(got, required, "{name}: {schema}");
    }
}

#[test]
fn tasks_lists_every_space_or_one_and_filters() {
    let dirs = dirs();
    card_spaces(&dirs);
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let all = mcp.call_tool("tasks", json!({}));
    let work = mcp.call_tool("tasks", json!({ "space": "work" }));
    let this_week = mcp.call_tool("tasks", json!({ "done": "this-week" }));
    let grill = mcp.call_tool("tasks", json!({ "kind": "grill", "space": "notes" }));
    let scott = mcp.call_tool("tasks", json!({ "agent": "scott", "status": "blocked" }));
    let top = mcp.call_tool("tasks", json!({ "priority": 1, "project": "aeris" }));

    let titles = |result: &Value| -> Vec<String> {
        result["structuredContent"]["tasks"]
            .as_array()
            .unwrap_or_else(|| panic!("{result}"))
            .iter()
            .map(|c| c["title"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        titles(&all),
        [
            "Fix the login loop",
            "round 1: 1 of 2 open",
            "Old card",
            "Shipped",
            "Work thing"
        ]
    );
    assert_eq!(titles(&work), ["Work thing"]);
    assert_eq!(titles(&this_week), ["Shipped"]);
    assert_eq!(titles(&grill), ["round 1: 1 of 2 open"]);
    assert_eq!(titles(&scott), ["Work thing"]);
    assert_eq!(titles(&top), ["Fix the login loop"]);

    let mut first = all["structuredContent"]["tasks"][0].clone();
    let id = first["id"].take();
    assert!(
        id.as_str()
            .unwrap()
            .starts_with("projects/aeris/plan.md:6:"),
        "{id}"
    );
    assert_eq!(
        first,
        json!({
            "id": null,
            "space": "notes",
            "path": "projects/aeris/plan.md",
            "line": 6,
            "title": "Fix the login loop",
            "done": false,
            "status": "awaiting-you",
            "project": "aeris",
            "kind": "plan",
            "agent": "claude",
            "priority": 1,
            "done_date": null,
            "personal": false,
            "attributes": { "status": "awaiting-you", "priority": "1" }
        })
    );
    let round = &all["structuredContent"]["tasks"][1];
    assert_eq!(round["round"], json!({ "open": 1, "total": 2 }), "{round}");
    assert_eq!(round["kind"], "grill");
}

#[test]
fn set_task_ticks_with_todays_date_and_refuses_a_changed_line() {
    let dirs = dirs();
    card_spaces(&dirs);
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));
    let cards = mcp.call_tool("tasks", json!({ "space": "work" }));
    let id = cards["structuredContent"]["tasks"][0]["id"].clone();

    let ticked = mcp.call_tool(
        "set_task",
        json!({ "space": "work", "id": id, "done": true, "priority": 2 }),
    );
    let stale = mcp.call_tool(
        "set_task",
        json!({ "space": "work", "id": id, "done": false }),
    );

    assert_eq!(
        std::fs::read_to_string(dirs.home.join("work/todo.md")).unwrap(),
        "* [x] Work thing [status: blocked] [agent: scott] [priority: 2] [done: 2026-01-16]\n"
    );
    let result = &ticked["structuredContent"];
    assert_eq!(result["space"], "work", "{ticked}");
    assert_eq!(result["path"], "todo.md");
    assert_eq!(result["by"], json!({ "agent": "slate-tests" }));
    assert_eq!(result["task"]["done"], true);
    assert_eq!(result["task"]["done_date"], "2026-01-16");
    assert_eq!(
        error_text(&stale),
        "line 1 of `todo.md` has changed since it was read; read the tasks again"
    );
}

#[test]
fn set_task_status_and_its_errors() {
    let dirs = dirs();
    card_spaces(&dirs);
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));
    let cards = mcp.call_tool("tasks", json!({ "space": "notes", "priority": 1 }));
    let id = cards["structuredContent"]["tasks"][0]["id"].clone();

    let blocked = mcp.call_tool("set_task", json!({ "id": id, "status": "blocked" }));
    let id = blocked["structuredContent"]["task"]["id"].clone();
    let bad_status = mcp.call_tool("set_task", json!({ "id": id, "status": "doing" }));
    let nothing = mcp.call_tool("set_task", json!({ "id": id }));
    let bad_id = mcp.call_tool("set_task", json!({ "id": "plan.md", "done": true }));
    let bad_done = mcp.call_tool("tasks", json!({ "done": "yesterday" }));

    assert!(
        std::fs::read_to_string(dirs.home.join("notes/projects/aeris/plan.md"))
            .unwrap()
            .contains("* [ ] Fix the login loop [status: blocked] [priority: 1]\n"),
        "{blocked}"
    );
    assert_eq!(
        error_text(&bad_status),
        "`doing` isn't a task status; use awaiting-you, in-progress, blocked or todo"
    );
    assert_eq!(
        error_text(&nothing),
        "nothing to change: give a status, a priority or done"
    );
    assert!(error_text(&bad_id).contains("isn't a task id"), "{bad_id}");
    let text = bad_done.to_string();
    assert!(
        text.contains("this-week") && text.contains("last-week") && text.contains("open"),
        "{text}"
    );
}

#[test]
fn tasks_splits_personal_todos_from_agent_tasks_and_set_task_takes_todo() {
    let dirs = dirs();
    card_spaces(&dirs);
    put(
        &dirs,
        "notes/todo.md",
        "# Todo\n\n## Home\n* [ ] Book dentist [due: 2026-01-17]\n",
    );
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let personal = mcp.call_tool("tasks", json!({ "space": "notes", "personal": true }));
    let agent = mcp.call_tool(
        "tasks",
        json!({ "space": "notes", "personal": false, "done": "open" }),
    );
    let id = agent["structuredContent"]["tasks"][0]["id"].clone();
    let to_todo = mcp.call_tool(
        "set_task",
        json!({ "space": "notes", "id": id, "status": "todo" }),
    );

    let cards = |r: &Value| r["structuredContent"]["tasks"].as_array().unwrap().clone();
    let todos = cards(&personal);
    let todo = &todos[0];
    assert_eq!(todos.len(), 1, "{personal}");
    assert_eq!(todo["title"], "Book dentist");
    assert_eq!(todo["status"], "todo");
    assert_eq!(todo["personal"], true);
    assert_eq!(todo["group"], "Home");
    assert_eq!(todo["due"], "2026-01-17");
    let agent_cards = cards(&agent);
    let titles: Vec<&str> = agent_cards
        .iter()
        .map(|c| c["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Fix the login loop", "round 1: 1 of 2 open"]);
    assert_eq!(
        to_todo["structuredContent"]["task"]["personal"], true,
        "{to_todo}"
    );
    assert!(
        contents(&dirs, "notes/projects/aeris/plan.md")
            .contains("* [ ] Fix the login loop [status: todo] [priority: 1]\n")
    );
}

#[test]
fn set_task_without_space_on_another_spaces_card_names_its_space() {
    let dirs = dirs();
    card_spaces(&dirs);
    put(
        &dirs,
        "notes/todo.md",
        "* [ ] Notes thing [status: blocked]\n",
    );
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));
    let cards = mcp.call_tool("tasks", json!({ "space": "work" }));
    let id = cards["structuredContent"]["tasks"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let result = mcp.call_tool("set_task", json!({ "id": id, "status": "in-progress" }));

    assert_eq!(
        error_text(&result),
        format!(
            "Task `{id}` isn't in Space `notes`; it is in Space `work`: give `space: \"work\"`"
        )
    );
}

#[test]
fn answer_grill_accepts_or_answers_and_the_last_tick_answers_the_round() {
    let dirs = dirs();
    card_spaces(&dirs);
    let round = "projects/aeris/grill/round-01.md";
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-15"));

    let unknown = mcp.call_tool("answer_grill", json!({ "path": round, "question": "Q9" }));
    let answered = mcp.call_tool(
        "answer_grill",
        json!({ "path": round, "question": "Q2", "answer": "12 characters minimum" }),
    );
    let again = mcp.call_tool("answer_grill", json!({ "path": round, "question": "Q2" }));

    assert_eq!(
        std::fs::read_to_string(dirs.home.join("notes").join(round)).unwrap(),
        "---\ntype: grill-round\nstatus: answered\ndone: 2026-01-15\n---\n# Grill — round 1\n\n\
         * [x] **Q1 — Which database?**\n  * suggestion: SQLite\n  * answer:\n\
         * [x] **Q2 — Password rules?**\n  * suggestion: NIST\n  * answer: 12 characters minimum\n"
    );
    assert_eq!(
        answered["structuredContent"],
        json!({
            "space": "notes",
            "path": round,
            "by": { "agent": "slate-tests" },
            "created": false,
            "round": { "status": "answered", "open": 0, "total": 2 }
        }),
        "{answered}"
    );
    assert_eq!(
        error_text(&unknown),
        format!("no question `Q9` in `{round}`; its questions are Q1, Q2 (open: Q2)")
    );
    assert_eq!(
        error_text(&again),
        format!(
            "`Q2` in `{round}` is already answered; every question in this round is already answered"
        )
    );
    let unknown_after = mcp.call_tool("answer_grill", json!({ "path": round, "question": "Q9" }));
    assert_eq!(
        error_text(&unknown_after),
        format!("no question `Q9` in `{round}`; its questions are Q1, Q2 (all answered)")
    );
}

#[test]
fn answer_grill_accepts_the_suggestion_in_a_named_space() {
    let dirs = dirs();
    two_spaces(&dirs);
    let file = dirs.home.join("work/grill/round-02.md");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(
        &file,
        "---\ntype: grill-round\nstatus: awaiting-you\n---\n\
         * [ ] **Q1 — A?**\n  * suggestion: yes\n  * answer:\n\
         * [ ] **Q2 — B?**\n  * suggestion: no\n  * answer:\n",
    )
    .unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let accepted = mcp.call_tool(
        "answer_grill",
        json!({ "space": "work", "path": "grill/round-02.md", "question": "1" }),
    );

    assert_eq!(
        accepted["structuredContent"]["round"],
        json!({ "status": "awaiting-you", "open": 1, "total": 2 }),
        "{accepted}"
    );
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("* [x] **Q1 — A?**\n  * suggestion: yes\n  * answer:\n* [ ] **Q2")
    );
}
