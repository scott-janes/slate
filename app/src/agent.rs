//! The agent runner: slate starts Claude Code or OpenCode itself, so the
//! user needn't paste commands (Copy for Claude still works; this is the
//! other way). One agent session per plan: a headless Claude session is
//! one long-lived stream-json process while slate is open, and every later
//! message for the plan ("Send answers", spec, tickets) goes to its stdin;
//! it ends when idle too long, on Stop, or when slate quits, and the next
//! run resumes it by id. OpenCode has no streamed input, so each message
//! is a run of its own in the plan's session. Terminal runs open a
//! terminal window running the interactive command.
//!
//! Processes are started through [`ProcessRunner`], which tests fake: no
//! real CLI runs in tests.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use slate_core::agents::{
    AgentKind, AgentSession, AgentsSettings, CommandLine, RunMode, SessionUse, Terminal,
    headless_command, interactive_command, stream_user_message, terminal_command, wezterm_list,
    wezterm_spawn, wezterm_start,
};
use slate_core::runs::RunLog;

/// What a running process reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessEvent {
    /// One line of its stdout (or stderr).
    Line(String),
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
        let _ = self.child.lock().unwrap().kill();
    }
}

fn std_command(command: &CommandLine) -> Command {
    let mut c = Command::new(&command.program);
    c.args(&command.args).current_dir(&command.cwd);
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
        if let Some(stderr) = stderr {
            let events = events.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    events(ProcessEvent::Line(line));
                }
            });
        }
        {
            let child = child.clone();
            std::thread::spawn(move || {
                if let Some(stdout) = stdout {
                    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                        events(ProcessEvent::Line(line));
                    }
                }
                let code = child.lock().unwrap().wait().ok().and_then(|s| s.code());
                events(ProcessEvent::Exit(code));
            });
        }
        Ok(Box::new(RealProcess { child, stdin }))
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

pub use slate_core::runs::RunRecord;

/// What the Agent panel is told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum AgentEvent {
    /// A run started, or changed (ended, touched Pages).
    Run { run: Box<RunRecord> },
    /// A line of output for run `run`.
    Output { run: u64, line: String },
}

/// One run request, with everything the app looked up.
#[derive(Debug, Clone)]
pub struct RunRequest {
    pub space: String,
    pub page: String,
    pub plan: Option<String>,
    /// The plan's `uid:`: its run log.
    pub plan_uid: Option<String>,
    pub agent: AgentKind,
    pub mode: RunMode,
    pub prompt: String,
    pub cwd: PathBuf,
    /// Where a terminal run opens, and WezTerm's CLI when it is installed.
    pub terminal: Terminal,
    pub wezterm: Option<PathBuf>,
    /// The plan's session: `None` for a Page outside a plan (one-off).
    pub session: Option<SessionUse>,
    pub settings: AgentsSettings,
    /// `PATH` for the child.
    pub path: String,
}

/// Whether a run continues the plan's stored session or starts a new one
/// (and what to store): the stored one is kept while it is the same agent's.
pub fn plan_session(
    stored: Option<&AgentSession>,
    agent: AgentKind,
    new_id: impl FnOnce() -> String,
) -> (SessionUse, Option<AgentSession>) {
    match stored {
        Some(s) if s.agent == agent => (SessionUse::Resume(s.id.clone()), None),
        _ => {
            let id = new_id();
            (
                SessionUse::New(id.clone()),
                Some(AgentSession { agent, id }),
            )
        }
    }
}

/// A live process, as [`AgentRuns::live`] lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LiveProcess {
    pub space: String,
    pub plan: String,
    pub session: String,
    pub agent: AgentKind,
    pub last_active: i64,
}

/// A plan's live process.
struct Live {
    process: Box<dyn Process>,
    agent: AgentKind,
    session: String,
    last_active: i64,
    /// The run its process is working on.
    run: Option<u64>,
    /// Bumped per process, so a dead one's exit doesn't end a newer one.
    generation: u64,
}

#[derive(Default)]
struct Inner {
    live: HashMap<String, Live>,
    history: Vec<RunRecord>,
    next_id: u64,
    next_generation: u64,
}

/// The runs of one slate process (every window shares them).
pub struct AgentRuns {
    runner: Arc<dyn ProcessRunner>,
    emit: Arc<dyn Fn(AgentEvent) + Send + Sync>,
    now: Arc<dyn Fn() -> i64 + Send + Sync>,
    inner: Arc<Mutex<Inner>>,
}

/// The key of a plan's (or a lone Page's) session.
fn key(space: &str, plan_or_page: &str) -> String {
    format!("{space}\u{0}{plan_or_page}")
}

impl AgentRuns {
    pub fn new(
        runner: Arc<dyn ProcessRunner>,
        emit: Arc<dyn Fn(AgentEvent) + Send + Sync>,
        now: Arc<dyn Fn() -> i64 + Send + Sync>,
    ) -> Self {
        Self {
            runner,
            emit,
            now,
            inner: Arc::new(Mutex::new(Inner::default())),
        }
    }

    /// Keeps every run in its plan's log in `log` (each change appended),
    /// and starts from the runs logged before: the history survives a
    /// restart. A run logged as running ended when slate last quit.
    pub fn with_log(mut self, log: RunLog) -> Self {
        {
            let mut inner = self.inner.lock().unwrap();
            inner.history = log
                .all()
                .into_iter()
                .map(|mut r| {
                    r.running = false;
                    r
                })
                .collect();
            inner.next_id = inner.next_id.max(log.last_id());
        }
        let emit = self.emit.clone();
        self.emit = Arc::new(move |event| {
            if let AgentEvent::Run { run } = &event {
                let _ = log.append(run);
            }
            emit(event)
        });
        self
    }

    pub fn runner(&self) -> &Arc<dyn ProcessRunner> {
        &self.runner
    }

    /// The session ids with a live process.
    pub fn live_sessions(&self) -> Vec<String> {
        self.live().into_iter().map(|l| l.session).collect()
    }

    /// Every live process: its Space, plan (or lone Page), session and agent.
    pub fn live(&self) -> Vec<LiveProcess> {
        let mut live: Vec<LiveProcess> = self
            .inner
            .lock()
            .unwrap()
            .live
            .iter()
            .filter_map(|(k, l)| {
                let (space, plan) = k.split_once('\u{0}')?;
                Some(LiveProcess {
                    space: space.to_string(),
                    plan: plan.to_string(),
                    session: l.session.clone(),
                    agent: l.agent,
                    last_active: l.last_active,
                })
            })
            .collect();
        live.sort_by(|a, b| b.last_active.cmp(&a.last_active));
        live
    }

