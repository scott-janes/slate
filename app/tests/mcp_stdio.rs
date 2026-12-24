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
    stdin: ChildStdin,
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
        let mut command = Command::new(env!("CARGO_BIN_EXE_slate"));
        if let Some(today) = today {
            command.env("SLATE_TODAY", today);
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
            stdin,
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
        writeln!(self.stdin, "{message}").unwrap();
        self.stdin.flush().unwrap();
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
            "spaces": [{ "name": "chalk", "path": chalk, "default": true }]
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
                { "name": "chalk", "path": dirs.home.join("chalk"), "default": false },
                { "name": "work", "path": "/Volumes/work/notes", "default": true }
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
            "Grill — round 1: 1 of 2 open",
            "Old card",
            "Shipped",
            "Work thing"
        ]
    );
    assert_eq!(titles(&work), ["Work thing"]);
    assert_eq!(titles(&this_week), ["Shipped"]);
    assert_eq!(titles(&grill), ["Grill — round 1: 1 of 2 open"]);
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
        "`doing` isn't a Card status; use awaiting-you, in-progress or blocked"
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
        format!("`Q2` in `{round}` is already answered; the open questions are none")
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
