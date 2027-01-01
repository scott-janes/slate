//! Links, Page UIDs, templates and read-only Spaces.

use serde_json::{Value, json};

use crate::support::*;

#[test]
fn lists_the_link_and_template_tools_with_an_optional_space() {
    let dirs = dirs();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let response = mcp.request("tools/list", json!({}));

    let tools = response["result"]["tools"].as_array().unwrap();
    for (name, required) in [
        ("resolve", vec!["path"]),
        ("templates", vec![]),
        ("create_from_template", vec!["template", "title"]),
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
        let mut got: Vec<&str> = schema["required"]
            .as_array()
            .map(|r| r.iter().map(|v| v.as_str().unwrap()).collect())
            .unwrap_or_default();
        got.sort();
        assert_eq!(got, required, "{name}: {schema}");
    }
}

#[test]
fn page_tools_take_a_path_uid_or_link_and_a_link_picks_its_space() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "work/plans/a.md", "---\nuid: k3f9x2qa\n---\n# A\n");
    put(
        &dirs,
        "work/grill/round-01.md",
        "---\ntype: grill-round\nuid: r0und001\nstatus: awaiting-you\n---\n\
         * [ ] **Q1 — A?**\n  * suggestion: yes\n  * answer:\n",
    );
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    for path in [
        "slate://work/page/k3f9x2qa",
        "slate://page/k3f9x2qa",
        "k3f9x2qa",
    ] {
        let read = mcp.call_tool("read", json!({ "path": path }));
        assert_eq!(
            read["content"][0]["text"], "---\nuid: k3f9x2qa\n---\n# A\n",
            "{path}: {read}"
        );
    }
    let edited = mcp.call_tool(
        "edit",
        json!({ "path": "slate://page/k3f9x2qa", "old": "# A", "new": "# A2" }),
    );
    let written = mcp.call_tool(
        "write",
        json!({ "path": "slate://work/open/plans/b%20c", "text": "# B\n" }),
    );
    let answered = mcp.call_tool(
        "answer_grill",
        json!({ "path": "slate://work/page/r0und001", "question": "Q1" }),
    );
    let conflict = mcp.call_tool(
        "read",
        json!({ "path": "slate://work/page/k3f9x2qa", "space": "notes" }),
    );

    assert_eq!(
        edited["structuredContent"],
        json!({ "space": "work", "path": "plans/a.md", "by": { "agent": "slate-tests" }, "created": false }),
        "{edited}"
    );
    assert_eq!(
        contents(&dirs, "work/plans/a.md"),
        "---\nuid: k3f9x2qa\n---\n# A2\n"
    );
    assert_eq!(
        written["structuredContent"]["path"], "plans/b c.md",
        "{written}"
    );
    assert_eq!(contents(&dirs, "work/plans/b c.md"), "# B\n");
    assert_eq!(
        answered["structuredContent"]["round"],
        json!({ "status": "answered", "open": 0, "total": 1 }),
        "{answered}"
    );
    assert_eq!(
        error_text(&conflict),
        "`slate://work/page/k3f9x2qa` is a link to Space `work`, not `notes`; \
         leave out `space` or give `work`"
    );
}

