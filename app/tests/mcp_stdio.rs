//! `slate mcp` over stdio: spawns the real binary and speaks JSON-RPC to it,
//! the way Claude Code does. Config and home are temp dirs.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::TempDir;

struct McpSession {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    next_id: u64,
}

impl McpSession {
    /// Starts `slate mcp` with the given config dir and home, and completes
    /// the initialize handshake.
    fn start(config_dir: &Path, home: &Path) -> Self {
        Self::start_on(config_dir, home, None)
    }

    /// Like `start`, with the server's clock fixed to `today` (`SLATE_TODAY`).
    fn start_on(config_dir: &Path, home: &Path, today: Option<&str>) -> Self {
        Self::start_with(config_dir, home, today, &[])
    }

    /// Like `start_on`, with more environment.
    fn start_with(
        config_dir: &Path,
        home: &Path,
        today: Option<&str>,
        env: &[(&str, &str)],
    ) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_slate"));
        if let Some(today) = today {
            command.env("SLATE_TODAY", today);
        }
        command.env_remove("SLATE_AGENT_SESSION");
        // Never the real caches or data, whatever the shell exports.
        command.env_remove("SLATE_CACHE_DIR");
        command.env_remove("SLATE_DATA_DIR");
        for (key, value) in env {
            command.env(key, value);
        }
        let mut child = command
            .arg("mcp")
            .env("SLATE_CONFIG_DIR", config_dir)
            .env("HOME", home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("spawn slate mcp");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut session = Self {
            child,
            stdin: Some(stdin),
            lines,
            next_id: 1,
        };
        let init = session.request(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": { "name": "slate-tests", "version": "0" }
            }),
        );
        assert_eq!(init["result"]["serverInfo"]["name"], "slate", "{init}");
        session.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        session
    }

    fn send(&mut self, message: Value) {
        let stdin = self.stdin.as_mut().expect("the session is open");
        writeln!(stdin, "{message}").unwrap();
        stdin.flush().unwrap();
    }

    /// Closes stdin, as a client leaving does, and waits (up to 10 s) for
    /// the server to exit.
    fn close(&mut self) -> std::process::ExitStatus {
        self.stdin.take();
        for _ in 0..100 {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("slate mcp didn't exit after stdin closed");
    }

    /// Sends a request and returns the response with the same id.
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let line = self
                .lines
                .recv_timeout(Duration::from_secs(10))
                .expect("slate mcp answered within 10s");
            let message: Value = serde_json::from_str(&line).expect("stdout is JSON-RPC");
            if message["id"] == id {
                return message;
            }
        }
    }

    fn call_tool(&mut self, name: &str, arguments: Value) -> Value {
        let response = self.request(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        response["result"].clone()
    }
}

impl Drop for McpSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Dirs {
    _root: TempDir,
    config_dir: PathBuf,
    home: PathBuf,
}

fn dirs() -> Dirs {
    let root = TempDir::new().unwrap();
    let config_dir = root.path().join("config/slate");
    let home = root.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    Dirs {
        config_dir,
        home,
        _root: root,
    }
}

#[test]
fn lists_the_spaces_tool() {
    let dirs = dirs();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let response = mcp.request("tools/list", json!({}));

    let names: Vec<&str> = response["result"]["tools"]
        .as_array()
        .expect("a tools array")
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"spaces"), "{response}");
}

#[test]
fn spaces_without_a_config_file_is_chalk_in_home() {
    let dirs = dirs();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let result = mcp.call_tool("spaces", json!({}));

    let chalk = dirs.home.join("chalk");
    assert_eq!(
        result["structuredContent"],
        json!({
            "default": "chalk",
            "spaces": [{ "name": "chalk", "path": chalk, "default": true, "mcp": "read-write" }]
        }),
        "{result}"
    );
}