    /// Opens `line` (an interactive command) in `terminal`. WezTerm: a new
    /// tab in the running one (`wezterm cli spawn`) when `wezterm cli list`
    /// says one runs, else `wezterm start`, which is WezTerm's GUI itself,
    /// so it is started and not waited for.
    pub fn open_terminal(
        &self,
        terminal: Terminal,
        wezterm: Option<&Path>,
        line: &CommandLine,
    ) -> Result<(), String> {
        let opener = match terminal {
            Terminal::WezTerm => {
                let wezterm = wezterm.unwrap_or(Path::new("wezterm"));
                let mut list = wezterm_list(wezterm);
                list.env = line.env.clone();
                let running = matches!(self.runner.output(&list), Ok((0, _)));
                if !running {
                    let start = wezterm_start(wezterm, line);
                    return self.runner.spawn(&start, Box::new(|_| {})).map(|_| ());
                }
                wezterm_spawn(wezterm, line)
            }
            other => terminal_command(other, line),
        };
        let (code, out) = self.runner.output(&opener)?;
        if code != 0 {
            return Err(format!("the terminal didn't open: {}", out.trim()));
        }
        Ok(())
    }

    /// The runs so far, oldest first.
    pub fn history(&self) -> Vec<RunRecord> {
        self.inner.lock().unwrap().history.clone()
    }

    /// Whether the plan (or lone Page) `plan` in `space` has a live process.
    #[cfg(test)]
    pub fn is_live(&self, space: &str, plan: &str) -> bool {
        self.inner
            .lock()
            .unwrap()
            .live
            .contains_key(&key(space, plan))
    }

    /// Starts a run (see the module doc).
    pub fn run(&self, req: RunRequest) -> Result<RunRecord, String> {
        match req.mode {
            RunMode::Terminal => self.run_in_terminal(req),
            RunMode::Headless => self.run_headless(req),
        }
    }

    fn record(&self, req: &RunRequest, command: String) -> RunRecord {
        let mut inner = self.inner.lock().unwrap();
        self.record_in(&mut inner, req, command)
    }

    /// A new run record, its id taken from `inner` (whose lock the caller holds).
    fn record_in(&self, inner: &mut Inner, req: &RunRequest, command: String) -> RunRecord {
        inner.next_id += 1;
        RunRecord {
            id: inner.next_id,
            space: req.space.clone(),
            page: req.page.clone(),
            plan: req.plan.clone(),
            plan_uid: req.plan_uid.clone(),
            agent: req.agent,
            mode: req.mode,
            command,
            prompt: req.prompt.clone(),
            session: req.session.as_ref().map(|s| s.id().to_string()),
            started: (self.now)(),
            ended: None,
            exit_code: None,
            pages: Vec::new(),
            running: false,
        }
    }

    fn run_in_terminal(&self, req: RunRequest) -> Result<RunRecord, String> {
        let session = req
            .session
            .clone()
            .unwrap_or_else(|| SessionUse::New(slate_core::agents::new_session_id()));
        let mut line = interactive_command(
            &req.settings,
            req.agent,
            Some(&req.prompt),
            &session,
            &req.cwd,
        )
        .map_err(|e| e.to_string())?;
        line.env = env_for(&req.path, session.id());
        // One process per session: the terminal takes it over.
        self.stop(&req.space, req.plan.as_deref().unwrap_or(&req.page));
        let mut run = self.record(&req, line.to_string());
        let opened = self.open_terminal(req.terminal, req.wezterm.as_deref(), &line);
        run.ended = Some((self.now)());
        run.exit_code = Some(if opened.is_ok() { 0 } else { 1 });
        self.push(run.clone());
        opened.map(|_| run)
    }

    /// The check for a live process, the message or the new process, and
    /// the run's assignment all happen under one lock, so the process's
    /// events (its exit above all) land before or after, never between.
    fn run_headless(&self, req: RunRequest) -> Result<RunRecord, String> {
        let k = key(&req.space, req.plan.as_deref().unwrap_or(&req.page));
        let session = req
            .session
            .clone()
            .unwrap_or_else(|| SessionUse::New(slate_core::agents::new_session_id()));
        let mut inner = self.inner.lock().unwrap();
        if let Some(live) = inner.live.get(&k) {
            if live.run.is_some() {
                return Err(
                    "the agent is still working on this plan: wait for it, or Stop it (<c-c> in the Agent panel)"
                        .to_string(),
                );
            }
            if live.agent == req.agent
                && live.session == session.id()
                && req.agent == AgentKind::Claude
            {
                // The plan's live process: the prompt is its next message.
                let mut run = self.record_in(
                    &mut inner,
                    &req,
                    "(message to the live session)".to_string(),
                );
                let now = (self.now)();
                let live = inner
                    .live
                    .get_mut(&k)
                    .ok_or("the agent's process has ended: run it again")?;
                live.process.write_line(&stream_user_message(&req.prompt))?;
                live.run = Some(run.id);
                live.last_active = now;
                run.running = true;
                inner.history.push(run.clone());
                drop(inner);
                (self.emit)(AgentEvent::Run {
                    run: Box::new(run.clone()),
                });
                return Ok(run);
            }
            // Another agent or session: this one ends first.
            if let Some(mut old) = inner.live.remove(&k) {
                old.process.kill();
            }
        }
        let mut line = headless_command(&req.settings, req.agent, &req.prompt, &session, &req.cwd)
            .map_err(|e| e.to_string())?;
        line.env = env_for(&req.path, session.id());
        let mut run = self.record_in(&mut inner, &req, line.to_string());
        run.running = true;
        inner.next_generation += 1;
        let generation = inner.next_generation;
        // Its events wait on this lock until the process is in `live`.
        let events = self.sink(k.clone(), generation, req.agent);
        let mut process = self.runner.spawn(&line, events)?;
        if let Some(first) = &line.stdin
            && let Err(e) = process.write_line(first)
        {
            process.kill();
            return Err(e);
        }
        inner.live.insert(
            k,
            Live {
                process,
                agent: req.agent,
                session: session.id().to_string(),
                last_active: (self.now)(),
                run: Some(run.id),
                generation,
            },
        );
        inner.history.push(run.clone());
        drop(inner);
        (self.emit)(AgentEvent::Run {
            run: Box::new(run.clone()),
        });
        Ok(run)
    }