#[test]
fn page_tools_take_a_path_without_md_as_links_do() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "notes/plans/v1/plan.md", "# Plan\n");
    put(
        &dirs,
        "work/grill/round-01.md",
        "---\ntype: grill-round\nstatus: awaiting-you\n---\n\
         * [ ] **Q1 — A?**\n  * suggestion: yes\n  * answer:\n",
    );
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let read = mcp.call_tool("read", json!({ "path": "plans/v1/plan" }));
    let edited = mcp.call_tool(
        "edit",
        json!({ "path": "plans/v1/plan", "old": "# Plan", "new": "# Plan 2" }),
    );
    let written = mcp.call_tool(
        "write",
        json!({ "path": "inbox/idea", "text": "# Idea\n", "space": "work" }),
    );
    let answered = mcp.call_tool(
        "answer_grill",
        json!({ "path": "grill/round-01", "question": "Q1", "space": "work" }),
    );
    let resolved = mcp.call_tool("resolve", json!({ "path": "plans/v1/plan" }));
    let uid_shaped = mcp.call_tool("write", json!({ "path": "scratch1", "text": "# S\n" }));

    assert_eq!(read["content"][0]["text"], "# Plan\n", "{read}");
    assert_eq!(
        edited["structuredContent"]["path"], "plans/v1/plan.md",
        "{edited}"
    );
    assert_eq!(contents(&dirs, "notes/plans/v1/plan.md"), "# Plan 2\n");
    assert_eq!(
        written["structuredContent"]["path"], "inbox/idea.md",
        "{written}"
    );
    assert_eq!(contents(&dirs, "work/inbox/idea.md"), "# Idea\n");
    assert_eq!(
        answered["structuredContent"]["round"],
        json!({ "status": "answered", "open": 0, "total": 1 }),
        "{answered}"
    );
    assert_eq!(
        resolved["structuredContent"]["path"], "plans/v1/plan.md",
        "{resolved}"
    );
    assert_eq!(
        uid_shaped["structuredContent"]["path"], "scratch1.md",
        "a new Page at a UID-shaped name: {uid_shaped}"
    );
    assert_eq!(contents(&dirs, "notes/scratch1.md"), "# S\n");
}

#[test]
fn resolve_names_the_page_and_its_link_and_copy_link_adds_a_uid_once() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "work/plans/a.md", "---\nuid: k3f9x2qa\n---\n# A\n");
    put(&dirs, "notes/Inbox/my idea.md", "# Idea\n");
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let by_link = mcp.call_tool("resolve", json!({ "path": "slate://page/k3f9x2qa" }));
    let no_uid = mcp.call_tool("resolve", json!({ "path": "Inbox/my idea.md" }));
    let unchanged = contents(&dirs, "notes/Inbox/my idea.md");
    let copied = mcp.call_tool(
        "resolve",
        json!({ "path": "Inbox/my idea.md", "copy_link": true }),
    );
    let again = mcp.call_tool(
        "resolve",
        json!({ "path": "Inbox/my idea.md", "copy_link": true }),
    );
    let missing = mcp.call_tool("resolve", json!({ "path": "slate://page/nope0001" }));

    assert_eq!(
        by_link["structuredContent"],
        json!({
            "space": "work",
            "path": "plans/a.md",
            "name": "plans/a",
            "uid": "k3f9x2qa",
            "link": "slate://work/page/k3f9x2qa",
            "exists": true,
            "uid_added": false
        }),
        "{by_link}"
    );
    assert_eq!(
        no_uid["structuredContent"],
        json!({
            "space": "notes",
            "path": "Inbox/my idea.md",
            "name": "Inbox/my idea",
            "uid": null,
            "link": "slate://notes/open/Inbox/my%20idea",
            "exists": true,
            "uid_added": false
        }),
        "{no_uid}"
    );
    assert_eq!(unchanged, "# Idea\n");

    let uid = copied["structuredContent"]["uid"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(uid.len(), 8, "{copied}");
    assert!(
        uid.chars()
            .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
    );
    assert_eq!(copied["structuredContent"]["uid_added"], true, "{copied}");
    assert_eq!(
        copied["structuredContent"]["by"],
        json!({ "agent": "slate-tests" }),
        "the uid write is the calling agent's: {copied}"
    );
    assert_eq!(
        copied["structuredContent"]["link"],
        format!("slate://notes/page/{uid}")
    );
    assert_eq!(
        contents(&dirs, "notes/Inbox/my idea.md"),
        format!("---\nuid: {uid}\n---\n# Idea\n")
    );
    assert_eq!(again["structuredContent"]["uid"], uid.as_str(), "{again}");
    assert_eq!(again["structuredContent"]["uid_added"], false, "{again}");
    assert_eq!(again["structuredContent"].get("by"), None, "{again}");
    assert_eq!(
        error_text(&missing),
        "no Page has uid `nope0001` in any Space (notes, work)"
    );
}

