//! Asking a program one thing ([`ask`]): its stdin, what it answers and the
//! end, for an agent that is to do nothing but answer. Unlike the agents'
//! runs (`runs.rs`) it is no session of anything, isn't in the run log, and
//! has a limit to how long it runs and how much it says. It ends with all it
//! started, and so it can from another thread ([`Asking::stop`]).

use std::io::{Read, Write};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use slate_core::agents::CommandLine;
use slate_core::platform::{kill_group, own_group};
use slate_core::sync::Locked;

use super::process::std_command;

/// The most of its stdout that is read, in bytes.
const MOST: u64 = 1_000_000;
/// How much of the end of its stderr is kept, in bytes.
const LOG: usize = 2_000;
/// How long it has to end once it said all.
const GOODBYE: Duration = Duration::from_secs(2);

/// What it said.
#[derive(Debug, PartialEq, Eq)]
pub struct Said {
    pub out: String,
    /// The end of its stderr.
    pub log: String,
}

/// A program that is being asked.
pub struct Asking {
    child: Mutex<Option<Child>>,
    stopped: AtomicBool,
}

impl Asking {
    /// Ends it and what it started; [`ask`] then has no answer. It is gone
    /// when this returns.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.end();
    }

    fn end(&self) {
        if let Some(mut child) = self.child.locked().take() {
            kill_group(&mut child);
            let _ = child.wait();
        }
    }

    /// Whether it ended by itself.
    fn ended(&self) -> bool {
        let mut held = self.child.locked();
        match held.as_mut().map(Child::try_wait) {
            Some(Ok(None)) => false,
            _ => {
                *held = None;
                true
            }
        }
    }
}

/// Runs `command` with its `stdin` until it has answered, for at most
/// `limit`; `started` gets what it is stopped with. None: it was stopped.
pub fn ask(
    command: &CommandLine,
    limit: Duration,
    started: &dyn Fn(Arc<Asking>),
) -> Result<Option<Said>, String> {
    let mut program = std_command(command);
    program
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    own_group(&mut program);
    let mut child = program
        .spawn()
        .map_err(|e| format!("can't start {}: {e}", command.program))?;
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let asking = Arc::new(Asking {
        child: Mutex::new(Some(child)),
        stopped: AtomicBool::new(false),
    });
    started(asking.clone());

    let text = command.stdin.clone().unwrap_or_default();
    std::thread::spawn(move || {
        // One that ends without reading it says why itself.
        let _ = stdin.map(|mut stdin| stdin.write_all(text.as_bytes()));
    });
    let log = std::thread::spawn(move || stderr.map(end_of).unwrap_or_default());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.map(|stdout| stdout.take(MOST + 1).read_to_end(&mut out));
        let _ = tx.send(out);
    });
    let out = rx.recv_timeout(limit);
    let until = Instant::now() + GOODBYE;
    let more = |out: &Vec<u8>| out.len() as u64 > MOST;
    while out.as_ref().is_ok_and(|o| !more(o)) && !asking.ended() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    asking.end();
    if asking.stopped.load(Ordering::SeqCst) {
        return Ok(None);
    }
    let minutes = limit.as_secs().div_ceil(60);
    match out {
        Err(_) => Err(format!("it took more than {minutes} min")),
        Ok(out) if more(&out) => Err("it answered far too much".to_string()),
        Ok(out) => Ok(Some(Said {
            out: String::from_utf8_lossy(&out).into_owned(),
            log: log.join().unwrap_or_default(),
        })),
    }
}

/// Reads all of `from` and keeps its end.
fn end_of(mut from: impl Read) -> String {
    let (mut kept, mut some) = (Vec::new(), [0; 4096]);
    while let Ok(n) = from.read(&mut some) {
        if n == 0 {
            break;
        }
        kept.extend_from_slice(&some[..n]);
        kept.drain(..kept.len().saturating_sub(LOG));
    }
    String::from_utf8_lossy(&kept).into_owned()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn sh(script: &str, stdin: &str) -> CommandLine {
        CommandLine {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
            cwd: std::env::temp_dir(),
            env: Vec::new(),
            stdin: Some(stdin.into()),
        }
    }

    const LONG: Duration = Duration::from_secs(60);

    #[test]
    fn a_program_gets_its_stdin_and_answers() {
        // More than a pipe holds, both ways at once.
        let text = "line\n".repeat(50_000);
        let said = ask(&sh("echo oops >&2; cat", &text), LONG, &|_| {}).unwrap();
        let said = said.unwrap();
        assert!(said.out == text, "{} bytes", said.out.len());
        assert_eq!(said.log, "oops\n");
    }

    /// Writes its and its child's process id, then waits.
    fn waits(file: &std::path::Path) -> CommandLine {
        let script = "sleep 300 & echo $$ $! > \"$0\"; wait";
        let mut line = sh(script, "");
        line.args.push(file.display().to_string());
        line
    }

    fn runs(pid: &str) -> bool {
        // A process that ended but that nobody waited for still has an id.
        std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| !s.contains(") Z "))
    }

    fn all_gone(file: &std::path::Path) {
        let pids = std::fs::read_to_string(file).unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        while pids.split_whitespace().any(runs) {
            assert!(Instant::now() < until, "{pids} still run");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn one_that_takes_too_long_ends_with_what_it_started() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pids");
        let why = ask(&waits(&file), Duration::from_secs(1), &|_| {}).unwrap_err();
        assert_eq!(why, "it took more than 1 min");
        all_gone(&file);
    }

    #[test]
    fn one_that_is_stopped_has_no_answer() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pids");
        let stop = |asking: Arc<Asking>| {
            let file = file.clone();
            std::thread::spawn(move || {
                while !std::fs::read_to_string(&file).is_ok_and(|t| t.ends_with('\n')) {
                    std::thread::sleep(Duration::from_millis(10));
                }
                asking.stop();
            });
        };
        assert_eq!(ask(&waits(&file), LONG, &stop), Ok(None));
        all_gone(&file);
    }

    #[test]
    fn one_that_never_stops_talking_is_ended() {
        let why = ask(&sh("yes", ""), LONG, &|_| {}).unwrap_err();
        assert_eq!(why, "it answered far too much");
    }
}