    /// Where one process's events go: output lines to its run; Claude's
    /// `result` message ends the run (the process stays for the next);
    /// its exit ends the run and the process.
    fn sink(&self, k: String, generation: u64, agent: AgentKind) -> EventSink {
        let inner = self.inner.clone();
        let emit = self.emit.clone();
        let now = self.now.clone();
        Box::new(move |event| {
            let mut guard = inner.lock().unwrap();
            let Some(live) = guard
                .live
                .get_mut(&k)
                .filter(|l| l.generation == generation)
            else {
                return;
            };
            live.last_active = now();
            let run = live.run;
            match event {
                ProcessEvent::Line(line) => {
                    let result = (agent == AgentKind::Claude)
                        .then(|| turn_result(&line))
                        .flatten();
                    if result.is_some() {
                        live.run = None;
                    }
                    let ended = result.and_then(|ok| {
                        let run = run?;
                        finish(&mut guard, run, Some(if ok { 0 } else { 1 }), now())
                    });
                    drop(guard);
                    if let Some(run) = run {
                        emit(AgentEvent::Output { run, line });
                    }
                    if let Some(record) = ended {
                        emit(AgentEvent::Run {
                            run: Box::new(record),
                        });
                    }
                }
                ProcessEvent::Exit(code) => {
                    guard.live.remove(&k);
                    let ended = run.and_then(|run| finish(&mut guard, run, code, now()));
                    drop(guard);
                    if let Some(record) = ended {
                        emit(AgentEvent::Run {
                            run: Box::new(record),
                        });
                    }
                }
            }
        })
    }

    fn push(&self, run: RunRecord) {
        self.inner.lock().unwrap().history.push(run.clone());
        (self.emit)(AgentEvent::Run { run: Box::new(run) });
    }

    /// Stops the plan's (or lone Page's) process; its session is kept, so
    /// the next run resumes it. The run it was on ends with no exit code.
    pub fn stop(&self, space: &str, plan: &str) -> bool {
        let mut inner = self.inner.lock().unwrap();
        let Some(mut live) = inner.live.remove(&key(space, plan)) else {
            return false;
        };
        live.process.kill();
        let ended = live
            .run
            .and_then(|run| finish(&mut inner, run, None, (self.now)()));
        drop(inner);
        if let Some(run) = ended {
            (self.emit)(AgentEvent::Run { run: Box::new(run) });
        }
        true
    }

    /// Ends every process (slate is quitting).
    pub fn stop_all(&self) {
        let keys: Vec<String> = self.inner.lock().unwrap().live.keys().cloned().collect();
        for k in keys {
            if let Some((space, plan)) = k.split_once('\u{0}') {
                self.stop(space, plan);
            }
        }
    }

    /// Ends the processes idle (no output, not on a run) for
    /// `idle_minutes` as of `now`; returns how many.
    pub fn reap_idle(&self, now: i64, idle_minutes: u32) -> usize {
        let idle: Vec<String> = self
            .inner
            .lock()
            .unwrap()
            .live
            .iter()
            .filter(|(_, l)| l.run.is_none() && now - l.last_active >= i64::from(idle_minutes) * 60)
            .map(|(k, _)| k.clone())
            .collect();
        for k in &idle {
            if let Some((space, plan)) = k.split_once('\u{0}') {
                self.stop(space, plan);
            }
        }
        idle.len()
    }

    /// Notes Pages changed outside slate in `space` on every run going
    /// there.
    pub fn touched(&self, space: &str, paths: &[String]) {
        let mut changed = Vec::new();
        {
            let mut inner = self.inner.lock().unwrap();
            for run in inner
                .history
                .iter_mut()
                .filter(|r| r.running && r.space == space)
            {
                let before = run.pages.len();
                for p in paths {
                    if !run.pages.contains(p) {
                        run.pages.push(p.clone());
                    }
                }
                if run.pages.len() != before {
                    changed.push(run.clone());
                }
            }
        }
        for run in changed {
            (self.emit)(AgentEvent::Run { run: Box::new(run) });
        }
    }
}

/// Ends run `id` in the history; returns it.
fn finish(inner: &mut Inner, id: u64, code: Option<i32>, now: i64) -> Option<RunRecord> {
    let run = inner.history.iter_mut().find(|r| r.id == id && r.running)?;
    run.running = false;
    run.ended = Some(now);
    run.exit_code = code;
    Some(run.clone())
}

/// For a stream-json line from Claude: `Some(ok)` when it is the turn's
/// `result` message.
fn turn_result(line: &str) -> Option<bool> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    (v["type"] == "result").then(|| v["is_error"] != true)
}

/// The child's environment: `PATH` with the CLI folders, and the session id
/// for the `slate mcp` it starts (presence matches the plan's session).
fn env_for(path: &str, session: &str) -> Vec<(String, String)> {
    vec![
        ("PATH".to_string(), path.to_string()),
        ("SLATE_AGENT_SESSION".to_string(), session.to_string()),
    ]
}

// Settings → Agents → Connect: is each agent set up for slate?

/// One check, with how to fix it when it fails.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    /// `cli`, `mcp` or `skills`.
    pub id: &'static str,
    pub label: &'static str,
    pub ok: bool,
    pub detail: String,
    /// What fixes it, when it isn't ok.
    pub fix: Option<Fix>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fix {
    /// The exact command (or commands, one per line).
    pub command: String,
    /// slate can run it (after the user confirms); otherwise it is shown to copy.
    pub runnable: bool,
    /// For a config file edit: the change, as a diff.
    pub diff: Option<String>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConnectStatus {
    pub agent: AgentKind,
    pub checks: Vec<Check>,
}

/// What detection needs to know about this machine.
pub struct ConnectEnv<'a> {
    pub home: &'a Path,
    /// The `slate` to register as the MCP server.
    pub slate: &'a Path,
    /// The agent's CLI, if found.
    pub cli: Option<PathBuf>,
    pub settings: &'a AgentsSettings,
    pub path: &'a str,
}

/// The sw plugin's marketplace folder: the sw skills folder's parent when
/// set, else `~/git/personal/agentic-workflow`.
fn marketplace(settings: &AgentsSettings) -> String {
    let skills = settings.sw_skills.trim().trim_end_matches('/');
    skills
        .strip_suffix("/skills")
        .map(str::to_string)
        .unwrap_or_else(|| "~/git/personal/agentic-workflow".to_string())
}

/// The command registering slate's MCP server with Claude Code.
pub fn claude_mcp_add(cli: &Path, slate: &Path) -> CommandLine {
    CommandLine {
        program: cli.display().to_string(),
        args: [
            "mcp",
            "add",
            "--scope",
            "user",
            "slate",
            "--",
            &slate.display().to_string(),
            "mcp",
        ]
        .map(str::to_string)
        .to_vec(),
        cwd: PathBuf::from("/"),
        env: Vec::new(),
        stdin: None,
    }
}

fn plain(cli: &Path, args: &[&str], env: &ConnectEnv) -> CommandLine {
    CommandLine {
        program: cli.display().to_string(),
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: env.home.to_path_buf(),
        env: vec![("PATH".to_string(), env.path.to_string())],
        stdin: None,
    }
}

