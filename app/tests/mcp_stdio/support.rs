//! The harness: a real `slate mcp` process spoken to over JSON-RPC, and
//! the temp dirs it runs in.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::TempDir;

pub struct McpSession {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    next_id: u64,
}

impl McpSession {
    /// Starts `slate mcp` with the given config dir and home, and completes
    /// the initialize handshake.
    pub fn start(config_dir: &Path, home: &Path) -> Self {
        Self::start_on(config_dir, home, None)
    }

    /// Like `start`, with the server's clock fixed to `today` (`SLATE_TODAY`).
    pub fn start_on(config_dir: &Path, home: &Path, today: Option<&str>) -> Self {
        Self::start_with(config_dir, home, today, &[])
    }

    /// Like `start_on`, with more environment.
    pub fn start_with(
        config_dir: &Path,
        home: &Path,
        today: Option<&str>,
        env: &[(&str, &str)],
    ) -> Self {
        let mut session = Self::spawn(config_dir, home, today, env);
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

    /// Starts `slate mcp` with no `initialize` handshake, as a client on the
    /// stateless protocol (2026-07-28) does: each request carries its own
    /// client context in `_meta`.
    pub fn start_stateless(config_dir: &Path, home: &Path, env: &[(&str, &str)]) -> Self {
        Self::spawn(config_dir, home, None, env)
    }

    fn spawn(config_dir: &Path, home: &Path, today: Option<&str>, env: &[(&str, &str)]) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_slate"));
        if let Some(today) = today {
            command.env("SLATE_TODAY", today);
        }
        command.env_remove("SLATE_AGENT_SESSION");
        command.env_remove("SLATE_AGENT");
        // Never the real caches or data, whatever the shell exports.
        command.env_remove("SLATE_CACHE_DIR");
        command.env_remove("SLATE_DATA_DIR");
        for platform in ["LOCALAPPDATA", "APPDATA", "XDG_CACHE_HOME", "XDG_DATA_HOME"] {
            command.env_remove(platform);
        }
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
        Self {
            child,
            stdin: Some(stdin),
            lines,
            next_id: 1,
        }
    }

    pub fn send(&mut self, message: Value) {
        let stdin = self.stdin.as_mut().expect("the session is open");
        writeln!(stdin, "{message}").unwrap();
        stdin.flush().unwrap();
    }

    /// Closes stdin, as a client leaving does, and waits (up to 10 s) for
    /// the server to exit.
    pub fn close(&mut self) -> std::process::ExitStatus {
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
    pub fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.ask(method, params);
        self.answer(id)
    }

    /// Sends a request without waiting for its response; its id.
    pub fn ask(&mut self, method: &str, params: Value) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        id
    }

    /// The response to request `id`; any other that comes first is dropped.
    pub fn answer(&mut self, id: u64) -> Value {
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

    pub fn call_tool(&mut self, name: &str, arguments: Value) -> Value {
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

pub struct Dirs {
    pub _root: TempDir,
    pub config_dir: PathBuf,
    pub home: PathBuf,
}

pub fn dirs() -> Dirs {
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

/// Config with two Spaces in the temp home: `notes` (default) and `work`.
pub fn two_spaces(dirs: &Dirs) {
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

pub fn error_text(result: &Value) -> String {
    assert_eq!(result["isError"], true, "{result}");
    result["content"][0]["text"].as_str().unwrap().to_string()
}

pub fn put(dirs: &Dirs, path: &str, text: &str) {
    let file = dirs.home.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

pub fn contents(dirs: &Dirs, path: &str) -> String {
    std::fs::read_to_string(dirs.home.join(path)).unwrap()
}

pub fn walk(dir: &Path) -> Vec<String> {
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

/// Runs git in `dir` as the tests' user.
pub fn git(dir: &Path, args: &[&str]) -> String {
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

/// `notes` (default) has a plan and a grill round; `work` has one Card.
pub fn card_spaces(dirs: &Dirs) {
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
