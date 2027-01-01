//! One running language server: its process, and asking it things. Three
//! threads serve it: one writes what it is sent (so a server that doesn't
//! read holds nobody up), one reads what it says and hands each answer to who
//! asked, one empties its log. The server may ask things too; it gets a
//! proper answer, though slate has nothing to tell it.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Stdio};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::table::Launch;
use super::{Patience, Position, framing, is_under};
use crate::sync::Locked;

/// How many messages wait for a server that isn't reading; one more and it
/// counts as ended.
const WAITING: usize = 256;
/// How long it gets to answer `shutdown`, and to end after it.
const GOODBYE: Duration = Duration::from_millis(500);
/// The most of its log's last line that is quoted (in characters).
const LOG: usize = 300;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LspError {
    /// It ended, or what it sends can't be read: why.
    #[error("{0}")]
    Ended(String),
    /// What the user is told of a server that isn't started any more.
    #[error("{0}")]
    GivenUp(String),
    #[error("it didn't answer in time")]
    Slow,
    /// It answered with an error.
    #[error("{0}")]
    Refused(String),
}

pub struct Client {
    launch: Launch,
    /// The checkout it runs in.
    pub root: PathBuf,
    patience: Patience,
    child: Mutex<Option<Child>>,
    to: SyncSender<Value>,
    shared: Arc<Shared>,
    /// Whether `initialize` went well, once it is done.
    ready: OnceLock<Result<(), LspError>>,
    /// The files it was told of.
    opened: Mutex<Vec<String>>,
    ids: AtomicI64,
}

#[derive(Default)]
struct Shared {
    asked: Mutex<Asked>,
    ended: Condvar,
    /// The last line of its log.
    log: Mutex<String>,
}

#[derive(Default)]
struct Asked {
    /// Who waits for the answer to each question.
    waiting: HashMap<i64, mpsc::Sender<Result<Value, LspError>>>,
    /// Why nothing more comes from it.
    ended: Option<String>,
}

