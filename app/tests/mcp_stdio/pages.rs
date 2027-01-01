//! The Page tools: `read`, `write`, `edit`.

use serde_json::json;

use crate::support::*;

#[test]
fn lists_the_page_tools() {
    let dirs = dirs();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let response = mcp.request("tools/list", json!({}));

    let tools = response["result"]["tools"].as_array().unwrap();
    for name in ["read", "write", "edit"] {
        let tool = tools
            .iter()
            .find(|t| t["name"] == name)
            .unwrap_or_else(|| panic!("no `{name}` tool: {response}"));
        let schema = &tool["inputSchema"];
        assert!(
            schema["properties"]["space"].is_object(),
            "{name}: {schema}"
        );
        let required = schema["required"].as_array().unwrap();
        assert!(!required.contains(&json!("space")), "{name}: {schema}");
        assert!(required.contains(&json!("path")), "{name}: {schema}");
    }
}

#[test]
fn read_returns_a_page_from_the_default_or_a_named_space() {
    let dirs = dirs();
    two_spaces(&dirs);
    std::fs::write(dirs.home.join("notes/idea.md"), "# Idea\n").unwrap();
    std::fs::create_dir_all(dirs.home.join("work/plans")).unwrap();
    std::fs::write(
        dirs.home.join("work/plans/plan.md"),
        "---\ntype: plan\n---\n# Plan\n",
    )
    .unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let default = mcp.call_tool("read", json!({ "path": "idea.md" }));
    let work = mcp.call_tool("read", json!({ "path": "plans/plan.md", "space": "work" }));

    assert_eq!(default["content"][0]["text"], "# Idea\n", "{default}");
    assert_eq!(
        work["content"][0]["text"], "---\ntype: plan\n---\n# Plan\n",
        "{work}"
    );
}

#[test]
fn read_lists_a_pages_images_with_their_absolute_paths_after_its_text() {
    let dirs = dirs();
    two_spaces(&dirs);
    let text = "# Idea\n\n![diagram](assets/idea-1.png)\n![](https://example.com/x.png)\n";
    put(&dirs, "notes/plans/idea.md", text);
    put(&dirs, "notes/plans/assets/idea-1.png", "png");
    put(&dirs, "notes/plain.md", "# Plain\n");
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let read = mcp.call_tool("read", json!({ "path": "plans/idea.md" }));
    let plain = mcp.call_tool("read", json!({ "path": "plain.md" }));

    assert_eq!(read["content"][0]["text"], text, "{read}");
    let image = dirs.home.join("notes").join("plans/assets/idea-1.png");
    assert_eq!(
        read["content"][1]["text"],
        format!(
            "Images in this Page (open them to see them):\n- plans/assets/idea-1.png: {}",
            image.display()
        ),
        "{read}"
    );
    assert_eq!(read["content"].as_array().unwrap().len(), 2, "{read}");
    assert_eq!(plain["content"].as_array().unwrap().len(), 1, "{plain}");
}

#[test]
fn write_creates_a_page_attributed_to_the_connected_agent() {
    let dirs = dirs();
    two_spaces(&dirs);
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let result = mcp.call_tool(
        "write",
        json!({ "space": "work", "path": "plans/v1/plan.md", "text": "# Plan\n" }),
    );

    assert_eq!(
        result["structuredContent"],
        json!({
            "space": "work",
            "path": "plans/v1/plan.md",
            "by": { "agent": "slate-tests" },
            "created": true
        }),
        "{result}"
    );
    assert_eq!(
        std::fs::read_to_string(dirs.home.join("work/plans/v1/plan.md")).unwrap(),
        "# Plan\n"
    );
}

#[test]
fn write_in_a_space_whose_folder_is_missing_is_an_error() {
    let dirs = dirs();
    two_spaces(&dirs);
    std::fs::remove_dir(dirs.home.join("work")).unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let result = mcp.call_tool(
        "write",
        json!({ "space": "work", "path": "plans/plan.md", "text": "# Plan\n" }),
    );

    assert_eq!(
        error_text(&result),
        format!(
            "Space `work` folder `{}` doesn't exist",
            dirs.home.join("work").display()
        )
    );
    assert!(!dirs.home.join("work").exists());
}

