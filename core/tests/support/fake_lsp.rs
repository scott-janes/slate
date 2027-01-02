//! A language server for the tests: it speaks the protocol over stdio and
//! answers from a JSON file, its one argument. It can misbehave too.
//!
//! - `hover`: what it says at each `"<line>:<character>"` (both from 0), a
//!   `Hover`; or a string, what it does instead: `crash`, `crash once` (only
//!   the first server started from this file), `hang`, `garbage`, `error`.
//! - `definition`: where it says what is at each of them is defined, `$ROOT`
//!   in it being the `rootUri` it was given, and `$PATH` that with no `file://`.
//! - `start`: what it does instead of answering `initialize`, the same words
//!   and `huge` (says a length no message has).
//! - `encoding`: the `positionEncoding` it answers.
//! - `asks`: requests it makes, and waits for the answers to, before it
//!   answers `initialize`.
//! - `stubborn`: it doesn't end when told to, and has started a program
//!   (not on Windows, where slate ends only the server itself).
//!
//! What it was started with and every message it gets is a line of
//! `<file>.log`. While it (or its program) runs it holds `<file>.lock`.

use std::cell::OnceCell;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

fn main() {
    let file = PathBuf::from(std::env::args().nth(1).expect("a JSON file"));
    // Read too: Windows locks no file that is open only for appending.
    let held = OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(beside(&file, "lock"))
        .unwrap();
    held.lock_shared().unwrap();
    if std::env::args().nth(2).is_some() {
        forever();
    }
    let fake = Fake {
        says: serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap(),
        file,
        root: OnceCell::new(),
    };
    fake.note(&json!({
        "cwd": std::env::current_dir().unwrap(),
        "path": std::env::var("PATH").unwrap(),
    }));
    fake.serve();
}

fn beside(file: &Path, extension: &str) -> PathBuf {
    PathBuf::from(format!("{}.{extension}", file.display()))
}

fn forever() -> ! {
    loop {
        std::thread::sleep(Duration::from_secs(60));
    }
}

struct Fake {
    says: Value,
    file: PathBuf,
    /// The `rootUri` it was given.
    root: OnceCell<String>,
}

impl Fake {
    fn serve(&self) {
        let mut from = BufReader::new(std::io::stdin().lock());
        let stubborn = self.says["stubborn"] == true;
        let program = (stubborn && cfg!(unix)).then(|| {
            let mut program = std::process::Command::new(std::env::current_exe().unwrap());
            program.arg(&self.file).arg("program").spawn().unwrap()
        });
        while let Some(message) = self.next(&mut from) {
            let id = &message["id"];
            match message["method"].as_str() {
                Some("initialize") => {
                    let root = message["params"]["rootUri"].as_str().unwrap();
                    self.root.set(root.to_string()).unwrap();
                    for (n, asks) in self.says["asks"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        let mut asks = asks.clone();
                        asks["id"] = json!(format!("fake-{n}"));
                        say(&asks);
                        while self.next(&mut from).unwrap()["id"] != asks["id"] {}
                    }
                    if let Some(what) = self.says["start"].as_str() {
                        self.misbehave(what);
                    }
                    let encoding = &self.says["encoding"];
                    say(&json!({ "id": id, "result": {
                        "capabilities": {
                            "hoverProvider": true, "definitionProvider": true,
                            "positionEncoding": encoding,
                        },
                    } }));
                }
                Some("textDocument/hover") => {
                    let at = &message["params"]["position"];
                    let said = &self.says["hover"][format!("{}:{}", at["line"], at["character"])];
                    match said.as_str() {
                        Some("error") => {
                            let error = json!({ "code": -32801, "message": "content modified" });
                            say(&json!({ "id": id, "error": error }));
                            continue;
                        }
                        Some(what) => self.misbehave(what),
                        None => {}
                    }
                    say(&json!({ "method": "window/logMessage", "params": { "message": "hm" } }));
                    say(&json!({ "id": id, "result": said }));
                }
                Some("textDocument/definition") => {
                    let at = &message["params"]["position"];
                    let at = format!("{}:{}", at["line"], at["character"]);
                    let said = self.says["definition"][at].to_string();
                    let root = self.root.get().unwrap();
                    let said = said
                        .replace("$ROOT", root)
                        .replace("$PATH", root.strip_prefix("file://").unwrap());
                    let said: Value = serde_json::from_str(&said).unwrap();
                    say(&json!({ "id": id, "result": said }));
                }
                Some("shutdown") if !stubborn => say(&json!({ "id": id, "result": null })),
                Some("exit") if !stubborn => return,
                _ => {}
            }
        }
        if let Some(mut program) = program {
            program.wait().unwrap();
        }
    }

    fn misbehave(&self, what: &str) {
        let mut out = std::io::stdout().lock();
        match what {
            "crash once" if File::create_new(beside(&self.file, "crashed")).is_err() => {}
            "crash" | "crash once" => {
                eprintln!("error: no such toolchain");
                std::process::exit(1);
            }
            "garbage" => writeln!(out, "Hello from a server").unwrap(),
            "huge" => write!(out, "Content-Length: 99999999999\r\n\r\n{{").unwrap(),
            "hang" => forever(),
            other => panic!("the fake can't do `{other}`"),
        }
        // Nothing it says now is read.
        if !what.starts_with("crash") {
            out.flush().unwrap();
            forever();
        }
    }

    fn next(&self, from: &mut impl BufRead) -> Option<Value> {
        let mut length = 0;
        loop {
            let mut line = String::new();
            if from.read_line(&mut line).ok()? == 0 {
                return None;
            }
            match line.trim_end().strip_prefix("Content-Length: ") {
                Some(n) => length = n.parse().unwrap(),
                None if line == "\r\n" => break,
                None => panic!("not a header: {line}"),
            }
        }
        let mut body = vec![0; length];
        from.read_exact(&mut body).ok()?;
        let message = serde_json::from_slice(&body).unwrap();
        self.note(&message);
        Some(message)
    }

    fn note(&self, what: &Value) {
        let log = beside(&self.file, "log");
        let mut log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
            .unwrap();
        writeln!(log, "{what}").unwrap();
    }
}

/// Sends a message, its headers as no two servers write them.
fn say(message: &Value) {
    let mut message = message.clone();
    message["jsonrpc"] = json!("2.0");
    let body = message.to_string();
    let mut out = std::io::stdout().lock();
    let length = body.len();
    write!(
        out,
        "Content-Type: application/vscode-jsonrpc; charset=utf-8\r\ncontent-length:{length}\r\n\r\n{body}"
    )
    .unwrap();
    out.flush().unwrap();
}