impl Client {
    /// Starts the server for the checkout at `root`; the error says why it
    /// can't be.
    pub fn start(launch: &Launch, root: &Path, patience: Patience) -> Result<Self, String> {
        let mut command = crate::platform::command(&launch.program);
        command
            .args(&launch.args)
            .current_dir(root)
            .env("PATH", &launch.path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // So that what it starts ends with it.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command
            .spawn()
            .map_err(|e| format!("can't start {}: {e}", launch.program.display()))?;
        let shared = Arc::new(Shared::default());
        let (to, messages) = mpsc::sync_channel(WAITING);
        if let Some(stdin) = child.stdin.take() {
            std::thread::spawn(move || write_all(stdin, &messages));
        }
        let log = child.stderr.take().map(|stderr| {
            let shared = shared.clone();
            std::thread::spawn(move || keep_last_line(BufReader::new(stderr), &shared.log))
        });
        if let Some(stdout) = child.stdout.take() {
            let (shared, to, options) = (shared.clone(), to.clone(), launch.options());
            let section = launch.server.name;
            std::thread::spawn(move || {
                let why = match read_all(stdout, &shared, &to, section, &options) {
                    Some(why) => why,
                    None => format!("it ended{}", last_words(log, &shared)),
                };
                shared.end(why);
            });
        }
        Ok(Self {
            launch: launch.clone(),
            root: root.to_path_buf(),
            patience,
            child: Mutex::new(Some(child)),
            to,
            shared,
            ready: OnceLock::new(),
            opened: Mutex::default(),
            ids: AtomicI64::new(1),
        })
    }

    /// Returns once it can be asked things; the first call introduces slate.
    pub fn ready(&self) -> Result<(), LspError> {
        self.ready.get_or_init(|| self.initialize()).clone()
    }

    fn initialize(&self) -> Result<(), LspError> {
        let ended = |why: &str| LspError::Ended(why.to_string());
        let root = uri_of(&self.root.to_string_lossy());
        let answer = self
            .request(
                "initialize",
                json!({
                    // A server ends by itself when slate is gone.
                    "processId": std::process::id(),
                    "clientInfo": { "name": "slate", "version": env!("CARGO_PKG_VERSION") },
                    "rootUri": root,
                    "workspaceFolders": [{ "uri": root, "name": "review" }],
                    "initializationOptions": self.launch.options(),
                    "capabilities": {
                        "general": { "positionEncodings": ["utf-16"] },
                        "textDocument": {
                            "synchronization": {},
                            "hover": { "contentFormat": ["markdown", "plaintext"] },
                            "definition": { "linkSupport": true },
                        },
                    },
                }),
                self.patience.start,
            )
            .map_err(|e| match e {
                LspError::Slow => ended("it didn't start in time"),
                LspError::Refused(why) => LspError::Ended(why),
                e => e,
            })?;
        match answer["capabilities"]["positionEncoding"].as_str() {
            None | Some("utf-16") => self.notify("initialized", json!({})),
            Some(_) => Err(ended("it counts columns in a way slate doesn't")),
        }
    }

    /// Tells it of a file and its text, the first time.
    pub fn did_open(&self, uri: &str, language: &str, text: &str) -> Result<(), LspError> {
        // Held while it is sent: nobody asks about it before that.
        let mut opened = self.opened.locked();
        if opened.iter().any(|o| o == uri) {
            return Ok(());
        }
        self.notify(
            "textDocument/didOpen",
            json!({ "textDocument": { "uri": uri, "languageId": language, "version": 1, "text": text } }),
        )?;
        opened.push(uri.to_string());
        Ok(())
    }

    /// Its `Hover` for a place, `null` when it has none.
    pub fn hover(&self, uri: &str, at: Position) -> Result<Value, LspError> {
        self.ask_at("textDocument/hover", uri, at)
    }

    /// Where it says what is at a place is defined, in any of the shapes
    /// `definition::places` reads.
    pub fn definition(&self, uri: &str, at: Position) -> Result<Value, LspError> {
        self.ask_at("textDocument/definition", uri, at)
    }

    fn ask_at(&self, method: &str, uri: &str, at: Position) -> Result<Value, LspError> {
        self.request(
            method,
            json!({
                "textDocument": { "uri": uri },
                "position": { "line": at.line.saturating_sub(1), "character": at.column },
            }),
            self.patience.answer,
        )
    }

    fn request(&self, method: &str, params: Value, wait: Duration) -> Result<Value, LspError> {
        let id = self.ids.fetch_add(1, Ordering::Relaxed);
        let (answer, answered) = mpsc::channel();
        {
            let mut asked = self.shared.asked.locked();
            if let Some(why) = &asked.ended {
                return Err(LspError::Ended(why.clone()));
            }
            asked.waiting.insert(id, answer);
        }
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        match answered.recv_timeout(wait) {
            Ok(answer) => answer,
            Err(RecvTimeoutError::Timeout) => {
                self.shared.asked.locked().waiting.remove(&id);
                let _ = self.notify("$/cancelRequest", json!({ "id": id }));
                Err(LspError::Slow)
            }
            Err(RecvTimeoutError::Disconnected) => Err(self.why()),
        }
    }

    fn notify(&self, method: &str, params: Value) -> Result<(), LspError> {
        self.send(json!({ "jsonrpc": "2.0", "method": method, "params": params }))
    }

    fn send(&self, message: Value) -> Result<(), LspError> {
        self.to.try_send(message).map_err(|_| self.why())
    }

    fn why(&self) -> LspError {
        let why = self.shared.asked.locked().ended.clone();
        LspError::Ended(why.unwrap_or_else(|| "it stopped listening".to_string()))
    }

    /// Ends it, as politely as it allows.
    pub fn stop(&self) {
        if matches!(self.ready.get(), Some(Ok(())))
            && self.request("shutdown", Value::Null, GOODBYE).is_ok()
            && self.notify("exit", Value::Null).is_ok()
        {
            let asked = self.shared.asked.locked();
            let _ = self
                .shared
                .ended
                .wait_timeout_while(asked, GOODBYE, |a| a.ended.is_none())
                .unwrap_or_else(PoisonError::into_inner);
        }
        self.kill();
    }

    /// Ends it, and what it started, at once. It is gone when this returns,
    /// also when something else is ending it.
    pub fn kill(&self) {
        let mut held = self.child.locked();
        let Some(mut child) = held.take() else {
            return;
        };
        // Before it is waited for: until then its group's id is its own.
        #[cfg(unix)]
        if let Some(group) = rustix::process::Pid::from_raw(child.id().cast_signed()) {
            let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
        }
        crate::platform::kill(&mut child);
        let _ = child.wait();
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.kill();
    }
}

impl Shared {
    fn end(&self, why: String) {
        let mut asked = self.asked.locked();
        asked.ended = Some(why);
        // Whoever waits sees that no answer comes.
        asked.waiting.clear();
        self.ended.notify_all();
    }
}

fn write_all(mut stdin: ChildStdin, messages: &mpsc::Receiver<Value>) {
    while let Ok(message) = messages.recv() {
        if framing::write(&mut stdin, &message).is_err() {
            return;
        }
    }
}

/// The last line of the log of a server that ended, in brackets: why, often.
fn last_words(log: Option<JoinHandle<()>>, shared: &Shared) -> String {
    // It is all read soon, unless something the server started holds it open.
    let until = Instant::now() + GOODBYE;
    while log.as_ref().is_some_and(|l| !l.is_finished()) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    match shared.log.locked().as_str() {
        "" => String::new(),
        line => format!(" ({line})"),
    }
}

/// Reads until it ends (`None`), or what is wrong with what it sends.
fn read_all(
    stdout: ChildStdout,
    shared: &Shared,
    to: &SyncSender<Value>,
    section: &str,
    options: &Value,
) -> Option<String> {
    let mut from = BufReader::new(stdout);
    loop {
        let mut message = match framing::read(&mut from) {
            Ok(Some(message)) => message,
            Ok(None) => return None,
            Err(e) => return Some(e.to_string()),
        };
        if let Some(method) = message["method"].as_str() {
            // A notification (its diagnostics, its progress) needs nothing.
            let id = &message["id"];
            if id.is_null() {
                continue;
            }
            let said = reply(method, &message["params"], section, options);
            let (key, value) = match said {
                Some(result) => ("result", result),
                None => (
                    "error",
                    json!({ "code": -32601, "message": "slate doesn't do that" }),
                ),
            };
            if to
                .try_send(json!({ "jsonrpc": "2.0", "id": id, key: value }))
                .is_err()
            {
                return Some("it stopped listening".to_string());
            }
            continue;
        }
        let Some(asker) = message["id"]
            .as_i64()
            .and_then(|id| shared.asked.locked().waiting.remove(&id))
        else {
            continue;
        };
        let answer = match &message["error"] {
            Value::Null => Ok(message["result"].take()),
            e => Err(LspError::Refused(
                e["message"].as_str().unwrap_or("it refused").to_string(),
            )),
        };
        let _ = asker.send(answer);
    }
}

/// The answer to what the server asks; `None`: slate has no such method.
fn reply(method: &str, params: &Value, section: &str, options: &Value) -> Option<Value> {
    match method {
        // One for each thing asked about: its own section, or nothing set.
        "workspace/configuration" => Some(
            params["items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|item| match item["section"].as_str() {
                    Some(asked) if asked == section => options.clone(),
                    _ => Value::Null,
                })
                .collect(),
        ),
        "client/registerCapability"
        | "client/unregisterCapability"
        | "window/workDoneProgress/create" => Some(Value::Null),
        _ => None,
    }
}

