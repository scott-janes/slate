//! Language servers (`slate_core::lsp`) against the fake one in
//! `support/fake_lsp.rs`, started for real over its stdio: what hover says, what
//! a server is told, where a definition is, and what happens when it misbehaves. No test starts a
//! real language server.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use slate_core::code_review::ReviewHead;
use slate_core::lsp::{
    CodeServers, Definition, HoverPart, LspError, Patience, Position, Programs, ServerSettings,
    Servers,
};
use slate_core::runner::SystemRunner;

const HEAD: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";

struct Env {
    dir: tempfile::TempDir,
    servers: Arc<Servers>,
    /// The time, in seconds.
    now: Arc<AtomicI64>,
}

impl Drop for Env {
    /// No test leaves a server behind, failed ones neither.
    fn drop(&mut self) {
        self.servers.stop_all();
    }
}

fn text(text: &str) -> HoverPart {
    HoverPart::Text { text: text.into() }
}

fn code(language: &str, code: &str) -> HoverPart {
    HoverPart::Code {
        code: code.into(),
        language: language.into(),
    }
}

/// A checkout with `src/a b.rs`, and the fake for Rust that `says` this.
fn env(says: &Value) -> Env {
    env_waiting(
        says,
        Patience {
            start: Duration::from_secs(20),
            answer: Duration::from_secs(20),
        },
    )
}

fn env_waiting(says: &Value, patience: Patience) -> Env {
    let now = Arc::new(AtomicI64::new(1_000_000));
    let clock = now.clone();
    let clock = Arc::new(move || clock.load(Ordering::Relaxed));
    let env = Env {
        dir: tempfile::tempdir().unwrap(),
        servers: Arc::new(Servers::new(patience, clock)),
        now,
    };
    std::fs::create_dir_all(env.checkout().join("src")).unwrap();
    std::fs::write(env.checkout().join("src/a b.rs"), "on disk\n").unwrap();
    std::fs::write(env.fixture(), says.to_string()).unwrap();
    env
}