#[test]
fn templates_lists_built_ins_and_space_overrides() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(
        &dirs,
        "work/templates/spec.md",
        "---\ntype: template\npage_type: spec\n---\n# {{title}}\n",
    );
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let notes = mcp.call_tool("templates", json!({}));
    let work = mcp.call_tool("templates", json!({ "space": "work" }));

    let names = |result: &Value| -> Vec<(String, String)> {
        result["structuredContent"]["templates"]
            .as_array()
            .unwrap_or_else(|| panic!("{result}"))
            .iter()
            .map(|t| {
                (
                    t["name"].as_str().unwrap().to_string(),
                    t["source"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    };
    let built_in = |name: &str| (name.to_string(), "built-in".to_string());
    assert_eq!(
        names(&notes),
        [
            "Plan",
            "Grill round",
            "Spec",
            "Ticket",
            "Review",
            "Retro",
            "Handoff",
            "ADR"
        ]
        .map(built_in)
    );
    assert_eq!(names(&work)[2], ("Spec".to_string(), "space".to_string()));
    assert_eq!(
        work["structuredContent"]["templates"][2],
        json!({ "name": "Spec", "source": "space", "path": "templates/spec.md", "page_type": "spec" })
    );
    assert_eq!(
        notes["structuredContent"]["templates"][3]["page_type"], "ticket",
        "{notes}"
    );
}

#[test]
fn create_from_template_fills_placeholders_into_the_inbox() {
    let dirs = dirs();
    two_spaces(&dirs);
    // The format document is every file in `docs/space-format/`.
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/space-format");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    let doc: String = files
        .iter()
        .map(|f| std::fs::read_to_string(f).unwrap())
        .collect();
    let fence = |id: &str| -> String {
        let start = doc.find(&format!("#### Example: {id}")).unwrap();
        let body = &doc[start..];
        let open = body.find("```markdown\n").unwrap() + "```markdown\n".len();
        let close = body[open..].find("\n```").unwrap();
        format!("{}\n", &body[open..open + close])
    };
    put(
        &dirs,
        "notes/templates/Decision.md",
        &fence("template-page"),
    );
    std::fs::create_dir_all(dirs.home.join("notes/Inbox")).unwrap();
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-14"));

    let created = mcp.call_tool(
        "create_from_template",
        json!({ "template": "Decision", "title": "Cache layer", "project": "aeris" }),
    );
    let ticket = mcp.call_tool(
        "create_from_template",
        json!({
            "space": "work",
            "template": "ticket",
            "title": "Pages",
            "values": { "id": "TICK-002" },
            "path": "plans/v1/tickets"
        }),
    );
    let unknown = mcp.call_tool(
        "create_from_template",
        json!({ "template": "Memo", "title": "x" }),
    );

    assert_eq!(
        created["structuredContent"],
        json!({
            "space": "notes",
            "path": "Inbox/Cache layer.md",
            "by": { "agent": "slate-tests" },
            "created": true
        }),
        "{created}"
    );
    assert_eq!(
        contents(&dirs, "notes/Inbox/Cache layer.md"),
        fence("template-create")
    );
    assert_eq!(
        ticket["structuredContent"]["path"], "plans/v1/tickets/Pages.md",
        "{ticket}"
    );
    assert!(
        contents(&dirs, "work/plans/v1/tickets/Pages.md")
            .starts_with("---\ntype: ticket\nproject: \nplan: {{plan}}\nid: TICK-002\n")
    );
    assert_eq!(
        error_text(&unknown),
        "no template `Memo` in Space `notes`; the templates are: \
         Plan, Grill round, Spec, Ticket, Review, Retro, Handoff, ADR, Decision"
    );
}

#[test]
fn a_read_only_space_refuses_every_mcp_write_and_still_reads() {
    let dirs = dirs();
    std::fs::create_dir_all(&dirs.config_dir).unwrap();
    std::fs::write(
        dirs.config_dir.join("config.toml"),
        "[[space]]\nname = \"notes\"\npath = \"~/notes\"\n\n\
         [[space]]\nname = \"work\"\npath = \"~/work\"\nmcp = \"read-only\"\n",
    )
    .unwrap();
    put(&dirs, "notes/keep.md", "# Keep\n");
    put(
        &dirs,
        "work/todo.md",
        "* [ ] Work thing [status: blocked]\n",
    );
    put(
        &dirs,
        "work/grill/round-01.md",
        "---\ntype: grill-round\nstatus: awaiting-you\n---\n\
         * [ ] **Q1 — A?**\n  * suggestion: yes\n  * answer:\n",
    );
    let before = |dirs: &Dirs| {
        [
            contents(dirs, "work/todo.md"),
            contents(dirs, "work/grill/round-01.md"),
        ]
    };
    let original = before(&dirs);
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);
    let card_id = mcp.call_tool("tasks", json!({ "space": "work" }))["structuredContent"]["tasks"]
        [0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let refused = [
        mcp.call_tool(
            "write",
            json!({ "space": "work", "path": "new.md", "text": "x" }),
        ),
        mcp.call_tool(
            "write",
            json!({ "path": "slate://work/open/new", "text": "x" }),
        ),
        mcp.call_tool(
            "edit",
            json!({ "space": "work", "path": "todo.md", "old": "Work", "new": "Play" }),
        ),
        mcp.call_tool(
            "set_task",
            json!({ "space": "work", "id": card_id, "done": true }),
        ),
        mcp.call_tool(
            "answer_grill",
            json!({ "space": "work", "path": "grill/round-01.md", "question": "Q1" }),
        ),
        mcp.call_tool(
            "create_from_template",
            json!({ "space": "work", "template": "Plan", "title": "Idea" }),
        ),
        mcp.call_tool(
            "resolve",
            json!({ "space": "work", "path": "todo.md", "copy_link": true }),
        ),
        mcp.call_tool(
            "set_page",
            json!({ "space": "work", "path": "todo.md", "status": "blocked" }),
        ),
    ];

    for result in &refused {
        assert_eq!(
            error_text(result),
            format!(
                "Space `work` is read-only for MCP (`mcp = \"read-only\"` in the Spaces config {}); \
                 reading works, but to write here set `mcp = \"read-write\"` for it",
                dirs.config_dir.join("config.toml").display()
            )
        );
    }
    assert_eq!(before(&dirs), original);
    assert!(!dirs.home.join("work/new.md").exists());
    assert!(!dirs.home.join("work/inbox").exists());

    let read = mcp.call_tool("read", json!({ "space": "work", "path": "todo.md" }));
    let resolved = mcp.call_tool("resolve", json!({ "space": "work", "path": "todo.md" }));
    let templates = mcp.call_tool("templates", json!({ "space": "work" }));
    mcp.call_tool("read", json!({ "path": "keep.md" }));
    let other = mcp.call_tool("write", json!({ "path": "keep.md", "text": "# Kept\n" }));
    assert_eq!(read["content"][0]["text"], original[0], "{read}");
    assert_eq!(
        resolved["structuredContent"]["path"], "todo.md",
        "{resolved}"
    );
    assert!(
        templates["structuredContent"]["templates"].is_array(),
        "{templates}"
    );
    assert_eq!(other["structuredContent"]["created"], false, "{other}");
}

#[test]
fn a_space_made_read_only_from_settings_refuses_the_next_mcp_write() {
    use slate_core::spaces::{McpAccess, SpacesConfig};
    let dirs = dirs();
    std::fs::create_dir_all(&dirs.config_dir).unwrap();
    std::fs::write(
        dirs.config_dir.join("config.toml"),
        "[[space]]\nname = \"notes\"\npath = \"~/notes\"\n",
    )
    .unwrap();
    put(&dirs, "notes/a.md", "# A\n");
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);
    mcp.call_tool("read", json!({ "path": "a.md" }));
    let before = mcp.call_tool(
        "write",
        json!({ "path": "a.md", "text": "# A, by Claude\n" }),
    );
    assert_eq!(before["structuredContent"]["created"], false, "{before}");

    SpacesConfig::new(&dirs.config_dir, &dirs.home)
        .set_mcp_access("notes", McpAccess::ReadOnly)
        .unwrap();
    let after = mcp.call_tool("write", json!({ "path": "a.md", "text": "# A, again\n" }));

    assert!(
        error_text(&after).starts_with("Space `notes` is read-only for MCP"),
        "{after}"
    );
    assert_eq!(contents(&dirs, "notes/a.md"), "# A, by Claude\n");
}
