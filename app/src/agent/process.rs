//! Starting agent processes: the [`ProcessRunner`] seam tests fake, and
//! the real one through `std::process`.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};

use slate_core::agents::CommandLine;
use slate_core::sync::Locked;

/// What a running process reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessEvent {
    /// One line of its stdout.
    Line(String),
    /// One line of its stderr: the agent's log, not its messages.
    Log(String),
    /// It ended, with its exit code (`None` when killed by a signal).
    Exit(Option<i32>),
}

/// A started process.
pub trait Process: Send {
    /// Writes `line` and a newline to its stdin.
    fn write_line(&mut self, line: &str) -> Result<(), String>;
    /// Ends it.
    fn kill(&mut self);
}

pub type EventSink = Box<dyn Fn(ProcessEvent) + Send + Sync>;

/// Starts processes: the seam tests fake.
pub trait ProcessRunner: Send + Sync {
    /// Starts `command`, sending its output lines and its exit to `events`
    /// (from another thread).
    fn spawn(&self, command: &CommandLine, events: EventSink) -> Result<Box<dyn Process>, String>;
    /// Runs `command` to the end: its exit code and its output (stdout,
    /// then stderr).
    fn output(&self, command: &CommandLine) -> Result<(i32, String), String>;
    /// Starts `command`, a program with a window of its own (a terminal),
    /// and leaves it: it outlives slate.
    fn launch(&self, command: &CommandLine) -> Result<(), String>;
}

/// The real runner, through `std::process`.
pub struct RealRunner;

struct RealProcess {
    child: Arc<Mutex<Child>>,
    stdin: Option<ChildStdin>,
}

impl Process for RealProcess {
    fn write_line(&mut self, line: &str) -> Result<(), String> {
        let stdin = self.stdin.as_mut().ok_or("the process has no stdin")?;
        writeln!(stdin, "{line}")
            .and_then(|_| stdin.flush())
            .map_err(|e| format!("can't write to the agent: {e}"))
    }

    fn kill(&mut self) {
        self.stdin = None;
        let mut child = self.child.locked();
        // On Windows a batch file's `node` lives on without its parent.
        #[cfg(windows)]
        {
            let _ = slate_core::platform::command("taskkill")
                .args(["/T", "/F", "/PID", &child.id().to_string()])
                .output();
        }
        let _ = child.kill();
    }
}

fn std_command(command: &CommandLine) -> Command {
    let mut c = slate_core::platform::command(&command.program);
    let batch = [".cmd", ".bat"]
        .iter()
        .any(|e| command.program.to_ascii_lowercase().ends_with(e));
    for arg in &command.args {
        if cfg!(windows) && batch {
            // npm's CLIs are batch files, which take no line breaks.
            c.arg(arg.replace("\r\n", " ").replace(['\r', '\n'], " "));
        } else {
            c.arg(arg);
        }
    }
    c.current_dir(&command.cwd);
    for (k, v) in &command.env {
        c.env(k, v);
    }
    c
}

impl ProcessRunner for RealRunner {
    fn spawn(&self, command: &CommandLine, events: EventSink) -> Result<Box<dyn Process>, String> {
        let mut child = std_command(command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("can't start {}: {e}", command.program))?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let child = Arc::new(Mutex::new(child));
        let events = Arc::new(events);
        let log = stderr.map(|stderr| {
            let events = events.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    events(ProcessEvent::Log(line));
                }
            })
        });
        {
            let child = child.clone();
            std::thread::spawn(move || {
                if let Some(stdout) = stdout {
                    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                        events(ProcessEvent::Line(line));
                    }
                }
                // Its last log lines land before its exit.
                if let Some(log) = log {
                    let _ = log.join();
                }
                let code = child.locked().wait().ok().and_then(|s| s.code());
                events(ProcessEvent::Exit(code));
            });
        }
        Ok(Box::new(RealProcess { child, stdin }))
    }

    fn launch(&self, command: &CommandLine) -> Result<(), String> {
        let mut c = std_command(command);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            c.process_group(0);
            c.stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
        }
        #[cfg(windows)]
        if command
            .program
            .to_ascii_lowercase()
            .ends_with("powershell.exe")
        {
            use std::os::windows::process::CommandExt;
            // PowerShell has no window but its console's.
            const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
            c.creation_flags(CREATE_NEW_CONSOLE);
        }
        let mut child = c
            .spawn()
            .map_err(|e| format!("can't start {}: {e}", command.program))?;
        std::thread::spawn(move || child.wait());
        Ok(())
    }

    fn output(&self, command: &CommandLine) -> Result<(i32, String), String> {
        let out = std_command(command)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("can't run {}: {e}", command.program))?;
        let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&out.stderr));
        Ok((out.status.code().unwrap_or(-1), text))
    }
}