impl Env {
    /// As git names it: with links resolved.
    fn checkout(&self) -> PathBuf {
        let root = self.dir.path().canonicalize().unwrap();
        let root = root.to_string_lossy().replace(r"\\?\", "");
        PathBuf::from(root).join("check out")
    }

    fn fixture(&self) -> PathBuf {
        self.dir.path().join("says.json")
    }

    fn head(&self, files: &[(&str, &str)]) -> ReviewHead {
        let file = |(path, text): &(&str, &str)| (path.to_string(), text.to_string());
        ReviewHead {
            head: HEAD.into(),
            files: files.iter().map(file).collect(),
            repo: self.checkout(),
            checkout: Some(self.checkout()),
        }
    }

    fn settings(&self) -> BTreeMap<String, ServerSettings> {
        let fake = env!("CARGO_BIN_EXE_fake-lsp");
        let command = format!("\"{fake}\" \"{}\"", self.fixture().display());
        let set = ServerSettings {
            command,
            off: false,
        };
        BTreeMap::from([("rust-analyzer".to_string(), set)])
    }

    fn programs(&self) -> Programs {
        Programs {
            home: self.dir.path().to_path_buf(),
            path: String::new(),
            extra: Vec::new(),
        }
    }

    fn open_as(&self, window: &str, head: &ReviewHead) -> CodeServers {
        let turn = self.servers.turn(window);
        self.servers
            .open(window, turn, head, &self.settings(), &self.programs())
    }

    fn open(&self) -> CodeServers {
        self.open_as("main", &self.head(&[("src/a b.rs", "fn é() {}\n")]))
    }

    fn hover(&self, line: u32, column: u32) -> Result<Vec<HoverPart>, LspError> {
        self.servers
            .hover("main", "src/a b.rs", Position { line, column })
    }

    /// What the fake was started with and told.
    fn log(&self) -> Vec<Value> {
        let log = self.dir.path().join("says.json.log");
        let log = std::fs::read_to_string(log).unwrap_or_default();
        log.lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }

    fn told(&self, method: &str) -> Vec<Value> {
        let mut log = self.log();
        log.retain(|m| m["method"] == method);
        log
    }

    fn starts(&self) -> usize {
        self.log().iter().filter(|m| !m["cwd"].is_null()).count()
    }

    /// Whether the fake (and what it started) is gone, or soon.
    fn is_gone(&self) -> bool {
        wait_for(|| {
            let lock = std::fs::File::open(self.dir.path().join("says.json.lock"));
            lock.is_ok_and(|l| l.try_lock().is_ok())
        })
    }

    fn is_running(&self) -> bool {
        let lock = std::fs::File::open(self.dir.path().join("says.json.lock")).unwrap();
        lock.try_lock().is_err()
    }
}

fn wait_for(done: impl Fn() -> bool) -> bool {
    let until = Instant::now() + Duration::from_secs(20);
    while !done() {
        if Instant::now() > until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

fn given_up(said: Result<Vec<HoverPart>, LspError>) -> String {
    match said {
        Err(LspError::GivenUp(why)) => why,
        other => panic!("not given up: {other:?}"),
    }
}

#[test]
fn hover_is_what_the_server_says_of_the_commits_text() {
    let env = env(&json!({ "hover": {
        "0:3": { "contents": { "kind": "markdown", "value": "```rust\nfn é()\n```\n---\nDoes é." } },
    } }));

    let opened = env.open();

    assert_eq!(opened.paths, ["src/a b.rs"]);
    assert_eq!((opened.missing, opened.no_checkout), (vec![], None));
    // The UI's lines are from 1, the protocol's from 0.
    assert_eq!(
        env.hover(1, 3).unwrap(),
        [code("rust", "fn é()"), text("Does é.")]
    );
    assert_eq!(env.hover(1, 0).unwrap(), []);

    let start = &env.told("initialize")[0]["params"];
    assert_eq!(start["processId"], std::process::id());
    assert_eq!(
        start["capabilities"]["general"]["positionEncodings"],
        json!(["utf-16"])
    );
    // Nothing the repository brings along is run.
    assert_eq!(
        start["initializationOptions"],
        json!({
            "cargo": { "buildScripts": { "enable": false } },
            "procMacro": { "enable": false },
            "checkOnSave": false,
        })
    );
    let root = start["rootUri"].as_str().unwrap();
    assert!(root.starts_with("file:///") && root.ends_with("/check%20out"));
    // Told of the file once, with the text git has, not the disk.
    let told = env.told("textDocument/didOpen");
    assert_eq!(told.len(), 1);
    assert_eq!(
        told[0]["params"]["textDocument"],
        json!({
            "uri": format!("{root}/src/a%20b.rs"), "languageId": "rust",
            "version": 1, "text": "fn é() {}\n",
        })
    );
    assert_eq!(env.told("initialized").len(), 1);
    assert_eq!(
        Path::new(env.log()[0]["cwd"].as_str().unwrap())
            .canonicalize()
            .unwrap(),
        env.checkout().canonicalize().unwrap()
    );
}

#[test]
fn every_shape_of_a_hover_is_plain_parts() {
    let long = "é".repeat(30_000);
    let env = env(&json!({ "hover": {
        "0:0": { "contents": "See [`Vec`](https://example.com/vec) \\_here\\_, [x] and ![p](http://example.com/p.png)" },
        "0:1": { "contents": { "language": "go", "value": "func F()\n" } },
        "0:2": { "contents": [{ "language": "python", "value": "x: int" }, "", "a number&nbsp;<b>"] },
        "0:3": { "contents": { "kind": "plaintext", "value": "let [a](b)\n```\n" } },
        "0:4": { "contents": { "kind": "markdown", "value": "~~~ts title\nlet a = `\n```\n" } },
        "0:5": { "contents": { "kind": "markdown", "value": long } },
        "0:6": { "contents": { "kind": "markdown", "value": 7 } },
        "0:7": "error",
    } }));
    env.open();
    let says = |column| env.hover(1, column).unwrap();

    assert_eq!(says(0), [text("See `Vec` _here_, [x] and !p")]);
    assert_eq!(says(1), [code("go", "func F()")]);
    assert_eq!(says(2), [code("python", "x: int"), text("a number <b>")]);
    assert_eq!(says(3), [text("let [a](b)\n```")]);
    assert_eq!(says(4), [code("ts", "let a = `\n```")]);
    assert_eq!(says(5), [text(&format!("{}…", "é".repeat(20_000)))]);
    assert_eq!(says(6), []);
    // Still reading the repository, say: nothing to show, nothing wrong.
    assert_eq!(says(7), []);
    assert_eq!(env.starts(), 1);
}

#[test]
fn what_a_server_asks_is_answered() {
    let env = env(&json!({
        "asks": [
            { "method": "workspace/configuration", "params": { "items": [{ "section": "rust-analyzer" }, { "section": "files" }] } },
            { "method": "client/registerCapability", "params": { "registrations": [] } },
            { "method": "window/workDoneProgress/create", "params": { "token": 1 } },
            { "method": "workspace/applyEdit", "params": {} },
        ],
        "hover": { "0:0": { "contents": "yes" } },
    }));
    env.open();

    assert_eq!(env.hover(1, 0).unwrap(), [text("yes")]);

    let mut answers = env.log();
    answers.retain(|m| m["id"].is_string());
    assert_eq!(answers[0]["result"][0]["checkOnSave"], false);
    assert_eq!(answers[0]["result"][1], Value::Null);
    assert_eq!(answers[1]["result"], Value::Null);
    assert!(answers[1]["error"].is_null() && answers[2]["error"].is_null());
    assert_eq!(answers[3]["error"]["code"], -32601);
}

#[test]
fn a_server_that_ends_is_started_again_once_and_then_given_up() {
    let env = env(&json!({ "hover": {
        "0:0": { "contents": "yes" }, "0:1": "crash once", "0:2": "crash",
    } }));
    env.open();

    // The one started after it knows the file, and what was asked.
    assert_eq!(env.hover(1, 1).unwrap(), []);
    assert_eq!(env.hover(1, 0).unwrap(), [text("yes")]);
    assert_eq!(env.starts(), 2);

    let why = given_up(env.hover(1, 2));
    assert_eq!(
        why,
        "rust-analyzer doesn't run, so there is no hover or definition in .rs files until slate restarts: it ended (error: no such toolchain)"
    );
    // For good, also in a review opened later.
    env.open_as("other", &env.head(&[("src/a b.rs", "")]));
    assert_eq!(given_up(env.hover(1, 0)), why);
    assert_eq!(env.starts(), 2);
    assert!(env.is_gone());
}

#[test]
fn a_server_that_starts_wrongly_is_given_up() {
    let why = |says: Value| {
        let patience = Patience {
            start: Duration::from_secs(2),
            answer: Duration::from_secs(20),
        };
        let env = env_waiting(&says, patience);
        env.open();
        let why = given_up(env.hover(1, 0));
        assert_eq!(env.starts(), 2);
        assert!(env.is_gone());
        why.split_once("restarts: ").unwrap().1.to_string()
    };

    assert_eq!(
        why(json!({ "start": "crash" })),
        "it ended (error: no such toolchain)"
    );
    assert_eq!(
        why(json!({ "start": "garbage" })),
        "it sent something that isn't a message"
    );
    assert_eq!(
        why(json!({ "start": "huge" })),
        "it sent a message that is too long"
    );
    assert_eq!(why(json!({ "start": "hang" })), "it didn't start in time");
    assert_eq!(
        why(json!({ "encoding": "utf-8" })),
        "it counts columns in a way slate doesn't"
    );
}

#[test]
fn a_program_that_cant_be_started_is_given_up_at_once() {
    let env = env(&json!({}));
    std::fs::remove_dir_all(env.checkout().join("src")).unwrap();
    assert!(env.open().paths.is_empty());

    std::fs::create_dir_all(env.checkout().join("src")).unwrap();
    std::fs::write(env.checkout().join("src/a b.rs"), "").unwrap();
    let broken = env.dir.path().join("broken.exe");
    std::fs::write(&broken, "not a program").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(&broken, "#!/nowhere/at/all\n").unwrap();
        std::fs::set_permissions(&broken, PermissionsExt::from_mode(0o755)).unwrap();
    }
    let mut settings = env.settings();
    settings.get_mut("rust-analyzer").unwrap().command = format!("\"{}\"", broken.display());
    let turn = env.servers.turn("main");
    let head = env.head(&[("src/a b.rs", "")]);
    env.servers
        .open("main", turn, &head, &settings, &env.programs());

    assert!(given_up(env.hover(1, 0)).contains("can't start"));
}

#[test]
fn a_question_it_doesnt_answer_in_time_has_no_answer() {
    let patience = Patience {
        start: Duration::from_secs(20),
        answer: Duration::from_millis(200),
    };
    let env = env_waiting(&json!({ "hover": { "0:0": "hang" } }), patience);
    env.open();

    assert_eq!(env.hover(1, 0).unwrap(), []);
    assert_eq!(env.hover(1, 1).unwrap(), []);
    assert_eq!(env.starts(), 1);

    // Nor does it hold up closing the review.
    env.servers.close("main");
    assert!(env.is_gone());
}

#[test]
fn only_the_changes_files_in_the_checkout_are_asked_about() {
    let env = env(&json!({ "hover": { "0:0": { "contents": "yes" } } }));
    std::fs::write(env.dir.path().join("outside.rs"), "secret\n").unwrap();
    std::fs::write(env.checkout().join("src/b.rs"), "").unwrap();
    let mut files = vec![
        ("src/a b.rs", "a\n"),
        ("../outside.rs", "b\n"),
        ("src/gone.rs", "c\n"),
        ("notes.txt", "d\n"),
    ];
    #[cfg(unix)]
    {
        let link = env.checkout().join("src/link");
        std::os::unix::fs::symlink(env.dir.path(), link).unwrap();
        files.push(("src/link/outside.rs", "e\n"));
    }

    let opened = env.open_as("main", &env.head(&files));

    assert_eq!(opened.paths, ["src/a b.rs"]);
    let at = Position { line: 1, column: 0 };
    let hover = |window: &str, path: &str| env.servers.hover(window, path, at).unwrap();
    assert_eq!(hover("main", "src/a b.rs"), [text("yes")]);
    for path in ["../outside.rs", "src/b.rs", "src/link/outside.rs"] {
        assert_eq!(hover("main", path), []);
    }
    // A window only asks about the review it shows.
    assert_eq!(hover("other", "src/a b.rs"), []);
    assert_eq!(env.told("textDocument/didOpen").len(), 1);
}

#[test]
fn a_server_is_shared_and_stops_with_the_last_review_using_it() {
    let env = env(&json!({ "hover": { "0:0": { "contents": "yes" } } }));
    env.open();
    env.hover(1, 0).unwrap();
    // Opened again (another round shown), and in another window.
    env.open();
    env.open_as("other", &env.head(&[("src/a b.rs", "fn é() {}\n")]));
    env.hover(1, 0).unwrap();
    assert_eq!(env.starts(), 1);

    env.servers.close("main");
    assert_eq!(env.hover(1, 0).unwrap(), []);
    assert!(env.is_running());

    env.servers.close("other");
    assert!(env.is_gone());
    assert_eq!((env.told("shutdown").len(), env.told("exit").len()), (1, 1));
}

#[test]
fn another_commit_has_a_server_of_its_own() {
    let env = env(&json!({ "hover": { "0:0": { "contents": "yes" } } }));
    env.open();
    env.hover(1, 0).unwrap();

    let mut head = env.head(&[("src/a b.rs", "new\n")]);
    head.head = HEAD.replace('a', "b");
    env.open_as("main", &head);

    assert_eq!(env.hover(1, 0).unwrap(), [text("yes")]);
    assert_eq!(env.starts(), 2);
    let told = env.told("textDocument/didOpen");
    assert_eq!(told[1]["params"]["textDocument"]["text"], "new\n");
    assert!(wait_for(|| env.told("exit").len() == 1));
}

#[test]
fn quitting_ends_one_that_wont_and_what_it_started() {
    let env = env(&json!({ "stubborn": true, "hover": { "0:0": { "contents": "yes" } } }));
    env.open();
    env.hover(1, 0).unwrap();
    assert!(env.is_running());

    // Also while it is being asked to stop, as its review was just closed.
    env.servers.close("main");
    env.servers.stop_all();

    // What it started too, where slate starts it in a group of its own.
    assert!(env.is_gone());
    env.open();
    assert_eq!(env.hover(1, 0).unwrap(), []);
    assert_eq!(env.starts(), 1);
}

#[test]
fn without_a_checkout_or_when_overtaken_nothing_starts() {
    let env = env(&json!({}));
    let mut head = env.head(&[("src/a b.rs", "")]);
    head.checkout = None;
    assert_eq!(
        env.open_as("main", &head),
        CodeServers {
            no_checkout: Some("a1b2c3d".into()),
            ..CodeServers::default()
        }
    );

    // No server would be asked anyway.
    head.files = vec![("notes.md".into(), "".into())];
    assert_eq!(env.open_as("main", &head), CodeServers::default());

    // The review closed while git was still being read for it.
    let turn = env.servers.turn("main");
    env.servers.close("main");
    let head = env.head(&[("src/a b.rs", "")]);
    let (settings, programs) = (env.settings(), env.programs());
    env.servers.open("main", turn, &head, &settings, &programs);

    assert_eq!(env.hover(1, 0).unwrap(), []);
    assert_eq!(env.starts(), 0);
}

#[test]
fn a_server_nobody_asks_for_the_idle_minutes_stops_until_the_next_question() {
    let env = env(&json!({ "hover": { "0:0": { "contents": "yes" }, "0:1": "crash once" } }));
    let after = |minutes: i64| env.now.fetch_add(minutes * 60, Ordering::Relaxed);
    env.open();
    env.hover(1, 0).unwrap();
    after(9);
    assert_eq!(env.servers.stop_idle(10), 0);
    // Asked again, it has as long again.
    env.hover(1, 0).unwrap();
    after(9);
    assert_eq!(env.servers.stop_idle(10), 0);
    assert!(env.is_running());

    // However often, that isn't ending by itself.
    for started in 1..=3 {
        after(10);
        assert!(wait_for(|| env.servers.stop_idle(10) == 1));
        assert!(env.is_gone());
        assert_eq!(env.servers.stop_idle(10), 0);
        assert_eq!(env.starts(), started);
        assert_eq!(env.hover(1, 0).unwrap(), [text("yes")]);
    }
    assert!(wait_for(|| env.told("exit").len() == 3));
    // It still gets its second chance.
    assert_eq!(env.hover(1, 1).unwrap(), []);
    assert_eq!(env.hover(1, 0).unwrap(), [text("yes")]);

    // A review opened (again) starts it, before anything is asked.
    after(10);
    assert!(wait_for(|| env.servers.stop_idle(10) == 1));
    env.open();
    assert!(wait_for(|| env.starts() == 6));
}

#[test]
fn a_server_still_answering_isnt_idle() {
    let patience = Patience {
        start: Duration::from_secs(20),
        answer: Duration::from_secs(3),
    };
    let env = env_waiting(&json!({ "hover": { "0:0": "hang" } }), patience);
    env.open();
    std::thread::scope(|scope| {
        scope.spawn(|| env.hover(1, 0).unwrap());
        assert!(wait_for(|| env.told("textDocument/hover").len() == 1));
        assert_eq!(env.servers.stop_idle(0), 0);
    });
    // No minutes at all: as soon as nobody waits for it.
    assert!(wait_for(|| env.servers.stop_idle(0) == 1));
    assert!(env.is_gone());
}

#[test]
fn a_checkout_that_goes_ends_its_servers_first_and_no_server_is_given_up_for_it() {
    let env = env(&json!({ "stubborn": true, "hover": { "0:0": { "contents": "yes" } } }));
    env.open();
    env.open_as("other", &env.head(&[("src/a b.rs", "fn é() {}\n")]));
    env.hover(1, 0).unwrap();

    assert!(env.servers.leave(env.dir.path()));
    assert!(env.is_running(), "only those in the checkout itself");
    // One that is being stopped already is waited for too.
    env.servers.close("other");
    env.servers.close("main");
    assert!(env.servers.leave(&env.checkout()));
    assert!(env.is_gone());

    env.open();
    env.hover(1, 0).unwrap();
    assert!(env.servers.leave(&env.checkout()));
    assert!(env.is_gone());
    assert_eq!(env.hover(1, 0).unwrap(), [], "nothing to ask");

    // Removed by hand while its server was stopped.
    env.open();
    env.hover(1, 0).unwrap();
    assert!(wait_for(|| env.servers.stop_idle(0) == 1));
    assert!(env.is_gone());
    let away = env.dir.path().join("away");
    std::fs::rename(env.checkout(), &away).unwrap();
    assert_eq!(env.hover(1, 0).unwrap(), []);
    std::fs::rename(&away, env.checkout()).unwrap();
    assert_eq!(env.hover(1, 0).unwrap(), [text("yes")]);
}

/// A review of `src/a b.rs` in a checkout that is a real repository, with
/// `files` in it too, committed.
fn in_git(says: &Value, files: &[(&str, &str)]) -> Env {
    let env = env(says);
    let checkout = env.checkout();
    for (path, text) in files {
        let file = checkout.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(args)
            .current_dir(&checkout)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    git(&["init", "--quiet", "--initial-branch=main"]);
    git(&["add", "-A"]);
    git(&["commit", "--quiet", "-m", "Start"]);
    let mut head = env.head(&[("src/a b.rs", "fn é() {}\n")]);
    head.head = git(&["rev-parse", "HEAD"]);
    env.open_as("main", &head);
    env
}

impl Env {
    fn definition(&self, path: &str, column: u32) -> Definition {
        let at = Position { line: 1, column };
        let runner = SystemRunner::default();
        self.servers.definition("main", path, at, &runner).unwrap()
    }
}

fn here(path: &str, line: u32, column: u32, text: &str, answers: bool) -> Definition {
    Definition::Here {
        path: path.into(),
        line,
        column,
        text: text.into(),
        answers,
    }
}

/// A `Location`.
fn location(uri: &str, line: u32, character: u32) -> Value {
    let at = json!({ "line": line, "character": character });
    json!({ "uri": uri, "range": { "start": at, "end": at } })
}

#[test]
fn a_definition_is_the_place_the_server_says_with_the_commits_text() {
    let says = json!({
        "definition": {
            "0:3": location("$ROOT/src/caf%C3%A9/b%20c.rs", 1, 4),
            "0:0": location("$ROOT/notes.md", 0, 0),
        },
        "hover": { "0:0": { "contents": "yes" } },
    });
    let env = in_git(
        &says,
        &[("src/café/b c.rs", "\npub é()\n"), ("notes.md", "# N\n")],
    );
    let at = Position { line: 1, column: 0 };
    let hover = |path: &str| env.servers.hover("main", path, at).unwrap();
    assert_eq!(hover("src/café/b c.rs"), []);
    // What is on disk by now isn't what is reviewed.
    std::fs::write(env.checkout().join("src/café/b c.rs"), "later\n").unwrap();

    assert_eq!(
        env.definition("src/a b.rs", 3),
        here("src/café/b c.rs", 2, 4, "\npub é()\n", true)
    );

    // From there on, that file can be asked about, with the text shown.
    assert_eq!(hover("src/café/b c.rs"), [text("yes")]);
    let told = &env.told("textDocument/didOpen")[1]["params"]["textDocument"];
    assert_eq!(told["text"], "\npub é()\n");
    assert_eq!(env.definition("src/café/b c.rs", 9), Definition::Unknown);

    // One that isn't this server's can be read, not asked about.
    assert_eq!(
        env.definition("src/a b.rs", 0),
        here("notes.md", 1, 0, "# N\n", false)
    );
    assert_eq!(hover("notes.md"), []);

    // All of it goes with the review.
    env.servers.close("main");
    assert_eq!(hover("src/café/b c.rs"), []);
    assert_eq!(env.definition("src/a b.rs", 3), Definition::Unknown);
}

#[test]
fn every_shape_of_a_definition_is_read_and_the_first_in_the_repository_taken() {
    let b = location("$ROOT/src/b.rs", 2, 1);
    let at = |line: u32| json!({ "start": { "line": line, "character": 7 } });
    let link = json!({ "targetUri": "$ROOT/src/b.rs", "targetRange": at(0), "targetSelectionRange": at(1) });
    let package = location("$ROOT/node_modules/p/index.d.ts", 0, 0);
    let says = json!({ "definition": {
        "0:0": null,
        "0:1": [],
        "0:2": [b],
        "0:3": [link],
        "0:4": [location("file:///nowhere/std.rs", 0, 0), package, b, location("$ROOT/src/a%20b.rs", 0, 0)],
        "0:5": [7, { "uri": 3 }, { "uri": "$ROOT/src/b.rs" }, location("$ROOT/src/b.rs", 0, 0)["range"]],
        "0:6": [package],
    } });
    let files = [
        ("src/b.rs", "1\n2\n3\n"),
        (".gitignore", "node_modules\n"),
        ("node_modules/p/index.d.ts", ""),
    ];
    let env = in_git(&says, &files);
    let found = |column| env.definition("src/a b.rs", column);
    let b = |line, column| here("src/b.rs", line, column, "1\n2\n3\n", true);

    assert_eq!(found(0), Definition::Unknown);
    assert_eq!(found(1), Definition::Unknown);
    assert_eq!(found(2), b(3, 1));
    assert_eq!(found(3), b(2, 7));
    assert_eq!(found(4), b(3, 1));
    assert_eq!(found(5), Definition::Unknown);
    // In the checkout's folder, but nothing of the repository's.
    assert_eq!(found(6), Definition::Outside);
}

#[test]
fn a_definition_outside_the_checkout_is_never_opened() {
    let mut uris = vec![
        "$ROOT/../outside.rs",
        "$ROOT/%2e%2e/outside.rs",
        "$ROOT/src/..%2F..%2foutside.rs",
        "$ROOT/src/../b.rs",
        "$ROOT",
        "$ROOT/src",
        "$ROOT/src/gone.rs",
        "$ROOT/.git/config",
        "$ROOT/b.rs%00",
        "$ROOT/b.rs%0A",
        "$ROOT/b.rs%",
        "$ROOT/b.rs%+1",
        "$ROOT/%FF.rs",
        "$ROOT/b.rs?x",
        "$ROOT/b.rs#L1",
        "$ROOT 2/b.rs",
        "file:///etc/passwd",
        "b.rs",
        "",
        "https://example.com/b.rs",
        "jdt://contents/b.rs",
    ];
    // The same file on another computer, or by another scheme.
    uris.extend([
        "file://example.com$PATH/b.rs",
        "file:/$PATH/b.rs",
        "file:$PATH/b.rs",
        "http://localhost$PATH/b.rs",
    ]);
    #[cfg(unix)]
    uris.extend(["$ROOT/src/link/outside.rs", "$ROOT/src/link.rs"]);
    // The checkout's own are, however they are written.
    let inside = [
        "$ROOT/b.rs",
        "$ROOT/%62.rs",
        "File://localhost$PATH/b.rs",
        "FILE://$PATH/b.rs",
    ];
    let outside = uris.len();
    uris.extend(inside);
    let all = uris.iter().enumerate();
    let all = all.map(|(n, uri)| (format!("0:{n}"), location(uri, 0, 0)));
    let says = json!({ "definition": all.collect::<serde_json::Map<_, _>>() });
    let env = in_git(&says, &[("b.rs", "b\n")]);
    std::fs::write(env.dir.path().join("outside.rs"), "secret\n").unwrap();
    #[cfg(unix)]
    {
        let src = env.checkout().join("src");
        std::os::unix::fs::symlink(env.dir.path(), src.join("link")).unwrap();
        std::os::unix::fs::symlink("../../outside.rs", src.join("link.rs")).unwrap();
    }

    for (n, uri) in uris.iter().enumerate() {
        let found = env.definition("src/a b.rs", u32::try_from(n).unwrap());
        let expected = match n < outside {
            true => Definition::Outside,
            false => here("b.rs", 1, 0, "b\n", true),
        };
        assert_eq!(found, expected, "{uri}");
    }
}
