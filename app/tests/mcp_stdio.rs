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
        let mut child = Command::new(env!("CARGO_BIN_EXE_slate"))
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