/// OpenCode's global config file.
pub fn opencode_config(home: &Path) -> PathBuf {
    home.join(".config/opencode/opencode.json")
}

/// Detects whether `agent` is set up: its CLI (path and `--version`),
/// slate's MCP server (Claude: `claude mcp get slate`; OpenCode: its
/// config file), and the sw skills (Claude: `claude plugin list --json`;
/// OpenCode: the sw skills folder). Read-only.
pub fn connect_status(
    agent: AgentKind,
    runner: &dyn ProcessRunner,
    env: &ConnectEnv,
) -> ConnectStatus {
    let mut checks = Vec::new();
    let Some(cli) = env.cli.clone() else {
        checks.push(Check {
            id: "cli",
            label: "CLI found",
            ok: false,
            detail: format!("no `{}` on the PATH or in the usual folders", agent.name()),
            fix: Some(Fix {
                command: match agent {
                    AgentKind::Claude => "brew install --cask claude-code".to_string(),
                    AgentKind::OpenCode => "brew install sst/tap/opencode".to_string(),
                },
                runnable: false,
                diff: None,
                note: "Install it in a terminal, then Check again.".to_string(),
            }),
        });
        return ConnectStatus { agent, checks };
    };
    let version = runner
        .output(&plain(&cli, &["--version"], env))
        .map(|(_, out)| out.lines().next().unwrap_or("").trim().to_string())
        .unwrap_or_else(|e| e);
    checks.push(Check {
        id: "cli",
        label: "CLI found",
        ok: true,
        detail: format!("{} ({version})", cli.display()),
        fix: None,
    });
    match agent {
        AgentKind::Claude => {
            let mcp = runner.output(&plain(&cli, &["mcp", "get", "slate"], env));
            let ok = matches!(mcp, Ok((0, _)));
            checks.push(Check {
                id: "mcp",
                label: "slate MCP connected",
                ok,
                detail: if ok {
                    "`slate` is in Claude Code's MCP servers".to_string()
                } else {
                    "Claude Code has no `slate` MCP server".to_string()
                },
                fix: (!ok).then(|| Fix {
                    command: claude_mcp_add(&cli, env.slate).to_string(),
                    runnable: true,
                    diff: None,
                    note: "Adds slate for every project (user scope).".to_string(),
                }),
            });
            let plugins = runner.output(&plain(&cli, &["plugin", "list", "--json"], env));
            let ok = matches!(&plugins, Ok((0, out)) if out.contains("\"sw@"));
            let market = marketplace(env.settings);
            checks.push(Check {
                id: "skills",
                label: "sw skills available",
                ok,
                detail: if ok {
                    "the sw plugin is installed".to_string()
                } else {
                    "the sw plugin isn't installed".to_string()
                },
                fix: (!ok).then(|| Fix {
                    command: format!(
                        "/plugin marketplace add {market}\n/plugin install sw@agentic-workflow"
                    ),
                    runnable: false,
                    diff: None,
                    note: "These run inside Claude Code: copy them into a Claude session."
                        .to_string(),
                }),
            });
        }
        AgentKind::OpenCode => {
            let file = opencode_config(env.home);
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            let ok = serde_json::from_str::<serde_json::Value>(&text)
                .is_ok_and(|v| v["mcp"]["slate"].is_object());
            let fix = if ok {
                None
            } else {
                Some(match opencode_mcp_edit(&text, env.slate) {
                    Ok((_, diff)) => Fix {
                        command: format!("add `slate` to the `mcp` of {}", file.display()),
                        runnable: true,
                        diff: Some(diff),
                        note: "slate backs the file up beside it first.".to_string(),
                    },
                    Err(e) => Fix {
                        command: format!(
                            "opencode mcp add --global slate -- {} mcp",
                            env.slate.display()
                        ),
                        runnable: false,
                        diff: None,
                        note: e,
                    },
                })
            };
            checks.push(Check {
                id: "mcp",
                label: "slate MCP connected",
                ok,
                detail: if ok {
                    format!("`slate` is in {}", file.display())
                } else {
                    format!("no `slate` MCP server in {}", file.display())
                },
                fix,
            });
            let skills = env.settings.sw_skills.trim();
            let dir = slate_core::spaces::expand(skills, env.home);
            let ok = !skills.is_empty() && dir.join("grill/SKILL.md").is_file();
            checks.push(Check {
                id: "skills",
                label: "sw skills available",
                ok,
                detail: if ok {
                    format!("OpenCode follows the SKILL.md files in {}", dir.display())
                } else if skills.is_empty() {
                    "OpenCode can't run /sw: commands: set the sw skills folder below".to_string()
                } else {
                    format!("no grill/SKILL.md in {}", dir.display())
                },
                fix: (!ok).then(|| Fix {
                    command: format!("{}/skills", marketplace(env.settings)),
                    runnable: false,
                    diff: None,
                    note: "Set this as the sw skills folder below.".to_string(),
                }),
            });
        }
    }
    ConnectStatus { agent, checks }
}

/// OpenCode's config `text` with slate's MCP server added under `mcp`,
/// changing nothing else, and the change as a diff. Refused when the file
/// isn't plain JSON (e.g. has comments).
pub fn opencode_mcp_edit(text: &str, slate: &Path) -> Result<(String, String), String> {
    let source = if text.trim().is_empty() { "{}\n" } else { text };
    let parsed: serde_json::Value = serde_json::from_str(source).map_err(|e| {
        format!("OpenCode's config isn't plain JSON ({e}): add slate with this command instead")
    })?;
    let entry = format!(
        "\"slate\": {{ \"type\": \"local\", \"command\": [{}, \"mcp\"], \"enabled\": true }}",
        serde_json::Value::String(slate.display().to_string())
    );
    let new = if parsed["mcp"].is_object() {
        let at = source
            .find("\"mcp\"")
            .and_then(|i| source[i..].find('{').map(|j| i + j + 1))
            .ok_or("can't find `mcp` in OpenCode's config")?;
        let empty = parsed["mcp"].as_object().is_some_and(|m| m.is_empty());
        let sep = if empty { "" } else { "," };
        format!("{}\n    {entry}{sep}{}", &source[..at], &source[at..])
    } else {
        let at = source
            .find('{')
            .ok_or("OpenCode's config isn't a JSON object")?
            + 1;
        let empty = parsed.as_object().is_some_and(|m| m.is_empty());
        let sep = if empty { "" } else { "," };
        format!(
            "{}\n  \"mcp\": {{\n    {entry}\n  }}{sep}{}",
            &source[..at],
            &source[at..]
        )
    };
    let check: serde_json::Value =
        serde_json::from_str(&new).map_err(|e| format!("the edited config wouldn't parse: {e}"))?;
    if !check["mcp"]["slate"].is_object() {
        return Err("the edit didn't add slate".to_string());
    }
    Ok((new.clone(), line_diff(source, &new)))
}