#[test]
fn spaces_lists_the_configured_spaces_and_the_default() {
    let dirs = dirs();
    std::fs::create_dir_all(&dirs.config_dir).unwrap();
    std::fs::write(
        dirs.config_dir.join("config.toml"),
        r#"
[[space]]
name = "chalk"
path = "~/chalk"

[[space]]
name = "work"
path = "/Volumes/work/notes"
default = true
mcp = "read-only"
"#,
    )
    .unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let result = mcp.call_tool("spaces", json!({}));

    assert_eq!(
        result["structuredContent"],
        json!({
            "default": "work",
            "spaces": [
                { "name": "chalk", "path": dirs.home.join("chalk"), "default": false, "mcp": "read-write" },
                { "name": "work", "path": "/Volumes/work/notes", "default": true, "mcp": "read-only" }
            ]
        }),
        "{result}"
    );
}

#[test]
fn spaces_with_a_broken_config_is_a_tool_error_saying_what_is_wrong() {
    let dirs = dirs();
    std::fs::create_dir_all(&dirs.config_dir).unwrap();
    std::fs::write(
        dirs.config_dir.join("config.toml"),
        "[[space]]\nname = \"Work Notes\"\npath = \"~/w\"\n",
    )
    .unwrap();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let result = mcp.call_tool("spaces", json!({}));

    assert_eq!(result["isError"], true, "{result}");
    let text = result["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("config.toml"), "{text}");
    assert!(
        text.contains("`Work Notes` isn't a valid Space name"),
        "{text}"
    );
}

/// Config with two Spaces in the temp home: `notes` (default) and `work`.
fn two_spaces(dirs: &Dirs) {
    std::fs::create_dir_all(&dirs.config_dir).unwrap();
    std::fs::write(
        dirs.config_dir.join("config.toml"),
        "[[space]]\nname = \"notes\"\npath = \"~/notes\"\ndefault = true\n\n\
         [[space]]\nname = \"work\"\npath = \"~/work\"\n",
    )
    .unwrap();
    std::fs::create_dir_all(dirs.home.join("notes")).unwrap();
    std::fs::create_dir_all(dirs.home.join("work")).unwrap();
}

fn error_text(result: &Value) -> String {
    assert_eq!(result["isError"], true, "{result}");
    result["content"][0]["text"].as_str().unwrap().to_string()
}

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
    let image = dirs.home.join("notes/plans/assets/idea-1.png");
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

// Cards and grill rounds. The server's clock is fixed with `SLATE_TODAY`.

#[test]
fn lists_the_card_tools_with_an_optional_space() {
    let dirs = dirs();
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let response = mcp.request("tools/list", json!({}));

    let tools = response["result"]["tools"].as_array().unwrap();
    for (name, required) in [
        ("cards", vec![]),
        ("set_card", vec!["id"]),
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

/// `notes` (default) has a plan and a grill round; `work` has one Card.
fn card_spaces(dirs: &Dirs) {
    two_spaces(dirs);
    let put = |path: &str, text: &str| {
        let file = dirs.home.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    put(
        "notes/projects/aeris/plan.md",
        "---\ntype: plan\n---\n# Plan\n\n\
         * [ ] Fix the login loop [status: awaiting-you] [priority: 1]\n\
         * [x] Old card [status: in-progress] [done: 2026-01-09]\n\
         * [x] Shipped [status: in-progress] [done: 2026-01-12]\n",
    );
    put(
        "notes/projects/aeris/grill/round-01.md",
        "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill — round 1\n\n\
         * [x] **Q1 — Which database?**\n  * suggestion: SQLite\n  * answer:\n\
         * [ ] **Q2 — Password rules?**\n  * suggestion: NIST\n  * answer:\n",
    );
    put(
        "work/todo.md",
        "* [ ] Work thing [status: blocked] [agent: scott]\n",
    );
}

#[test]
fn cards_lists_every_space_or_one_and_filters() {
    let dirs = dirs();
    card_spaces(&dirs);
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let all = mcp.call_tool("cards", json!({}));
    let work = mcp.call_tool("cards", json!({ "space": "work" }));
    let this_week = mcp.call_tool("cards", json!({ "done": "this-week" }));
    let grill = mcp.call_tool("cards", json!({ "kind": "grill", "space": "notes" }));
    let scott = mcp.call_tool("cards", json!({ "agent": "scott", "status": "blocked" }));
    let top = mcp.call_tool("cards", json!({ "priority": 1, "project": "aeris" }));

    let titles = |result: &Value| -> Vec<String> {
        result["structuredContent"]["cards"]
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

    let mut first = all["structuredContent"]["cards"][0].clone();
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
    let round = &all["structuredContent"]["cards"][1];
    assert_eq!(round["round"], json!({ "open": 1, "total": 2 }), "{round}");
    assert_eq!(round["kind"], "grill");
}

#[test]
fn set_card_ticks_with_todays_date_and_refuses_a_changed_line() {
    let dirs = dirs();
    card_spaces(&dirs);
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));
    let cards = mcp.call_tool("cards", json!({ "space": "work" }));
    let id = cards["structuredContent"]["cards"][0]["id"].clone();

    let ticked = mcp.call_tool(
        "set_card",
        json!({ "space": "work", "id": id, "done": true, "priority": 2 }),
    );
    let stale = mcp.call_tool(
        "set_card",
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
    assert_eq!(result["card"]["done"], true);
    assert_eq!(result["card"]["done_date"], "2026-01-16");
    assert_eq!(
        error_text(&stale),
        "line 1 of `todo.md` has changed since it was read; read the Cards again"
    );
}

#[test]
fn set_card_status_and_its_errors() {
    let dirs = dirs();
    card_spaces(&dirs);
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));
    let cards = mcp.call_tool("cards", json!({ "space": "notes", "priority": 1 }));
    let id = cards["structuredContent"]["cards"][0]["id"].clone();

    let blocked = mcp.call_tool("set_card", json!({ "id": id, "status": "blocked" }));
    let id = blocked["structuredContent"]["card"]["id"].clone();
    let bad_status = mcp.call_tool("set_card", json!({ "id": id, "status": "doing" }));
    let nothing = mcp.call_tool("set_card", json!({ "id": id }));
    let bad_id = mcp.call_tool("set_card", json!({ "id": "plan.md", "done": true }));
    let bad_done = mcp.call_tool("cards", json!({ "done": "yesterday" }));

    assert!(
        std::fs::read_to_string(dirs.home.join("notes/projects/aeris/plan.md"))
            .unwrap()
            .contains("* [ ] Fix the login loop [status: blocked] [priority: 1]\n"),
        "{blocked}"
    );
    assert_eq!(
        error_text(&bad_status),
        "`doing` isn't a Card status; use awaiting-you, in-progress, blocked or todo"
    );
    assert_eq!(
        error_text(&nothing),
        "nothing to change: give a status, a priority or done"
    );
    assert!(error_text(&bad_id).contains("isn't a Card id"), "{bad_id}");
    let text = bad_done.to_string();
    assert!(
        text.contains("this-week") && text.contains("last-week") && text.contains("open"),
        "{text}"
    );
}

#[test]
fn cards_splits_personal_todos_from_agent_cards_and_set_card_takes_todo() {
    let dirs = dirs();
    card_spaces(&dirs);
    put(
        &dirs,
        "notes/todo.md",
        "# Todo\n\n## Home\n* [ ] Book dentist [due: 2026-01-17]\n",
    );
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let personal = mcp.call_tool("cards", json!({ "space": "notes", "personal": true }));
    let agent = mcp.call_tool(
        "cards",
        json!({ "space": "notes", "personal": false, "done": "open" }),
    );
    let id = agent["structuredContent"]["cards"][0]["id"].clone();
    let to_todo = mcp.call_tool(
        "set_card",
        json!({ "space": "notes", "id": id, "status": "todo" }),
    );

    let cards = |r: &Value| r["structuredContent"]["cards"].as_array().unwrap().clone();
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
        to_todo["structuredContent"]["card"]["personal"], true,
        "{to_todo}"
    );
    assert!(
        contents(&dirs, "notes/projects/aeris/plan.md")
            .contains("* [ ] Fix the login loop [status: todo] [priority: 1]\n")
    );
}

#[test]
fn set_card_without_space_on_another_spaces_card_names_its_space() {
    let dirs = dirs();
    card_spaces(&dirs);
    put(
        &dirs,
        "notes/todo.md",
        "* [ ] Notes thing [status: blocked]\n",
    );
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));
    let cards = mcp.call_tool("cards", json!({ "space": "work" }));
    let id = cards["structuredContent"]["cards"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let result = mcp.call_tool("set_card", json!({ "id": id, "status": "in-progress" }));

    assert_eq!(
        error_text(&result),
        format!(
            "Card `{id}` isn't in Space `notes`; it is in Space `work`: give `space: \"work\"`"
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

// Links, Page UIDs and templates.

fn put(dirs: &Dirs, path: &str, text: &str) {
    let file = dirs.home.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn contents(dirs: &Dirs, path: &str) -> String {
    std::fs::read_to_string(dirs.home.join(path)).unwrap()
}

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
    let doc = include_str!("../../docs/space-format.md");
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
    let card_id = mcp.call_tool("cards", json!({ "space": "work" }))["structuredContent"]["cards"]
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
            "set_card",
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

// Page cards: the agent Board's one card per Page.

#[test]
fn page_cards_lists_one_card_per_page_with_its_column_and_set_page_moves_it() {
    let dirs = dirs();
    card_spaces(&dirs);
    put(
        &dirs,
        "notes/projects/aeris/tickets/TICK-001-schema.md",
        "---\ntype: ticket\nid: TICK-001\nstate: doing\n---\n# TICK-001: Schema\n\n\
         * [ ] Users table [status: in-progress]\n* [x] Sessions\n",
    );
    let mut mcp = McpSession::start_on(&dirs.config_dir, &dirs.home, Some("2026-01-16"));

    let all = mcp.call_tool("page_cards", json!({ "space": "notes" }));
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
            ("projects/aeris/tickets/TICK-001-schema.md", "in-progress"),
        ]
    );
    let ticket = &cards[2];
    assert_eq!(ticket["title"], "TICK-001: Schema");
    assert_eq!(ticket["kind"], "ticket");
    assert_eq!(ticket["state"], "doing");
    assert_eq!(ticket["progress"], json!({ "open": 1, "total": 2 }));
    assert_eq!(cards[0]["round"], json!({ "open": 1, "total": 2 }));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"page_cards") && names.contains(&"set_page"),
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
            .starts_with("---\ntype: ticket\nid: TICK-001\nstate: blocked\npriority: 1\n---\n"),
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
        contents(&dirs, "notes/projects/aeris/plan.md")
            .starts_with("---\ntype: plan\nstatus: done\ndone: 2026-01-16\n---\n")
    );
    let only_blocked = mcp.call_tool("page_cards", json!({ "status": "blocked" }));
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
        json!({ "path": "projects/aeris/plan.md", "status": "doing" }),
    );
    assert_eq!(
        error_text(&bad),
        "`doing` isn't a Board column; use awaiting-you, todo, in-progress, blocked or done"
    );
}

#[test]
fn page_cards_follows_the_board_rule_and_can_include_rolled_up_tickets() {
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

    let shown = mcp.call_tool("page_cards", json!({ "space": "notes" }));
    let with = mcp.call_tool("page_cards", json!({ "space": "notes", "rolled_up": true }));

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

// Waiting for answers and presence.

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

    let file = dirs.home.join("Library/Caches/slate/.presence/run-7.json");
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

fn walk(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path.display().to_string());
        }
    }
    out
}

// Full-text search.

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
    assert!(dirs.home.join("Library/Caches/slate/notes/search").is_dir());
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
    assert!(!dirs.home.join("Library/Caches/slate/.models").exists());
    assert!(
        !dirs
            .home
            .join("Library/Caches/slate/notes/semantic")
            .exists()
    );
}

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
    assert!(!dirs.home.join("Library/Caches/slate/.models").exists());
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
        dirs.home
            .join("Library/Caches/slate/notes/semantic")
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

/// Runs git in `dir` as the tests' user.
fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=Tester", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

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