fn keep_last_line(mut from: impl BufRead, last: &Mutex<String>) {
    use std::io::Read;
    loop {
        // A line with no end is taken in pieces.
        let mut line = Vec::new();
        match from.by_ref().take(64 * 1024).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        let line = String::from_utf8_lossy(&line);
        if !line.trim().is_empty() {
            *last.locked() = line.trim().chars().take(LOG).collect();
        }
    }
}

/// Whether the file at `path` of a repository is in its checkout: not
/// outside it by its name, nor through a symlink.
pub fn is_inside(checkout: &Path, path: &str) -> bool {
    let plain = Path::new(path)
        .components()
        .all(|c| matches!(c, Component::Normal(_)));
    let file = checkout.join(path);
    plain && file.is_file() && is_under(&file, checkout)
}

/// The `file://` URI of the file at `path` in a checkout.
pub fn file_uri(checkout: &Path, path: &str) -> String {
    format!("{}/{}", uri_of(&checkout.to_string_lossy()), encoded(path))
}

/// The `file://` URI of a folder: `/home/a b` or, on Windows, `C:\a b`.
fn uri_of(folder: &str) -> String {
    let folder = if cfg!(windows) {
        folder.replace('\\', "/")
    } else {
        folder.to_string()
    };
    let folder = encoded(folder.trim_end_matches('/'));
    let root = if folder.starts_with('/') { "" } else { "/" };
    format!("file://{root}{folder}")
}

/// `path` with everything a URI's path can't have as it is percent-encoded.
fn encoded(path: &str) -> String {
    path.bytes().fold(String::new(), |mut out, b| {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                out.push(char::from(b));
            }
            // A Windows drive's; elsewhere encoded, as other programs do.
            b':' if cfg!(windows) => out.push(':'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
        out
    })
}