/// Writes `new` as `file`, first copying the old file to
/// `<file>.slate-backup-<now>`. Returns the backup.
pub fn write_with_backup(file: &Path, new: &str, now: i64) -> Result<Option<PathBuf>, String> {
    let backup = if file.exists() {
        let backup = PathBuf::from(format!("{}.slate-backup-{now}", file.display()));
        std::fs::copy(file, &backup)
            .map_err(|e| format!("can't back up {}: {e}", file.display()))?;
        Some(backup)
    } else {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        None
    };
    std::fs::write(file, new).map_err(|e| format!("can't write {}: {e}", file.display()))?;
    Ok(backup)
}

/// A minimal diff: lines only in `old` as `- `, only in `new` as `+ `,
/// the rest as `  ` (longest common subsequence of lines).
pub fn line_diff(old: &str, new: &str) -> String {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let mut lcs = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            out.push(format!("  {}", a[i]));
            i += 1;
            j += 1;
        } else if j < b.len() && (i == a.len() || lcs[i][j + 1] >= lcs[i + 1][j]) {
            out.push(format!("+ {}", b[j]));
            j += 1;
        } else {
            out.push(format!("- {}", a[i]));
            i += 1;
        }
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, Ordering};

    type Stdin = Arc<Mutex<Vec<String>>>;

    /// A fake process: records its stdin; the test plays its output.
    #[derive(Default)]
    struct FakeRunner {
        spawned: Mutex<Vec<(CommandLine, Stdin)>>,
        sinks: Mutex<Vec<Arc<EventSink>>>,
        killed: Arc<Mutex<Vec<usize>>>,
        outputs: Mutex<Vec<CommandLine>>,
        answers: Mutex<HashMap<String, (i32, String)>>,
        /// Each process exits at once, on its own thread, and takes a while
        /// to take its first line (a pipe that's slow to fill).
        exits_at_once: std::sync::atomic::AtomicBool,
    }

    struct FakeProcess {
        n: usize,
        stdin: Arc<Mutex<Vec<String>>>,
        killed: Arc<Mutex<Vec<usize>>>,
        slow: bool,
    }

    impl Process for FakeProcess {
        fn write_line(&mut self, line: &str) -> Result<(), String> {
            if self.slow {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            self.stdin.lock().unwrap().push(line.to_string());
            Ok(())
        }
        fn kill(&mut self) {
            self.killed.lock().unwrap().push(self.n);
        }
    }

    impl ProcessRunner for FakeRunner {
        fn spawn(
            &self,
            command: &CommandLine,
            events: EventSink,
        ) -> Result<Box<dyn Process>, String> {
            let stdin = Arc::new(Mutex::new(Vec::new()));
            let mut spawned = self.spawned.lock().unwrap();
            spawned.push((command.clone(), stdin.clone()));
            let events = Arc::new(events);
            self.sinks.lock().unwrap().push(events.clone());
            let slow = self.exits_at_once.load(Ordering::SeqCst);
            if slow {
                std::thread::spawn(move || events(ProcessEvent::Exit(Some(1))));
            }
            Ok(Box::new(FakeProcess {
                n: spawned.len() - 1,
                stdin,
                killed: self.killed.clone(),
                slow,
            }))
        }
        fn output(&self, command: &CommandLine) -> Result<(i32, String), String> {
            self.outputs.lock().unwrap().push(command.clone());
            let line = command.to_string();
            let answers = self.answers.lock().unwrap();
            Ok(answers
                .iter()
                .find(|(k, _)| line.ends_with(k.as_str()))
                .map(|(_, v)| v.clone())
                .unwrap_or((0, String::new())))
        }
    }

    impl FakeRunner {
        fn play(&self, n: usize, event: ProcessEvent) {
            let sink = self.sinks.lock().unwrap()[n].clone();
            sink(event);
        }
        fn stdin(&self, n: usize) -> Vec<String> {
            self.spawned.lock().unwrap()[n].1.lock().unwrap().clone()
        }
        fn spawned(&self) -> Vec<String> {
            self.spawned
                .lock()
                .unwrap()
                .iter()
                .map(|(c, _)| c.to_string())
                .collect()
        }
    }

    struct Rig {
        fake: Arc<FakeRunner>,
        runs: AgentRuns,
        events: Arc<Mutex<Vec<AgentEvent>>>,
        clock: Arc<AtomicI64>,
    }

    fn rig() -> Rig {
        let fake = Arc::new(FakeRunner::default());
        let events = Arc::new(Mutex::new(Vec::new()));
        let clock = Arc::new(AtomicI64::new(1000));
        let runs = AgentRuns::new(
            fake.clone(),
            {
                let events = events.clone();
                Arc::new(move |e| events.lock().unwrap().push(e))
            },
            {
                let clock = clock.clone();
                Arc::new(move || clock.load(Ordering::SeqCst))
            },
        );
        Rig {
            fake,
            runs,
            events,
            clock,
        }
    }

    fn request(agent: AgentKind, mode: RunMode, prompt: &str, session: SessionUse) -> RunRequest {
        RunRequest {
            space: "chalk".into(),
            page: "plans/v1/plan.md".into(),
            plan: Some("plans/v1/plan.md".into()),
            agent,
            mode,
            prompt: prompt.into(),
            cwd: PathBuf::from("/repo"),
            terminal: Terminal::Terminal,
            wezterm: None,
            plan_uid: Some("p1".into()),
            session: Some(session),
            settings: AgentsSettings::default(),
            path: "/usr/bin:/opt/homebrew/bin".into(),
        }
    }

    const RESULT: &str = r#"{"type":"result","subtype":"success","is_error":false}"#;

    #[test]
    fn a_plans_first_run_starts_a_session_and_later_ones_resume_it() {
        let stored = AgentSession {
            agent: AgentKind::Claude,
            id: "u1".into(),
        };

        assert_eq!(
            plan_session(None, AgentKind::Claude, || "new".into()),
            (
                SessionUse::New("new".into()),
                Some(AgentSession {
                    agent: AgentKind::Claude,
                    id: "new".into()
                })
            )
        );
        assert_eq!(
            plan_session(Some(&stored), AgentKind::Claude, || unreachable!()),
            (SessionUse::Resume("u1".into()), None)
        );
        assert_eq!(
            plan_session(Some(&stored), AgentKind::OpenCode, || "s2".into()).0,
            SessionUse::New("s2".into()),
            "another agent's session isn't continued"
        );
    }

    #[test]
    fn a_headless_claude_run_is_one_process_that_later_messages_go_to() {
        let r = rig();

        let first = r
            .runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "/sw:grill \"/s/plan.md\"",
                SessionUse::New("u1".into()),
            ))
            .unwrap();
        r.fake.play(
            0,
            ProcessEvent::Line(r#"{"type":"assistant","message":{}}"#.into()),
        );
        r.fake.play(0, ProcessEvent::Line(RESULT.into()));
        let second = r
            .runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "/sw:grill \"/s/plan.md\"",
                SessionUse::Resume("u1".into()),
            ))
            .unwrap();

        assert_eq!(r.fake.spawned().len(), 1, "one process for the plan");
        let spawned = r.fake.spawned.lock().unwrap()[0].0.clone();
        assert!(spawned.args.windows(2).any(|w| w == ["--session-id", "u1"]));
        assert!(
            spawned
                .env
                .contains(&("SLATE_AGENT_SESSION".to_string(), "u1".to_string()))
        );
        assert_eq!(spawned.cwd, PathBuf::from("/repo"));
        assert_eq!(
            r.fake.stdin(0).len(),
            2,
            "the prompt, then the next message"
        );
        assert!(r.fake.stdin(0)[1].contains("/sw:grill"));
        let history = r.runs.history();
        assert_eq!(history[0].id, first.id);
        assert_eq!((history[0].running, history[0].exit_code), (false, Some(0)));
        assert!(history[1].running);
        assert_eq!(history[1].id, second.id);
        assert!(r.runs.is_live("chalk", "plans/v1/plan.md"));
        let outputs = r
            .events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| matches!(e, AgentEvent::Output { .. }))
            .count();
        assert_eq!(outputs, 2);
    }

    /// The live process exits (on its reader thread) while a message to it
    /// is being sent: no panic, and no run is left running with no process.
    #[test]
    fn an_exit_while_a_message_is_sent_to_the_live_process_never_panics_or_sticks() {
        for _ in 0..200 {
            let r = rig();
            r.runs
                .run(request(
                    AgentKind::Claude,
                    RunMode::Headless,
                    "a",
                    SessionUse::New("u1".into()),
                ))
                .unwrap();
            r.fake.play(0, ProcessEvent::Line(RESULT.into()));
            let exit = {
                let sink = r.fake.sinks.lock().unwrap()[0].clone();
                std::thread::spawn(move || sink(ProcessEvent::Exit(Some(0))))
            };

            let sent = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                r.runs.run(request(
                    AgentKind::Claude,
                    RunMode::Headless,
                    "b",
                    SessionUse::Resume("u1".into()),
                ))
            }));
            exit.join().unwrap();

            let sent = sent.expect("run panicked");
            assert!(sent.is_ok(), "{sent:?}");
            let live = r.runs.is_live("chalk", "plans/v1/plan.md");
            let running = r.runs.history().iter().filter(|h| h.running).count();
            assert!(running <= usize::from(live), "a run is stuck running");
        }
    }

    /// A process that exits while its first prompt is still being written:
    /// its exit ends the run, which never stays running with no process.
    #[test]
    fn a_process_that_exits_at_once_ends_its_run() {
        let r = rig();
        r.fake.exits_at_once.store(true, Ordering::SeqCst);

        let run = r
            .runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "a",
                SessionUse::New("u1".into()),
            ))
            .unwrap();

        let mut ended = None;
        for _ in 0..100 {
            ended = r
                .runs
                .history()
                .into_iter()
                .find(|h| h.id == run.id && !h.running);
            if ended.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let ended = ended.expect("the run is stuck running");
        assert_eq!(ended.exit_code, Some(1));
        assert!(!r.runs.is_live("chalk", "plans/v1/plan.md"));
    }

    #[test]
    fn a_second_run_while_one_is_working_is_refused() {
        let r = rig();
        r.runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "a",
                SessionUse::New("u1".into()),
            ))
            .unwrap();

        let busy = r.runs.run(request(
            AgentKind::Claude,
            RunMode::Headless,
            "b",
            SessionUse::Resume("u1".into()),
        ));

        assert!(busy.unwrap_err().contains("still working"));
    }

    #[test]
    fn stop_ends_the_process_and_the_next_run_resumes_by_id() {
        let r = rig();
        r.runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "a",
                SessionUse::New("u1".into()),
            ))
            .unwrap();

        assert!(r.runs.stop("chalk", "plans/v1/plan.md"));
        r.fake.play(0, ProcessEvent::Exit(None));
        r.runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "b",
                SessionUse::Resume("u1".into()),
            ))
            .unwrap();

        assert_eq!(*r.fake.killed.lock().unwrap(), [0]);
        assert_eq!(r.fake.spawned().len(), 2);
        assert!(r.fake.spawned()[1].contains("--resume u1"));
        let history = r.runs.history();
        assert_eq!((history[0].running, history[0].exit_code), (false, None));
        assert!(
            history[1].running,
            "the old process's exit doesn't end the new run"
        );
    }

    #[test]
    fn an_idle_process_ends_after_the_idle_minutes() {
        let r = rig();
        r.runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "a",
                SessionUse::New("u1".into()),
            ))
            .unwrap();
        r.fake.play(0, ProcessEvent::Line(RESULT.into()));

        assert_eq!(r.runs.reap_idle(1000 + 29 * 60, 30), 0);
        assert_eq!(r.runs.reap_idle(1000 + 30 * 60, 30), 1);
        assert!(!r.runs.is_live("chalk", "plans/v1/plan.md"));
        assert_eq!(*r.fake.killed.lock().unwrap(), [0]);
    }

    #[test]
    fn a_process_on_a_run_isnt_idle_and_stop_all_ends_everything() {
        let r = rig();
        r.runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "a",
                SessionUse::New("u1".into()),
            ))
            .unwrap();

        assert_eq!(r.runs.reap_idle(1000 + 120 * 60, 30), 0);
        r.runs.stop_all();
        assert!(!r.runs.is_live("chalk", "plans/v1/plan.md"));
    }

    #[test]
    fn an_exit_ends_the_run_with_its_code() {
        let r = rig();
        r.runs
            .run(request(
                AgentKind::OpenCode,
                RunMode::Headless,
                "go",
                SessionUse::New("s1".into()),
            ))
            .unwrap();
        r.clock.store(1060, Ordering::SeqCst);

        r.fake
            .play(0, ProcessEvent::Line("{\"type\":\"text\"}".into()));
        r.fake.play(0, ProcessEvent::Exit(Some(2)));

        let run = &r.runs.history()[0];
        assert_eq!(
            (run.running, run.exit_code, run.ended),
            (false, Some(2), Some(1060))
        );
        assert_eq!(
            r.fake.spawned()[0],
            "opencode run --session s1 --format json go"
        );
        assert!(r.fake.stdin(0).is_empty());
        assert!(!r.runs.is_live("chalk", "plans/v1/plan.md"));
    }

    #[test]
    fn pages_changed_while_a_run_works_are_its_pages() {
        let r = rig();
        r.runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "a",
                SessionUse::New("u1".into()),
            ))
            .unwrap();

        r.runs
            .touched("chalk", &["plans/v1/grill/round-01.md".into()]);
        r.runs.touched("work", &["x.md".into()]);
        r.runs
            .touched("chalk", &["plans/v1/grill/round-01.md".into()]);

        assert_eq!(r.runs.history()[0].pages, ["plans/v1/grill/round-01.md"]);
    }

    #[test]
    fn a_terminal_run_opens_the_terminal_with_the_interactive_command() {
        let r = rig();
        let mut req = request(
            AgentKind::Claude,
            RunMode::Terminal,
            "/sw:build \"/s/t.md\"",
            SessionUse::Resume("u1".into()),
        );
        req.terminal = Terminal::Ghostty;

        let run = r.runs.run(req).unwrap();

        let opened = r.fake.outputs.lock().unwrap()[0].to_string();
        assert_eq!(
            opened,
            "open -na Ghostty --args --working-directory=/repo -e env PATH=/usr/bin:/opt/homebrew/bin SLATE_AGENT_SESSION=u1 claude --resume u1 '/sw:build \"/s/t.md\"'"
        );
        assert_eq!(run.command, "claude --resume u1 '/sw:build \"/s/t.md\"'");
        assert_eq!(run.exit_code, Some(0));
        assert!(r.fake.spawned().is_empty());
    }

    fn logged_rig(dir: &Path) -> Rig {
        let mut r = rig();
        r.runs = AgentRuns::new(
            r.fake.clone(),
            {
                let events = r.events.clone();
                Arc::new(move |e| events.lock().unwrap().push(e))
            },
            {
                let clock = r.clock.clone();
                Arc::new(move || clock.load(Ordering::SeqCst))
            },
        )
        .with_log(RunLog::new(dir));
        r
    }

    #[test]
    fn runs_are_kept_in_the_plans_log_and_read_back_after_a_restart() {
        let dir = tempfile::TempDir::new().unwrap();
        let r = logged_rig(dir.path());
        r.runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "a",
                SessionUse::New("u1".into()),
            ))
            .unwrap();
        r.runs
            .touched("chalk", &["plans/v1/grill/round-01.md".into()]);
        r.fake.play(0, ProcessEvent::Line(RESULT.into()));
        r.runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "b",
                SessionUse::Resume("u1".into()),
            ))
            .unwrap();

        let log = RunLog::new(dir.path());
        let logged = log.runs("p1");
        assert_eq!(logged.len(), 2);
        assert_eq!(logged[0].exit_code, Some(0));
        assert_eq!(logged[0].pages, ["plans/v1/grill/round-01.md"]);
        assert_eq!(logged[0].plan_uid.as_deref(), Some("p1"));

        // slate quits and starts again.
        let again = logged_rig(dir.path());
        let history = again.runs.history();
        assert_eq!(history.len(), 2, "the Agent panel's history reads the log");
        assert!(
            history.iter().all(|r| !r.running),
            "a run that was going when slate quit has ended"
        );
        let next = again
            .runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "c",
                SessionUse::Resume("u1".into()),
            ))
            .unwrap();
        assert_eq!(next.id, 3, "ids go on from the log");
    }

    #[test]
    fn the_live_sessions_are_the_live_processes() {
        let r = rig();
        r.runs
            .run(request(
                AgentKind::Claude,
                RunMode::Headless,
                "a",
                SessionUse::New("u1".into()),
            ))
            .unwrap();

        assert_eq!(r.runs.live_sessions(), ["u1"]);
        r.runs.stop("chalk", "plans/v1/plan.md");
        assert!(r.runs.live_sessions().is_empty());
    }

    fn wezterm_request() -> RunRequest {
        let mut req = request(
            AgentKind::Claude,
            RunMode::Terminal,
            "/sw:build \"/s/t.md\"",
            SessionUse::Resume("u1".into()),
        );
        req.terminal = Terminal::WezTerm;
        req.wezterm = Some(PathBuf::from("/opt/homebrew/bin/wezterm"));
        req
    }

    #[test]
    fn wezterm_opens_a_tab_in_the_running_wezterm() {
        let r = rig();
        r.fake
            .answers
            .lock()
            .unwrap()
            .insert("cli list --format json".into(), (0, "[]".into()));

        r.runs.run(wezterm_request()).unwrap();

        let ran: Vec<String> = r
            .fake
            .outputs
            .lock()
            .unwrap()
            .iter()
            .map(|c| c.to_string())
            .collect();
        assert_eq!(
            ran,
            [
                "/opt/homebrew/bin/wezterm cli list --format json",
                "/opt/homebrew/bin/wezterm cli spawn --cwd /repo -- env PATH=/usr/bin:/opt/homebrew/bin SLATE_AGENT_SESSION=u1 claude --resume u1 '/sw:build \"/s/t.md\"'"
            ]
        );
        assert!(r.fake.spawned().is_empty());
    }

    #[test]
    fn wezterm_is_started_when_it_isnt_running_and_not_waited_for() {
        let r = rig();
        r.fake.answers.lock().unwrap().insert(
            "cli list --format json".into(),
            (1, "failed to connect to the gui".into()),
        );

        let run = r.runs.run(wezterm_request()).unwrap();

        assert_eq!(
            r.fake.spawned(),
            [
                "/opt/homebrew/bin/wezterm start --cwd /repo -- env PATH=/usr/bin:/opt/homebrew/bin SLATE_AGENT_SESSION=u1 claude --resume u1 '/sw:build \"/s/t.md\"'"
            ]
        );
        assert_eq!(r.fake.outputs.lock().unwrap().len(), 1, "only the check");
        assert_eq!(run.exit_code, Some(0));
        assert!(!r.runs.is_live("chalk", "plans/v1/plan.md"));
    }

    #[test]
    fn a_terminal_that_doesnt_open_is_an_error_and_a_failed_run() {
        let r = rig();
        r.fake
            .answers
            .lock()
            .unwrap()
            .insert("end tell'".into(), (1, "no Terminal".into()));
        let mut req = wezterm_request();
        req.terminal = Terminal::Terminal;

        let err = r.runs.run(req).unwrap_err();

        assert!(err.contains("no Terminal"), "{err}");
        assert_eq!(r.runs.history()[0].exit_code, Some(1));
    }

    // Connect.

    fn connect_env<'a>(home: &'a Path, settings: &'a AgentsSettings) -> ConnectEnv<'a> {
        ConnectEnv {
            home,
            slate: Path::new("/Users/me/.local/bin/slate"),
            cli: Some(PathBuf::from("/opt/homebrew/bin/claude")),
            settings,
            path: "/usr/bin",
        }
    }

    #[test]
    fn claude_detection_reads_mcp_get_and_plugin_list() {
        let fake = FakeRunner::default();
        fake.answers
            .lock()
            .unwrap()
            .insert("--version".into(), (0, "2.1.0 (Claude Code)\n".into()));
        fake.answers
            .lock()
            .unwrap()
            .insert("mcp get slate".into(), (1, "No MCP server found".into()));
        fake.answers.lock().unwrap().insert(
            "plugin list --json".into(),
            (0, "[{\"id\":\"sw@agentic-workflow\"}]".into()),
        );
        let settings = AgentsSettings::default();
        let home = tempfile::TempDir::new().unwrap();

        let status = connect_status(
            AgentKind::Claude,
            &fake,
            &connect_env(home.path(), &settings),
        );

        let rows: Vec<(&str, bool)> = status.checks.iter().map(|c| (c.id, c.ok)).collect();
        assert_eq!(rows, [("cli", true), ("mcp", false), ("skills", true)]);
        assert_eq!(
            status.checks[0].detail,
            "/opt/homebrew/bin/claude (2.1.0 (Claude Code))"
        );
        let fix = status.checks[1].fix.as_ref().unwrap();
        assert_eq!(
            fix.command,
            "/opt/homebrew/bin/claude mcp add --scope user slate -- /Users/me/.local/bin/slate mcp"
        );
        assert!(fix.runnable);
        let ran: Vec<String> = fake
            .outputs
            .lock()
            .unwrap()
            .iter()
            .map(|c| c.to_string())
            .collect();
        assert_eq!(
            ran,
            [
                "/opt/homebrew/bin/claude --version",
                "/opt/homebrew/bin/claude mcp get slate",
                "/opt/homebrew/bin/claude plugin list --json"
            ],
            "detection only reads"
        );
    }

    #[test]
    fn the_sw_plugin_fix_is_shown_to_copy_into_claude_code() {
        let fake = FakeRunner::default();
        fake.answers
            .lock()
            .unwrap()
            .insert("plugin list --json".into(), (0, "[]".into()));
        let settings = AgentsSettings::default();
        let home = tempfile::TempDir::new().unwrap();

        let status = connect_status(
            AgentKind::Claude,
            &fake,
            &connect_env(home.path(), &settings),
        );

        let fix = status.checks[2].fix.as_ref().unwrap();
        assert_eq!(
            fix.command,
            "/plugin marketplace add ~/git/personal/agentic-workflow\n/plugin install sw@agentic-workflow"
        );
        assert!(!fix.runnable);
    }

    #[test]
    fn no_cli_is_one_failed_row() {
        let fake = FakeRunner::default();
        let settings = AgentsSettings::default();
        let home = tempfile::TempDir::new().unwrap();
        let mut env = connect_env(home.path(), &settings);
        env.cli = None;

        let status = connect_status(AgentKind::OpenCode, &fake, &env);

        assert_eq!(status.checks.len(), 1);
        assert!(!status.checks[0].ok);
        assert!(fake.outputs.lock().unwrap().is_empty());
    }

    #[test]
    fn opencode_detection_reads_its_config_and_the_skills_folder() {
        let fake = FakeRunner::default();
        let home = tempfile::TempDir::new().unwrap();
        let config = opencode_config(home.path());
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(&config, "{\n  \"theme\": \"x\",\n  \"mcp\": {\n    \"other\": { \"type\": \"remote\" }\n  }\n}\n").unwrap();
        std::fs::create_dir_all(home.path().join("aw/skills/grill")).unwrap();
        std::fs::write(home.path().join("aw/skills/grill/SKILL.md"), "x").unwrap();
        let settings = AgentsSettings {
            sw_skills: "~/aw/skills".into(),
            ..AgentsSettings::default()
        };

        let status = connect_status(
            AgentKind::OpenCode,
            &fake,
            &connect_env(home.path(), &settings),
        );

        let rows: Vec<(&str, bool)> = status.checks.iter().map(|c| (c.id, c.ok)).collect();
        assert_eq!(rows, [("cli", true), ("mcp", false), ("skills", true)]);
        let fix = status.checks[1].fix.as_ref().unwrap();
        assert!(fix.runnable);
        assert!(
            fix.diff
                .as_ref()
                .unwrap()
                .contains("+     \"slate\": { \"type\": \"local\""),
            "{fix:?}"
        );
        assert_eq!(
            std::fs::read_to_string(&config).unwrap(),
            "{\n  \"theme\": \"x\",\n  \"mcp\": {\n    \"other\": { \"type\": \"remote\" }\n  }\n}\n",
            "detection writes nothing"
        );
    }

    #[test]
    fn the_opencode_edit_adds_only_slate_and_backs_the_file_up() {
        let slate = Path::new("/Users/me/.local/bin/slate");
        let with_mcp = "{\n  \"mcp\": {\n    \"other\": {}\n  },\n  \"theme\": \"x\"\n}\n";
        let without = "{\n  \"theme\": \"x\"\n}\n";

        let (a, diff) = opencode_mcp_edit(with_mcp, slate).unwrap();
        let (b, _) = opencode_mcp_edit(without, slate).unwrap();
        let (c, _) = opencode_mcp_edit("", slate).unwrap();
        let comments = opencode_mcp_edit("{ // no\n}", slate);

        for text in [&a, &b, &c] {
            let v: serde_json::Value = serde_json::from_str(text).unwrap();
            assert_eq!(
                v["mcp"]["slate"],
                serde_json::json!({ "type": "local", "command": ["/Users/me/.local/bin/slate", "mcp"], "enabled": true })
            );
        }
        let v: serde_json::Value = serde_json::from_str(&a).unwrap();
        assert_eq!(v["mcp"]["other"], serde_json::json!({}));
        assert_eq!(v["theme"], "x");
        assert_eq!(diff.lines().filter(|l| l.starts_with("+ ")).count(), 1);
        assert_eq!(diff.lines().filter(|l| l.starts_with("- ")).count(), 0);
        assert!(comments.is_err());

        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("opencode.json");
        std::fs::write(&file, without).unwrap();
        let backup = write_with_backup(&file, &b, 42).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), without);
        assert_eq!(backup.file_name().unwrap(), "opencode.json.slate-backup-42");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), b);
    }
}