#[cfg(unix)]
#[test]
fn write_and_read_refuse_a_symlink_out_of_the_space() {
    let dirs = dirs();
    two_spaces(&dirs);
    let outside = dirs.home.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.md"), "secret\n").unwrap();
    std::os::unix::fs::symlink(&outside, dirs.home.join("notes/ext")).unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let write = mcp.call_tool("write", json!({ "path": "ext/evil.md", "text": "evil\n" }));
    let read = mcp.call_tool("read", json!({ "path": "ext/secret.md" }));

    assert_eq!(
        error_text(&write),
        "`ext/evil.md` leads outside Space `notes` (through a symlink); \
         slate only reads and writes inside the Space folder"
    );
    assert!(error_text(&read).contains("leads outside Space `notes`"));
    assert!(!outside.join("evil.md").exists());
}

#[test]
fn write_keeps_a_pages_uid_and_edit_refuses_to_change_it() {
    let dirs = dirs();
    two_spaces(&dirs);
    std::fs::write(
        dirs.home.join("notes/spec.md"),
        "---\ntype: spec\nuid: k3f9x2qa\n---\n# Spec\n",
    )
    .unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    mcp.call_tool("read", json!({ "path": "spec.md" }));
    let write = mcp.call_tool(
        "write",
        json!({ "path": "spec.md", "text": "# Rewritten\n" }),
    );
    let edit = mcp.call_tool(
        "edit",
        json!({ "path": "spec.md", "old": "uid: k3f9x2qa", "new": "uid: zzzzzzzz" }),
    );

    assert_eq!(write["isError"], false, "{write}");
    assert_eq!(
        std::fs::read_to_string(dirs.home.join("notes/spec.md")).unwrap(),
        "---\nuid: k3f9x2qa\n---\n# Rewritten\n"
    );
    assert_eq!(
        error_text(&edit),
        "this edit changes the `uid: k3f9x2qa` of `spec.md`, and a Page UID \
         never changes; leave that line as it is"
    );
}

#[test]
fn edit_replaces_text_found_once() {
    let dirs = dirs();
    two_spaces(&dirs);
    std::fs::write(dirs.home.join("notes/todo.md"), "- [ ] one\n- [ ] two\n").unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let result = mcp.call_tool(
        "edit",
        json!({ "path": "todo.md", "old": "- [ ] two", "new": "- [x] two" }),
    );

    assert_eq!(
        result["structuredContent"],
        json!({
            "space": "notes",
            "path": "todo.md",
            "by": { "agent": "slate-tests" },
            "created": false
        }),
        "{result}"
    );
    assert_eq!(
        std::fs::read_to_string(dirs.home.join("notes/todo.md")).unwrap(),
        "- [ ] one\n- [x] two\n"
    );
}

#[test]
fn page_tool_errors_name_the_problem_and_the_options() {
    let dirs = dirs();
    two_spaces(&dirs);
    std::fs::write(dirs.home.join("notes/todo.md"), "- [ ] a\n- [ ] a\n").unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let unknown_space = mcp.call_tool("read", json!({ "path": "todo.md", "space": "wrok" }));
    let bad_path = mcp.call_tool("write", json!({ "path": "../x.md", "text": "x" }));
    let not_found = mcp.call_tool(
        "edit",
        json!({ "path": "todo.md", "old": "- [ ] b", "new": "" }),
    );
    let twice = mcp.call_tool(
        "edit",
        json!({ "path": "todo.md", "old": "- [ ] a", "new": "" }),
    );

    assert_eq!(
        error_text(&unknown_space),
        "no Space named `wrok`; the Spaces are: notes, work"
    );
    assert_eq!(
        error_text(&bad_path),
        "`../x.md` isn't a Page path: paths can't contain `..`"
    );
    assert!(
        error_text(&not_found).contains("isn't in `todo.md`"),
        "{not_found}"
    );
    assert!(error_text(&twice).contains("2 times"), "{twice}");
    assert!(!dirs.home.join("x.md").exists());
}
